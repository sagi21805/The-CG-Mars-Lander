"""Stanza's constituency parser as a server. It reads a sentence per line on
stdin, and writes its tree per line on stdout."""

import sys

sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")
# Only trees go to stdout. Anything stanza or torch prints goes to stderr, so
# a stray line can't be read as a tree.
trees = sys.stdout
sys.stdout = sys.stderr

import stanza  # noqa: E402

nlp = stanza.Pipeline(
    "en",
    processors="tokenize,pos,constituency",
    tokenize_no_ssplit=True,
    verbose=False,
)
for sentence in sys.stdin:
    tree = nlp(sentence.rstrip("\n")).sentences[0].constituency
    print(tree, file=trees, flush=True)
