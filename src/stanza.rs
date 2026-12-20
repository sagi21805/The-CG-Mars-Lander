//! Stanza, whose constituency tree of a sentence counts as the true one,
//! running in a Python child process (`stanza_server.py`). A sentence goes
//! in as a line, and its tree comes back as a line.

use std::io::{self, BufRead, BufReader, Write};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

/// Stanza's pipeline, loaded once in a Python child process. The process
/// exits by itself when its stdin closes, as this is dropped.
pub struct StanzaServer {
    /// Where sentences go, one per line.
    sentences: ChildStdin,
    /// Where their trees come from, one per line.
    trees: BufReader<ChildStdout>,
}

impl StanzaServer {
    /// Starts `stanza_server.py` in the project's venv. It shares this
    /// process's stderr, so stanza's messages and a traceback show.
    pub fn start() -> io::Result<Self> {
        let mut child = Command::new("uv")
            .args(["run", "--quiet", "python", "stanza_server.py"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let sentences = child.stdin.take().expect("stdin is piped");
        let trees = child.stdout.take().expect("stdout is piped");
        Ok(Self {
            sentences,
            trees: BufReader::new(trees),
        })
    }

    /// Stanza's tree of `sentence`, on one line, as `Tree::try_from` reads
    /// it.
    pub fn tree(&mut self, sentence: &str) -> io::Result<String> {
        // A newline would send two sentences and read one tree, so every
        // later tree would belong to the wrong sentence.
        if sentence.contains('\n') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a sentence must be on one line",
            ));
        }
        writeln!(self.sentences, "{sentence}")?;
        let mut tree = String::new();
        if self.trees.read_line(&mut tree)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "stanza_server.py exited, and its error is above",
            ));
        }
        tree.truncate(tree.trim_end().len());
        Ok(tree)
    }
}
