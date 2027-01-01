# The compiler

| File | What it does |
|---|---|
| `src/syntax.ts` | Parser and formatter |
| `src/core.ts` | Terms, evaluation, comparing and solving types |
| `src/jit.ts` | Turns a definition that runs often while compiling into JavaScript |
| `src/elab.ts` | Type checker |
| `src/prims.ts` | The `#` operations that work while compiling |
| `src/facts.ts` | The kinds of facts, how each is worked out, and how a mistake is printed |
| `src/store.ts` | Keeps the facts, and what each one read, in `.cvl/store.db` beside the file being built |
| `src/reflect.ts` | Turns a definition into the tree a target is given |
| `src/link.ts` | Lays out the pieces of a compiled text, and works out what to write |
| `src/binary.ts` | The same for a compiled binary file |
| `src/build.ts` | Collects the files of the folder, writes them, finishes an interrupted build |
| `src/cli.ts` | The commands |
| `src/main.mjs` | Starts it: keeps the sources without their types in `~/.cache/cvl`, and starts again with a deeper stack if the code is nested too deeply |
| `lib/` | The library, in the language |

## Facts

A fact is a question and its answer, such as the type of one definition. While one is worked out, every other fact it
asks for is recorded.

0. If no file that was read has changed, and the files written are as they were left, the same build is done at once.
1. A file whose size and time haven't changed isn't read. A changed one marks everything that might depend on it, along
   the recorded reads.
2. A marked fact is redone only if an answer it read is different now. If its own answer comes out the same, nothing
   after it is redone.
3. The whole store is dropped when the compiler's sources change.

The store is one file, described at the top of `src/store.ts`. Facts have numbers, and what they read is rows of numbers, so opening
it takes nothing apart. An answer is decoded only when something looks at it: to know whether it is the same, compare
`Store.hash`.

So a fact may only depend on what it asked for, and its answer may not depend on the order facts were asked in. A
question that comes back to itself throws `Loop`; whoever catches it has to give the same answer from every side, as
`needs` does by following all of the definitions instead. Positions are left out of facts, numbered from the start of
their definition, and looked up only to print a mistake, so that a comment redoes nothing.

A fact that reads everything below it makes the reads grow with the square of the project. Build it from the same fact
of its neighbours.

One answer depends on more than that: the layout of a compiled text (`image`), which starts from the last one.

## Running code

`ev` in `src/core.ts` interprets terms. A top-level definition that has run a few times is turned into JavaScript
(`src/jit.ts`), which has to give exactly what `ev` gives. A change to one needs the same change in the other. `audit` and
the random edits compare against a build that only interprets.

## The tree a target is given

`src/reflect.ts` runs a definition with values that are partly known (`X`): all of one, only a node that gives it, its parts, a
block. Types are worked out along with it and hang on nodes and locals out of sight (`ty`), where `shape` reads them.

- Something is run while compiling only if every definition it reaches needs nothing but `program` and instructions that have a
  meaning and aren't the target's (`harmless`). `facts.ts` keeps those needs by name: `word TYPE.CASE`, `outside` for a
  reference that everything shares, `print`, and contexts by their key.
  One that only comes from what an instruction means has the instruction's type in front, since a target that knows it doesn't care.
- What isn't simple is held in a local before it is used twice or out of order (`hold`, `inOrder`).
- The key of a piece is a definition, `DEFINITION<HASH` for a generic one with its type arguments, or `=<HASH` for `==` on a type.
- A target's own operations are in its key too, since they decide what it is given.

## Unfinished values

`#compile` gives a `Later`, a value that only names a fact. `src/core.ts` passes one on like any other value, and settles it
where its shape is needed: a `match`, a field, an operation that isn't `lazy` about it. Texts that are joined become a
`Rope` of texts and Laters.

While code runs, `graph.calls` has every call of a top-level function that has started. When something needs a Later:

1. The innermost of them that can stand alone (`Compiler.defer`) is given up, and its answer is a Later too: a `call` fact,
   whose key is a hash of the function and its arguments written down (`freeze`). If its caller needs that, the caller
   is given up in turn.
2. If none can, the fact that is running asks for the answer and goes on. It then depends on it.

A call can stand alone if all it is given can be written down, it prints nothing, and no reference goes in or comes out. Once a fact
has asked for one of its own arguments, calls inside it use that argument directly. Without this a loop over a text would
be a fact for each step.

