# The compiler

| File | What it does |
|---|---|
| `src/syntax.ts` | Parser and formatter |
| `src/core.ts` | Terms, evaluation, comparing and solving types |
| `src/elab.ts` | Type checker |
| `src/prims.ts` | The `#` operations that work while compiling |
| `src/facts.ts` | The kinds of facts, how each is worked out, and how a mistake is printed |
| `src/store.ts` | Keeps the facts, and what each one read, in `.cvl/store.db` beside the file being built |
| `src/reflect.ts` | Turns a definition into the tree a target is given |
| `src/link.ts` | Places pieces in a file and works out what to write |
| `src/build.ts` | Collects the pieces of each file in the folder, writes them, finishes an interrupted build |
| `src/cli.ts`, `src/main.ts` | The commands |
| `lib/` | The library, in the language |

## Facts

A fact is a question and its answer, such as the type of one definition. While one is worked out, every other fact it
asks for is recorded with a hash of the answer.

1. A file whose size and time haven't changed isn't read. A changed one marks everything that might depend on it, along
   the recorded reads.
2. A marked fact is redone only if an answer it read is different now. If its own answer comes out the same, nothing
   after it is redone.
3. The whole store is dropped when the compiler's sources change.

So a fact may only depend on what it asked for, and its answer may not depend on the order facts were asked in. A
question that comes back to itself throws `Loop`; whoever catches it has to give the same answer from every side, as
`needs` does by following all of the definitions instead. Positions are left out of facts, numbered from the start of
their definition, and looked up only to print a mistake, so that a comment redoes nothing.

A fact that reads everything below it makes the reads grow with the square of the project. Build it from the same fact
of its neighbours.

## Building a folder

`build` is an ordinary function, run as one fact (`folder`) for each list of arguments. Its answer doesn't hold compiled
text. For each compiled file it names the target's `unit` function, the padding, the definition to start from and the
text at both ends. So it comes out the same while the program changes, and is redone only when something it read does.

Each piece is a fact of its own (`unit`), whose key is the target's `unit` function, its instructions and one definition.
The files of a folder are the pieces reached from their start, so:

- Changing a definition compiles that one again, once for each target, and nothing else.
- Changing what `build` does, a title or a path, compiles nothing again.
- Two files compiled by targets with the same `unit` share their pieces.
- A `unit` that is made while compiling, not defined at the top of a file, is named by a hash of its code.

`out` holds what the last build returned: a file it no longer has is removed, unless someone changed it since. A build
with a mistake writes and removes nothing.

## Outputs

An output is a row of slots, each a piece with padding after it: spaces for JavaScript, blank lines for Markdown. Plain text
has one slot with no padding, and is written whole.

- In any order, a piece that outgrows its slot moves to a free one or the end, under a new fixed-width name, and
  whatever mentions it is written again.
- In a fixed order, pieces push the ones after them along only as far as they have to, and references are their
  numbers. When half of them move, or the file is full, all get spare room again.
- Only the bytes that differ are written. The writes are stored first, so the next command can finish a build that was
  interrupted. An output whose size or time isn't what the last build left is written whole.

## Tests

- `test/edits.ts` makes random edits to an example, breaking it often, and after each compares every fact, mistake and
  output with a build from nothing, and `out` with what `build` returned. It also plays the patched game against an unpadded one. `SHOW=1` prints both.
  `./scripts/verify` runs a short one; the long ones are thorough tests (projects/cvl/BUCK).
- `test/mistakes.ts` has small programs and the mistake each should give. Add one for every mistake the checker learns.
- `test/examples.ts` goes through the commands, with builds interrupted before and during their writes.
- `test/format.ts` checks that formatting is stable and changes no meaning.

Nothing checks the TypeScript's types: Node drops them.
