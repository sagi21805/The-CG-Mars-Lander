"""Stanza's constituency parser as a server. Each line it reads is a JSON
list of sentences, and each line it writes is a JSON `Result` as serde reads
it, `{"Ok": ..}` or `{"Err": {"kind": .., "message": ..}}`. The first line
says whether the pipeline loaded, and each later one answers a request with
the tree of each of its sentences."""

import json
import sys
import traceback

sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")
# Only messages go to stdout. Anything stanza or torch prints goes to stderr,
# so a stray line can't be read as a message.
messages = sys.stdout
sys.stdout = sys.stderr

import stanza  # noqa: E402


def send(result: dict) -> None:
    """Writes `result` as one line. `json.dumps` escapes newlines."""
    print(json.dumps(result), file=messages, flush=True)


def err(error: Exception) -> dict:
    """`error` as a Rust `Err(PythonError)`. Its traceback goes to stderr,
    which the Rust process shares."""
    traceback.print_exception(error)
    return {"Err": {"kind": type(error).__name__, "message": str(error)}}


def tree(doc: stanza.Document) -> dict:
    """The tree of a parsed sentence as `Ok`, or why there is none as `Err`."""
    try:
        # `tokenize_no_ssplit` keeps a sentence whole, but an empty string has
        # no sentence, and a blank line splits one in two.
        if len(doc.sentences) != 1:
            raise ValueError(f"stanza found {len(doc.sentences)} sentences, not 1")
        return {"Ok": str(doc.sentences[0].constituency)}
    except Exception as error:
        return err(error)


def parse(sentences: list[str]) -> list[dict]:
    """The tree of each of `sentences`, in order. Stanza parses them in one
    go, which batches its work."""
    try:
        docs = nlp.bulk_process(sentences)
    except Exception as error:
        # A sentence that breaks stanza fails the whole batch, so each is
        # parsed alone, and only that sentence gets the `Err`.
        traceback.print_exception(error)
        return [parse_one(sentence) for sentence in sentences]
    return [tree(doc) for doc in docs]


def parse_one(sentence: str) -> dict:
    """The tree of `sentence` as `Ok`, or why there is none as `Err`."""
    try:
        return tree(nlp(sentence))
    except Exception as error:
        return err(error)


try:
    nlp = stanza.Pipeline(
        "en",
        processors="tokenize,pos,constituency",
        tokenize_no_ssplit=True,
        verbose=False,
    )
except Exception as error:
    send(err(error))
    sys.exit(1)
send({"Ok": None})

for line in sys.stdin:
    try:
        send({"Ok": parse(json.loads(line))})
    except Exception as error:
        # Answer a request that broke too, so the Rust process isn't left
        # waiting and each later answer still follows its request.
        send(err(error))
