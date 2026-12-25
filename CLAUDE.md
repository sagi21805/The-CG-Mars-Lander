# CLAUDE.md

## Purpose

The-CG-Mars-Lander is a research project. It aims to give AI models a **deterministic** way to read and query English text, as an alternative to purely statistical retrieval.

Pipeline:

1. **Parse** English text, both sources and queries, with a **link grammar** parser.
2. **Encode** each linkage automatically as a **conceptual graph** (CG).
3. **Store** the graphs in an **associative database**. The database is a hierarchy ordered by specificity: a general graph sits above the more specific graphs that contain it.
4. **Query** by parsing the question into a CG the same way, then locating it in the hierarchy. Matching is graph generalization/specialization, not embedding similarity.

The same input must always give the same output. Avoid anything non-deterministic in the core pipeline: no LLM calls, no sampling, no unordered-iteration dependence, no time- or locale-dependent behavior. Where a parser returns multiple linkages, ranking and tie-breaking must be explicit and stable.

## Repository state

Early stage. The `conceptual_graphs` crate holds the conceptual graph types, `link_rules` builds graphs from linkages, and the root binary joins them. `associative_database` stores and queries graphs, and the binary doesn't use it yet. The rest are foundations:

| Path | What it is |
|---|---|
| `crates/associative_database/` | The associative database (`AssociativeDatabase`), which stores graphs in a hierarchy ordered by how much they say, and answers a graph with the stored ones that say all of it. |
| `crates/conceptual_graphs/` | The conceptual graph types (`ConceptualGraph`, `Concept`, `Context`, `ConceptualRelation`), built on link-grammar's `Word`. It only builds and holds graphs, and knows no rules. |
| `crates/link_rules/` | The rule language (`rules/grammar.ebnf`), its parser, compiler and matcher (`Program`), and each language's rules file (`rules/english.rules`). `LanguageRules` and `FromLinkage` build graphs with them. |
| `crates/penn_treebank/` | Penn Treebank constituency trees (`Tree`), read from the one-line strings stanza and link grammar print, a tree's words as places in its sentence (`SentenceWord`, `Span`), each phrase as the part of the sentence it covers (`PhraseSpan`, `Phrases`), and the PARSEVAL score of one tree's phrases against another's (`Score`). |
| `src/main.rs` | The `the-cg-mars-lander` binary. For each of its `sentences`, one at a time, it gets stanza's tree, takes the closest linkage, applies the rules and prints the graph. The first sentence that fails ends the run. |
| `examples/batches.rs` | Local, not committed. The same for a whole file, in batches, in parallel. `report` gives each sentence's linkage, F1 and graph, and a sentence that fails is printed as failed. |
| `examples/database.rs` | Local, not committed. Inserts each sentence of a file into the database, one at a time, prints the graphs that have others above or below them, and answers the questions given after the file. |
| `src/lib.rs` | The library that the binary and the examples share, made of the modules below. |
| `src/stanza.rs` | `StanzaServer`, the pipe to `stanza_server.py`. |
| `src/linkage.rs` | `ClosestLinkage`, which parses a sentence and picks the linkage whose tree is closest to stanza's, and `LinkagePhrases`, which gives a linkage's phrases in its sentence, to score against stanza's. |
| `src/error.rs` | `SentenceError`, why one sentence has no graph. A `StanzaError` is the pipe's, and ends the run. |
| `python/stanza_server.py` | Stanza in a Python child process of the binary. It reads a sentence per line on stdin and writes its tree per line on stdout. |
| `python/wiki.py` | Downloads the Alan Turing article from Wikipedia and writes its sentences to `data/`. Run it from the root with `uv run python python/wiki.py`. |
| `data/*.txt` | The sentences of one Wikipedia article each, one per line. `examples/batches.rs` parses `data/cat.txt`. |
| `link-grammar-rust-bindings/` | Git submodule (`sagi21805/link-grammar-rust-bindings`). Rust bindings: `link-grammar-sys` (raw FFI) and `link-grammar` (safe API). It has its own nested submodule, upstream C `link-grammar` 5.13.2. |
| `sources/link-grammar.pdf` | Sleator & Temperley, *Parsing English with a Link Grammar* (1991). The original link grammar paper. |
| `sources/conceptual-graphs.pdf` | Sowa, *Conceptual Graphs* (Handbook of Knowledge Representation, ch. 5). The CG notation and its logic (CGIF, Common Logic mapping). |
| `sources/theory.pdf` | Fuchs, *Practical Natural Language Processing Question Answering Using Graphs* (UCSC PhD thesis, 2004). The closest prior work to this project. It covers the associative database idea and the graph QA pipeline. |

