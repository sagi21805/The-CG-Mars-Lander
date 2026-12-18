import time
import stanza
from nltk import Tree
stanza.download('en')

t0 = time.perf_counter()
nlp = stanza.Pipeline('en', processors='tokenize,pos,constituency')
print(f"load:  {time.perf_counter() - t0:.3f}s")   # one-off cost, not parse time

text = (
    "The US government's privately managed "
    "Hungarian American Enterprise Fund has "
    "invested 1 million Dollars in Hungary's "
    "first business that would establish "
    "automated teller machines nationwide."
)

doc = nlp(text)
tree = Tree.fromstring(str(doc.sentences[0].constituency))
tree.pretty_print(unicodelines=True)
