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

Early stage. The `conceptual_graphs` crate holds the conceptual graph types, `link_rules` builds graphs from linkages, and the root binary joins them. The rest are foundations:

| Path | What it is |
|---|---|
| `conceptual_graphs/` | The conceptual graph types (`ConceptualGraph`, `Concept`, `Context`, `ConceptualRelation`), built on link-grammar's `Sentence` and `Word`. It only builds and holds graphs, and knows no rules. |
| `link_rules/` | The rule language (`rules/grammar.ebnf`), its parser, compiler and matcher (`Program`), and each language's rules file (`rules/english.rules`). `LanguageRules` and `FromLinkage` build graphs with them. |
| `src/main.rs` | The `the-cg-mars-lander` binary. It parses each line of `hp.txt`, applies the rules and builds the graph. |
| `link-grammar-rust-bindings/` | Git submodule (`sagi21805/link-grammar-rust-bindings`). Rust bindings: `link-grammar-sys` (raw FFI) and `link-grammar` (safe API). It has its own nested submodule, upstream C `link-grammar` 5.13.2. |
| `sources/link-grammar.pdf` | Sleator & Temperley, *Parsing English with a Link Grammar* (1991). The original link grammar paper. |
| `sources/conceptual-graphs.pdf` | Sowa, *Conceptual Graphs* (Handbook of Knowledge Representation, ch. 5). The CG notation and its logic (CGIF, Common Logic mapping). |
| `sources/theory.pdf` | Fuchs, *Practical Natural Language Processing Question Answering Using Graphs* (UCSC PhD thesis, 2004). The closest prior work to this project. It covers the associative database idea and the graph QA pipeline. |

Read the PDFs (`pdftotext` works) before designing the CG encoding or the database hierarchy. The design decisions should trace back to them.

## Language and tooling

- Rust, edition 2024, stable toolchain. Follow the `rust-style` skill for all Rust code.
- The root `Cargo.toml` is the `the-cg-mars-lander` package and the workspace, with members `conceptual_graphs` and `link_rules`. Shared dependencies, including the path to `link-grammar` (`link-grammar-rust-bindings/link-grammar`), are in `[workspace.dependencies]`. The workspace excludes the submodule, which has its own workspace.

## Setup and commands

```sh
git submodule update --init --recursive   # required after a plain clone; there are nested submodules
```

From the root, `cargo run` parses the sentence in `src/main.rs` and prints its graph.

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

These are the intended concepts. Update this section as decisions are made.

- **Link grammar output** is a set of labeled links between words (`S`, `O`, `D`, `MV`, ...) plus the connector subscripts. The mapping from link types to CG relations is the central design problem. Rules are written in the rule language, one file per language. A file is parsed the way `syn` parses Rust. Each token is a type, read on demand from a `ParseStream` (`syntax::token`, `syntax::stream`), and declarations read themselves through `Parse` (`syntax`). Something that starts with an optional token parses as `Option<T>`, which reads that token once with `read` or `eat` and returns `None` when it is absent, so no token is lexed twice. Walks are read straight into the HIR, with names where the saves go. Its types follow the grammar, so a walk is trips, a trip is an origin and a path, and only a path holds moves, each a `Step`, a save or a `Repeat`. Each guarantee has its own type rather than a function that builds a `Path`. A `Quantifier` is `?`, `*` or `+`. Every link is written in brackets, `[O]` or `[Ss | Sp]`, so an atom is either a step, which starts with `[`, or a group, which starts with `(`. A step holds its whole `Links` list, as `step = links side` says, and tries the patterns in list order. The anchor is a `Links` too. A link's matching is a typestate, `TypedLinkPattern<AtLeast>` or `TypedLinkPattern<Exact>`, and `LinkPattern` is the enum that stores either (`hir::link_pattern`). Lowering then turns the names into what the `Scope` trait lowers them to, through the `Lower<S>` trait, which gives the checked HIR (`lower`, `hir`). A `RuleScope` lowers names to `Slot`s, and its names are exactly the names it has saved. A `ConceptScope` lowers them to a `ConceptOutput` (`Words`, `Quantity`) and keeps whether it has surely saved `words`. A concept has no parameter. Its trips start at the fixed name `@origin`, the caller's word. Origins are parsed into their final type, an `AnchorOrigin` for `^.L` and `^.R` and a `ConceptOrigin` for `@origin`, which are the walk's `O` parameter, so a rule's walk can't read a named slot and a concept's walk can't be mistaken for a rule's. So walks and trips lower only their saves, with anything that implements `PathScope`, and inside a repetition that is a `NestedScope`. A save must happen, so a `NestedScope` saves only a concept's `words` and `quantity`. `RuleScope::concept_call` inlines each concept a relation calls into its rule through the `Rename` trait, at a `CallSite`. `@origin` becomes the caller's slot and each output a `Capture` of the call, so an inlined concept reads slots and never writes them. A rule's relation is a `ConceptualRelation<ConceptCall>`, and the compiled rule's output a `ConceptualRelation<CallId>`, so each field keeps its concept and the arity can't go wrong after parsing. `Program::compile` parses, lowers and emits in one place (`program`). The HIR is compiled into one Thompson NFA, written as a linear program in the style of Russ Cox's "Regular Expression Matching: the Virtual Machine Approach" (`compiler`). Each HIR node emits its own instructions through the `Compile` trait by compiling the nodes below it, and the program keeps the jump layout (`repeat`). A repetition takes a step every pass and steps one side only, so every walk ends and the VM needs no cycle guard. A backtracking VM (`vm`) then runs the program over each linkage, with one stack of untried positions instead of recursion. A rule's name is a slot that holds one word, and the walk puts `^.L` and `^.R` in slots 0 and 1 before it starts, so every origin is `Origin(Slot)`. `Save` overwrites a slot and backtracking never restores one, because a rule saves only outside repetitions and its walk runs before any concept reads a slot. The captures hold the concepts' outputs only, one list of `Capture` and word, and each untried position cuts it back to the length it had at the choice, so nothing copies them. The program is the layer that future optimisation passes work on, so keep it. `LanguageRules`, in the `link_rules` crate, is the only interface between languages. Don't add features to the rule language unless asked.
- **Conceptual graphs** are bipartite: concept nodes (type, referent) and relation nodes. Use CGIF/Common Logic from Sowa as the reference for semantics. Keep an internal graph type independent from any serialization format.
- **Concept types** need a type hierarchy (a lattice) so generalization works. Decide the source: WordNet-style hypernyms, a fixed ontology, or derived from the corpus. This choice dominates retrieval quality.
- **Associative database**: graphs are indexed by the sub-graph/generalization partial order. A query is placed in the hierarchy and its specializations are retrieved. Preserve provenance (source document and sentence) for every stored graph, so answers are traceable.
- **Tests**: there are none yet, because the behaviour isn't defined. Don't add tests of any kind, doctests included, unless asked.

## Conventions

- Keep the core library free of network and model dependencies.
- Cite the relevant paper section in a comment when an implementation choice follows one.
