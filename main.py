import subprocess

import stanza

SENTENCE = (
    "The US government's privately managed "
    "Hungarian American Enterprise Fund has "
    "invested 1 million Dollars in Hungary's "
    "first business that would establish "
    "automated teller machines nationwide."
)

nlp = stanza.Pipeline(
    "en",
    processors="tokenize,pos,constituency",
    tokenize_no_ssplit=True,
    verbose=False,
)
tree = str(nlp(SENTENCE).sentences[0].constituency)

subprocess.run(["cargo", "run", "--release", "--", SENTENCE, tree], check=True)
