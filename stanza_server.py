"""Stanza's constituency parser as a server. Each line it reads is a JSON
list of sentences, and each line it writes is a JSON `Result` as serde reads
it, `{"Ok": ..}` or `{"Err": {"kind": .., "message": ..}}`. The first line
says whether the pipeline loaded, and each later one answers a request with
the tree of each of its sentences."""

import io
import json
import sys
import traceback
from dataclasses import dataclass
from typing import TextIO

assert isinstance(sys.stdin, io.TextIOWrapper)
assert isinstance(sys.stdout, io.TextIOWrapper)
sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")

messages = sys.stdout
sys.stdout = sys.stderr

import stanza


@dataclass(frozen=True)
class Ok[T]:
    """Rust's `Ok(T)`."""

    value: T


@dataclass(frozen=True)
class Err:
    """Rust's `Err(PythonError)`, an exception's class and message."""

    kind: str
    message: str

    @classmethod
    def from_exception(cls, error: Exception) -> Err:
        """`error`, whose traceback goes to stderr, which the Rust process
        shares."""
        traceback.print_exception(error)
        return cls(type(error).__name__, str(error))


type Result[T] = Ok[T] | Err


class ResultEncoder(json.JSONEncoder):
    """Writes `Ok` and `Err` as serde reads a Rust `Result`."""

    def default(self, o):
        match o:
            case Ok(value):
                return {"Ok": value}
            case Err(kind, message):
                return {"Err": {"kind": kind, "message": message}}
        return super().default(o)


class Replies:
    """Where the Rust process reads replies, one per line."""

    def __init__(self, stream: TextIO) -> None:
        self.stream = stream

    def send(self, result: Result) -> None:
        """Writes `result` as one line. `json.dumps` escapes newlines."""
        print(json.dumps(result, cls=ResultEncoder), file=self.stream, flush=True)


class Parser:
    """Stanza's constituency pipeline, loaded once."""

    def __init__(self) -> None:
        self.nlp = stanza.Pipeline(
            "en",
            processors="tokenize,pos,constituency",
            tokenize_no_ssplit=True,
            verbose=False,
        )

    def parse(self, sentences: list[str]) -> list[Result[str]]:
        """The tree of each of `sentences`, in order. Stanza parses them in
        one go, which batches its work."""
        try:
            docs = self.nlp.bulk_process(sentences)
            return [self.tree(doc) for doc in docs]
        except Exception as error:
            # A sentence that breaks stanza fails the whole batch, so each is
            # parsed alone, and only that sentence gets the `Err`.
            traceback.print_exception(error)
            return [self.parse_one(sentence) for sentence in sentences]

    def parse_one(self, sentence: str) -> Result[str]:
        """The tree of `sentence`, or why there is none."""
        try:
            # stanza's `process` is untyped, and returns a list for a list. A
            # string gives a `Document`.
            doc = self.nlp(sentence)
            assert isinstance(doc, stanza.Document)
            return self.tree(doc)
        except Exception as error:
            return Err.from_exception(error)

    @staticmethod
    def tree(doc: stanza.Document) -> Result[str]:
        """The tree of a parsed sentence, or why there is none."""
        # `tokenize_no_ssplit` keeps a sentence whole, but an empty string has
        # no sentence, and a blank line splits one in two.
        if len(doc.sentences) != 1:
            return Err(
                "ValueError", f"stanza found {len(doc.sentences)} sentences, not 1"
            )
        return Ok(str(doc.sentences[0].constituency))


def main() -> int:
    replies = Replies(messages)
    try:
        parser = Parser()
    except Exception as error:
        replies.send(Err.from_exception(error))
        return 1
    replies.send(Ok(None))
    for line in sys.stdin:
        try:
            replies.send(Ok(parser.parse(json.loads(line))))
        except Exception as error:
            # Answer a request that broke too, so the Rust process isn't left
            # waiting and each later answer still follows its request.
            replies.send(Err.from_exception(error))
    return 0


if __name__ == "__main__":
    sys.exit(main())