Read the PDFs (`pdftotext` works) before designing the CG encoding or the database hierarchy. The design decisions should trace back to them.

## Language and tooling

- Rust, edition 2024, on a dated nightly pinned in `rust-toolchain.toml`, for pattern types (`link_rules`'s `valid_range!`). The submodule keeps its own stable toolchain. Follow the `rust-style` skill for all Rust code.
- The root `Cargo.toml` is the `the-cg-mars-lander` package and the workspace, whose members are the crates in `crates/`. Shared dependencies, including the path to `link-grammar` (`link-grammar-rust-bindings/link-grammar`), are in `[workspace.dependencies]`. The workspace excludes the submodule, which has its own workspace.

## Setup and commands

```sh
git submodule update --init --recursive   # required after a plain clone; there are nested submodules
```

From the root, run the binary. The sentences it parses are the `sentences` array in `src/main.rs`. It starts `stanza_server.py` with `uv run` for stanza's trees. For each sentence it prints the sentence and its graph. The `batches` example, which is local and not committed, runs `data/cat.txt`, and also prints the chosen linkage, its F1 and timings.

```sh
cargo run --release
cargo run --release --example batches
```

Commands, run from `link-grammar-rust-bindings/`:

```sh
cargo build                  # see link-grammar/README.md for the dictionaries
cargo test
cargo xtask regen            # regenerate bindgen output and the flex lexer (needs libclang and flex)
cargo xtask relations        # regenerate each language's relation enum (no libclang or flex needed)
cargo xtask package-check    # verify the crate builds from its published files
```

Do not run `cargo xtask regen` unless the upstream submodule tag moved. Run `cargo xtask relations` when the generator or a dictionary changes.

## Design notes

These are the intended concepts. Update this section when a decision changes. Renames and moves belong in the module docs (`//!`), which change with the code.

- **Link grammar output** is a set of labeled links between words (`S`, `O`, `D`, `MV`, ...) plus the connector subscripts. The mapping from link types to CG relations is the central design problem. Rules are written in the rule language, one file per language. Don't add features to the rule language unless asked. `LanguageRules`, in `link_rules`, is the only interface between languages.
  - **Parsing.** A file is parsed the way `syn` parses Rust (`syntax`).
    - Each token is a type, read on demand from a `ParseStream`, and a file reads itself through `Parse` straight into the checked HIR.
    - Each `Parse` impl is for its own type. One blanket impl parses `Option<T>` for any `T` on a fork of the stream. It returns `None` when the `T` fails before reading a token, the `T`'s error when it fails after, and otherwise moves the stream to the fork, so a token that is read is lexed once.
  - **Language.** Every link is written in brackets, `[O]` or `[Ss | Sp]`, so every item starts with a step, and there are no groups. A `Quantifier` is `?`, `*` or `+`.
    - A step holds its whole `Links` list, as `step = links side` says, and follows the first link that matches, its patterns in list order, then the word's links in linkage order. The anchor is a `Links` too.
    - Each `LinkPattern` holds its `Matching`, `AtLeast` for `MVp` or `Exact` for `MVp!`, so a list can mix them (`hir::link_pattern`).
    - **Precedence.** `subject([Ss | Sp]) unless svo` gives way to `svo`, a rule declared above. It skips only the links an `svo` match that gave its relation crossed, by its anchor or its trips' steps, not its concepts'. Its other links still give relations. It replaced `ConceptualGraph::reduce`, which removed the `Agent` and `Object` an `Svo` or `SubSvo` repeats after the graph was built.
  - **HIR.** Its types follow the grammar, so a walk is trips, a trip is an origin and a path, and only a path holds moves, each a `Step`, a save or a `Repeat`, and a `Repeat` holds one step and its save. Each guarantee has its own type rather than a function that builds a `Path`.
    - Origins are parsed into their final type, an `AnchorOrigin` for `^.L` and `^.R` and a `ConceptOrigin` for `@origin`, so a rule's walk can't start at a saved name and a concept's walk can't be mistaken for a rule's.
  - **Names.** Each save is resolved as it is read, by the `Scope` of its rule or concept (`syntax::scope`).
    - A `RuleScope` gives each name a `Slot`, in the order the walk saves them, and a rule saves a name once. The relation comes after the walk, so it reads each name's slot.
    - A `ConceptScope` resolves names to a `ConceptOutput` (`Words`, `Quantity`) and keeps whether it has surely saved `words`. A concept has no parameter. Its trips start at the fixed name `@origin`, the caller's word.
    - A save inside a repetition goes through `Scope::nested_save`. Because a save must happen, that saves only a concept's `words` and `quantity`.
  - **Concepts and relations.** Each concept is read and compiled once, and a relation calls it by `ConceptIndex`. A `ConceptCall` is that index and the `Slot` of the word it starts from. A rule's output, checked and compiled, is a `ConceptualRelation<ConceptCall>`, so the arity can't go wrong after parsing. Concepts don't call concepts.
  - **Compiler.** `Program::compile` parses and emits in one place (`program`). The HIR is compiled into one deterministic linear program, in the style of Russ Cox's "Regular Expression Matching: the Virtual Machine Approach" (`compiler`).
    - Each HIR node emits its own instructions through the `Compile` trait by compiling the nodes below it, and the program keeps the jump layout.
    - Every loop is a `StepOr`, which follows the first matching link or jumps past the loop, and its step lands on one side, so every walk ends and the VM needs no cycle guard.
    - The program is the layer that future optimisation passes work on, so keep it.
  - **VM.** `vm` runs the program over each linkage. It follows the first matching link and never goes back. Each trip runs from a word: a rule's from the starting link's sides, a concept's from the word its call gives.
    - Each rule keeps the set of links its matches crossed, for that linkage. A rule with `unless` skips a starting link that a named rule's set holds. The named rules come above and run first, so this is one lookup per start and no extra walks.
    - A rule's save compiles to a `Save`, which keeps the current word in its slot. Once the rule's trips match, the matcher calls each field's concept from its slot's word, in field order, and each call collects its own `ConceptWords`.
  - **Removed on purpose.** These were built and then taken out. Don't bring them back unless asked: `Choice` (a rule alternates by being written once per alternative), fragments, the `on` keyword and rule branches, groups, `{n,m}` quantifiers, `Split` and backtracking, the VM's cycle guard, copying the captures at each step, a typestate `Scope` with `NestedScope` and `PathScope`, a typestate `LinkPattern`, the `Lower` and `Rename` traits, and the `single` concept.
- **Choosing a linkage.** Stanza's constituency tree of the sentence counts as the true one. Rust runs it in a child process, `stanza_server.py`, and reads its tree as a string. Each linkage's tree comes from link grammar (`Linkage::constituent_tree`), and the linkage whose phrases have the highest F1 against stanza's wins (PARSEVAL, Black et al. 1991, as evalb scores it, without `ROOT`, part-of-speech tags or punctuation, which no span includes). `ROOT` is syntax around stanza's tree, not a `PhraseTag`, so no phrase can have it. PARSEVAL calls a phrase and its span a bracket; the code calls it a `PhraseSpan`. A tie goes to the earlier, cheaper linkage, and F1 is compared as exact fractions.
  - A `Span` is bytes of the sentence, so the two parsers' words need not agree in text or tokens. `Tree` is generic over its word, which is a `TaggedWord` in stanza's tree and a `LinkWord` in link grammar's, and only a `Tree<SentenceWord>`, whose words hold their own places, has `phrases()`. Stanza's words are found in the sentence in order (`Tree::find_in`), and link grammar's are replaced by the ones its library places (`Tree::with_words`), from `Word::bytes`, in `LinkagePhrases::phrases`.
  - `closest_linkage` takes the highest `(Score, Reverse(index))`, so the tie rule is the order of that pair. It scores every linkage, repeated trees too, because skipping them saved under 1% of the time.
  - `examples/batches.rs` runs batches with rayon's `par_chunks`. Stanza is one process behind a `Mutex`, so it answers one batch at a time, and link grammar runs on the batches it has answered. The lock is never held while rayon runs other work, so nested `par_iter`s can't deadlock on it.
  - The reports are collected in sentence order, so the output doesn't depend on the threads. A `Sentence` can't move between threads, so `report` returns the finished text.
- **Errors.** `Box<dyn Error>` is only for `main`. Everything else returns its own error enum.
- **Conceptual graphs** are bipartite: concept nodes (type, referent) and relation nodes. Use CGIF/Common Logic from Sowa as the reference for semantics. Keep an internal graph type independent from any serialization format.
- **Concept types** need a type hierarchy (a lattice) so generalization works. Decide the source: WordNet-style hypernyms, a fixed ontology, or derived from the corpus. This choice dominates retrieval quality.
- **Associative database** (`associative_database`). Graphs are indexed by the sub-graph/generalization partial order. It follows Fuchs's Method VI (`theory.pdf` §3.2.2, §4.5, §5.2, §5.3).
  - **Tiers.** Concepts, relations and graphs are each stored once, and refer to the tier below by a `usize` key. Only graphs have a hierarchy, because without an ontology the other two would be nearly flat. `Graphs` packs every graph's relation keys in one list. Nothing holds a reference, so that a file format can save the lists as they are and load without comparing any graph.
  - **Hierarchy.** `GraphKey::EPSILON`, the empty graph, is the most general and is at the top. A graph links to every graph right above and right below it, so it can have several parents, unlike the tree of §5.2, which misses answers. The links don't depend on the insertion order.
  - **Search.** `insert` and `query` share `place`, and `query` stores nothing. Both start by making a `NormalizedGraph`, whose words are text and whose relations are sorted, each once. Every stored relation is then compared once (`Comparison`), and graphs are compared by key.
  - **More general** is `Generalizes`, apart from `Ord`, which only sorts. A concept is above another when it is `something`, has no quantity, or has fewer words with the same last one. `Agent` and `Object` are above the `Svo` and `SubSvo` that say them. So §5.3's step 3, that a graph with more relations can't be more general, doesn't hold here.
  - **Ontology.** `ontology_generalizes` is the one method to fill in, and answers no until then. It must keep the order transitive.
  - **Known limits.** Each relation is matched alone, so a query that uses one concept twice can match two concepts. Words are text, so two dogs in one sentence are one concept. The word `something` is English and is a constant in `generality.rs`.
  - **Cost.** A search compares each of its relations with every stored one, so building grows with the square of the corpus. 1243 graphs took 0.7 s to insert.
  - **Provenance.** `insert` takes an `Option<Source>`, a document and a line, and equal graphs keep every source. No caller knows its document yet.
- **Tests**: there are none yet, because the behaviour isn't defined. Don't add tests of any kind, doctests included, unless asked.

## How we work here

- The user reads every line of code and checks it with Claude. Less code and familiar shapes (`syn`, std traits, one trait with an impl per type, libraries they know) beat clever ones, even when a familiar shape is longer. Build only what was asked.
- Plan first, with the `plan` skill. A plan has a commit table, code sketches with the reasoning in comments, a not-building list and risks. One commit per plan part on this branch.
- Verify a refactor by dumping the graphs before and after and diffing them (`rust-style` `cleanup.md`, section 6).
- `notes` at the root is the user's to-do list for the assistant, and `docs/` holds local plans and guides. Neither is committed.
- Say what a change costs at run time. The rules and the linkages per sentence will grow a lot.

## Conventions

- Keep the core library free of network and model dependencies.
- Cite the relevant paper section in a comment when an implementation choice follows one.
