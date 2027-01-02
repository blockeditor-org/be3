cvl

cvl is a small language with full dependent types, where compilers are libraries written in the language, and whose
builds patch their outputs in place. This is its bootstrap compiler, in TypeScript that Node runs as it is. It uses no
other project, and nothing uses it (projects/monorepo/guides/projects.md).

Guides:
- projects/cvl/guides/language.md: the language: syntax, names, references, context, proofs, compilers, building
- projects/cvl/guides/games.md: the games in projects/cvl/examples/games and their language in projects/cvl/examples/table: cards, boards and tokens, the rulebook, the page, and how to add a game or a word
- projects/cvl/guides/compiler.md: the compiler: which file does what, how a build is kept and patched, how it is tested
- projects/cvl/plans/the_rest_of_the_language.md: what isn't built yet, and in which order

Commands:
- `./scripts/buck run //projects/cvl:cvl -- check projects/cvl/examples/proofs.cvl`: looks for mistakes. `run FILE` runs its `main` while compiling, `build FILE [TEXT...]` writes the folder its `build` returns into `out` beside it (`--why` lists what was redone, `--release` makes every compiled text clean), `audit FILE` compares the stored build with one from nothing, and `fmt FILE...` sets the indentation. Without buck2, `node projects/cvl/src/main.mjs` is the same, with Node 22.15 or later.
- `./scripts/test cvl::`: its tests, long random edits too, or one, such as `./scripts/test cvl::mistakes`. `./scripts/verify` runs the short ones and `./scripts/verify --thorough` the rest.
- `./scripts/buck run //projects/cvl:cvl -- build projects/cvl/examples/games/hoyle.cvl`: builds the games as WebAssembly modules with a page and a rulebook each. Open `out/index.html` beside it.
- `node projects/cvl/test/scale.ts 1000`: how long an edit takes in a project of 1000 functions.

Design principles:
- Every name comes from somewhere: a definition in the file, a parameter or an import. The language itself only has names that start with `#`, and projects/cvl/lib/std.cvl gives those their plain names.
- Prefer a library over the language, and the general form over a special one: `if`, `for` and leaving a loop are ordinary functions.
- Nothing is assignable: `=` works on a reference, and reading one is written `.*`.
- Borrow checking belongs to the compiler of a systems language written in cvl, not to cvl.
- Everything the compiler works out is a recorded fact, equal to what a build from nothing gives. Only the layout of a compiled text, and what reads it, depends on earlier builds, and `.clean` turns that off. Keep line numbers out of facts, and test a change with the random edits.
- The compiler has no dependencies but Node.
