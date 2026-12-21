//! Stanza, whose constituency tree of a sentence counts as the true one,
//! running in a Python child process (`stanza_server.py`). Each message is
//! one line of JSON. A request is a list of sentences, and each reply is a
//! `Result` as serde reads it, as is the message that the pipeline loaded.
//! Sentences go `BATCH` at a time, and one request at a time, so neither
//! side can block writing to a full pipe while the other does too.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Write};
use std::mem;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// How many sentences go to stanza in one request. Stanza batches its work
/// over a request.
const BATCH: usize = 64;

/// An error talking to stanza.
#[derive(Debug, thiserror::Error)]
pub enum StanzaError {
    #[error("the pipe to stanza_server.py failed: {0}")]
    Io(#[from] io::Error),
    #[error("a message to or from stanza_server.py must be JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("stanza_server.py exited, and its error is above")]
    Exited,
    #[error("stanza_server.py raised {0}")]
    Python(#[from] PythonError),
}

/// An exception raised in `stanza_server.py`. Its traceback is on stderr.
#[derive(Debug, Deserialize, thiserror::Error)]
#[error("{kind}: {message}")]
pub struct PythonError {
    /// The exception's class, such as `ValueError`.
    pub kind: String,
    pub message: String,
}

/// Stanza's pipeline, loaded once in a Python child process. The process
/// exits by itself when its stdin closes, as this is dropped.
pub struct StanzaServer {
    /// Where requests go, one per line.
    requests: ChildStdin,
    /// Where replies come from, one per line.
    replies: BufReader<ChildStdout>,
    /// Sentences pushed and not yet sent.
    queued: Vec<String>,
    /// Trees received and not yet popped, in the order of their
    /// sentences.
    trees: VecDeque<Result<String, PythonError>>,
}

impl StanzaServer {
    /// Starts `stanza_server.py` in the project's venv, and waits until
    /// its pipeline has loaded. It shares this process's stderr, so
    /// stanza's messages and a traceback show.
    pub fn start() -> Result<Self, StanzaError> {
        let mut child = Command::new("uv")
            .args(["run", "--quiet", "python", "python/stanza_server.py"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let requests = child.stdin.take().expect("stdin is piped");
        let replies = child.stdout.take().expect("stdout is piped");
        let mut server = Self {
            requests,
            replies: BufReader::new(replies),
            queued: Vec::new(),
            trees: VecDeque::new(),
        };
        server.receive::<()>()?;
        Ok(server)
    }

    /// Reads one reply, whose `Ok` holds a `T`.
    fn receive<T: DeserializeOwned>(&mut self) -> Result<T, StanzaError> {
        let mut line = String::new();
        if self.replies.read_line(&mut line)? == 0 {
            return Err(StanzaError::Exited);
        }
        let reply: Result<T, PythonError> = serde_json::from_str(&line)?;
        Ok(reply?)
    }

    /// Sends `sentences` as one request, and reads the tree of each, in
    /// order.
    fn request(
        &mut self,
        sentences: &[String],
    ) -> Result<Vec<Result<String, PythonError>>, StanzaError> {
        writeln!(self.requests, "{}", serde_json::to_string(sentences)?)?;
        self.receive()
    }

    /// Queues `sentence`, and sends the queue once it holds `BATCH`, like
    /// `BufWriter::write`.
    pub fn push(&mut self, sentence: &str) -> Result<(), StanzaError> {
        self.queued.push(sentence.to_owned());
        if self.queued.len() < BATCH {
            return Ok(());
        }
        self.flush()
    }

    /// Sends the queued sentences now, even fewer than `BATCH`, and waits
    /// for their trees, like `BufWriter::flush`. A batch that fails is
    /// dropped, not sent again.
    pub fn flush(&mut self) -> Result<(), StanzaError> {
        if self.queued.is_empty() {
            return Ok(());
        }
        let sentences = mem::take(&mut self.queued);
        let trees = self.request(&sentences)?;
        self.trees.extend(trees);
        Ok(())
    }

    /// The next tree received, in the order its sentence was pushed.
    pub fn pop(&mut self) -> Option<Result<String, PythonError>> {
        self.trees.pop_front()
    }

    /// Stanza's tree of each of `sentences`, in order, sent `BATCH` at a
    /// time. Trees pushed before and not yet popped come first.
    pub fn trees<I>(&mut self, sentences: I) -> Trees<'_, I::IntoIter>
    where
        I: IntoIterator<Item: AsRef<str>>,
    {
        Trees {
            server: self,
            sentences: sentences.into_iter(),
        }
    }
}

/// The iterator `StanzaServer::trees` returns. Each tree is on one line,
/// as `Tree::try_from` reads it.
pub struct Trees<'s, I> {
    server: &'s mut StanzaServer,
    sentences: I,
}

impl<I: Iterator<Item: AsRef<str>>> Iterator for Trees<'_, I> {
    type Item = Result<String, StanzaError>;

    fn next(&mut self) -> Option<Self::Item> {
        // Each turn pops a tree, takes a sentence, or sends a queue that
        // isn't empty, so the loop ends.
        loop {
            if let Some(tree) = self.server.pop() {
                return Some(tree.map_err(StanzaError::from));
            }
            let sent = match self.sentences.next() {
                Some(sentence) => self.server.push(sentence.as_ref()),
                None if self.server.queued.is_empty() => return None,
                None => self.server.flush(),
            };
            if let Err(error) = sent {
                return Some(Err(error));
            }
        }
    }
}