Giving up means the start of a call runs twice, so it has to come out the same: a value may not depend on what some other
fact has asked for. That is why a value at the top level is worked out with a graph of its own.

## Building a folder

`build` is run as one fact (`folder`) for each list of arguments. Its answer has the path and the text of each file, where
unfinished text is the name of its fact. So it comes out the same while the program changes.

- `image` is a compiled text: how its pieces are laid out, with a hash of each. Its key is a hash of all that `#compile` was
  given.
- `unit` is one piece, whose key is the `unit` function, its instructions and one definition. Texts compiled with the same
  `unit` share their pieces. A `unit` that is made while compiling is named by a hash of its code.
- `call` is described above.

A file is put together from these (`Compiler.parts`) only if the hash of its parts is new. `out` holds what the last build
returned: a file it no longer has is removed, unless someone changed it since. A build with a mistake writes and removes
nothing.

`--release` lays out every text cleanly. Its facts differ, so they are in `.cvl/release.db`.

## Layouts

A compiled text is a row of slots, each a piece with padding after it: spaces for JavaScript, blank lines for Markdown. A
new layout starts from the last one of that text, or of the same definition by the same `unit`, so a new title
moves nothing.

- In any order, a piece that outgrows its slot moves to a free one or the end, under a new fixed-width name, and
  whatever mentions it is laid out again.
- In a fixed order, pieces push the ones after them along only as far as they have to, and references are their
  numbers. When half of them move, or the text is full, all get spare room again.
- A file is compared with what is there, and only the bytes that differ are written. A compiled text inside another file
  has its own room, so what follows it only moves when that runs out.
- The writes are stored first, so the next command can finish a build that was interrupted.

A binary file (`src/binary.ts`) is a row of sections, and each piece has the slot with the same number in all of them. So its
number in the order of functions is the one of its slot, and a slot with no piece has the `empty` filler of its section. In a
padded section slots have room of their own, which the target says how to fill. In the others they are packed, and the section has
the room. Every number that depends on the layout takes five bytes, so a new one moves nothing. Nothing here knows WebAssembly:
projects/cvl/lib/std/wasm.cvl says what the sections are.

## The WebAssembly target

projects/cvl/lib/std/wasm.cvl starts with what a value is in memory. The functions that it calls, such as `alloc`, are written in
cvl on its own instructions, and are compiled like the program's. Three things need more than one place:

- **Waiting.** `flow` compiles a node that may pause, and `code` every other. Going on starts the function again with its frame, so
  every step has to be passed over unless the state is 0 or in the range of the step. A step that doesn't check (`reached`, `going`)
  runs twice, or never ends.
- **At once.** `atOnce` gives each block a copy of the frame of the function around it.
- **Cells** know whose they are and what was in them before, for what one may see of another (`look`, `change`). One that never
  leaves its function is only a local (`escapes`).

## Tests

- `test/edits.ts` makes random edits to an example, breaking it often, and after each compares every fact, mistake and
  file with a build from nothing, and `out` with what `build` returned. The build from nothing takes over the layouts and
  checks them, since they can't come out the same. It also plays the patched game against a clean one. `SHOW=1` prints both.
  `./scripts/verify` runs a short one; the long ones are thorough tests (projects/cvl/BUCK).
- `test/programs.ts` runs `test/programs.cvl` in the interpreter and in each target, which have to print the same. Add a few lines
  there for everything a target learns. The random edits compare them as well.
- `test/programs.ts` also goes through `test/waiting.cvl`, which pauses everywhere. `test/host.ts` runs a module, and lets copies of it go
  on from some of its pauses. Small programs there check how WebAssembly stops.
- `test/mistakes.ts` has small programs and the mistake each should give. Add one for every mistake the checker learns.
  A mistake is reported once, where it is: what only depends on it throws `Poison` and is left out. "This depends on something with a
  mistake" means that nothing reported the mistake itself, and the random edits fail on it.
- `test/unfinished.ts` has small builds that read compiled text, and which calls each should run.
- `test/examples.ts` goes through the commands, with builds interrupted before and during their writes.
- `test/cards.ts` builds every card game, plays each with random choices at every number of players, and checks the
  rulebooks. `test/table.ts` does so for Tic-Tac-Toe. Both play with `test/player.ts`, which also lets copies of a game go on.
- `test/format.ts` checks that formatting is stable and changes no meaning.

Nothing checks the TypeScript's types: Node drops them.
