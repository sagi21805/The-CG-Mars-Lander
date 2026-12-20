//! Stanza, whose constituency tree of a sentence counts as the true one,
//! running in a Python child process (`stanza_server.py`). Each message is
//! one line of JSON. A request is a list of sentences, and each reply is a
//! `Result` as serde reads it, as is the message that the pipeline loaded.

use std::io::{self, BufRead, BufReader, Write};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

use serde::Deserialize;
use serde::de::DeserializeOwned;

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
}

impl StanzaServer {
    /// Starts `stanza_server.py` in the project's venv, and waits until
    /// its pipeline has loaded. It shares this process's stderr, so
    /// stanza's messages and a traceback show.
    pub fn start() -> Result<Self, StanzaError> {
        let mut child = Command::new("uv")
            .args(["run", "--quiet", "python", "stanza_server.py"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let requests = child.stdin.take().expect("stdin is piped");
        let replies = child.stdout.take().expect("stdout is piped");
        let mut server = Self {
            requests,
            replies: BufReader::new(replies),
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

    /// Stanza's tree of `sentence`, on one line, as `Tree::try_from` reads
    /// it.
    pub fn tree(&mut self, sentence: &str) -> Result<String, StanzaError> {
        let mut trees = self.request(&[sentence.to_owned()])?;
        Ok(trees
            .pop()
            .expect("stanza_server.py sends one tree per sentence")?)
    }
}
