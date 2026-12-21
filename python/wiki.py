import re

import pysbd
import requests

TITLE = "Alan Turing"
OUTPUT = "data/alan_turing_sentences.txt"
USER_AGENT = "WikiSentences/0.1 (you@example.com)"  # Wikimedia requires a descriptive UA

# 1. Download the article as plain text
r = requests.get(
    "https://en.wikipedia.org/w/api.php",
    params={
        "action": "query",
        "prop": "extracts",
        "explaintext": 1,
        "exsectionformat": "plain",
        "redirects": 1,
        "titles": TITLE,
        "format": "json",
        "formatversion": 2,
    },
    headers={"User-Agent": USER_AGENT},
    timeout=30,
)
r.raise_for_status()
text = r.json()["query"]["pages"][0]["extract"]

# 2. Split into sentences, paragraph by paragraph
seg = pysbd.Segmenter(language="en", clean=False)
sentences = []
for line in text.splitlines():
    line = line.strip()
    if not line:
        continue
    for s in seg.segment(line):
        s = s.strip()
        # Skip section headings (short lines with no ending punctuation)
        if s and re.search(r"[.!?\"')\]]$", s):
            sentences.append(s)

# 3. Write one sentence per line
with open(OUTPUT, "w", encoding="utf-8") as f:
    f.write("\n".join(sentences) + "\n")

print(f"Wrote {len(sentences)} sentences to {OUTPUT}")
