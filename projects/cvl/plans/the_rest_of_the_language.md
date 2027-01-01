# The rest of the language

Depends on: none.

The bootstrap compiler (projects/cvl/guides/compiler.md) is a thin slice through everything: dependent types, targets
written in the language, kept facts and outputs patched in place. This is what it leaves out.

## Steps

1. **Binary outputs.** The linker (projects/cvl/src/link.ts) only takes text. A `Chunk` holds bytes too, and a
   reference in one is an address, relative or absolute, of a width the target says. Pad with bytes the format ignores
   (`nop`, zeros). Done when: a small target writes a native Linux or wasm program, and the random edits pass on it.
2. **Values with parts at run time.** A target is given structs, enums and tuples, and `match` on a value that is only
   known at run time. Today it can only be given what its instructions make.
3. **Context at run time.** In a debug build a function passes on one pointer to a chain of provided values, so a new
   need redoes no function between; in a release build each key is a parameter.
4. **A systems language with borrow checking.** Depends on: steps 1, 2 and 3. A library and its target. The target gets
   a `check` beside `unit`, run on one function at a time, which reads only the signatures of what it calls. The tree
   keeps every use of a value in order, and a region is an ordinary parameter of a type (`Borrow(T, r)`). The target
   adds the cleanup of what goes out of scope.
5. **More of `build`.** Three things a `build` can't do yet:
   - Read what it compiled, such as to name a file by its hash. Reading it depends on every piece, so that build is redone
     with each change; the guide has to say so.
   - Put one compiled thing in another, such as a script in a page. The outer piece holds the inner file's slots, so that
     a change still patches a few bytes.
   - Start from a function made while compiling, such as a game for four players. Its key is a hash of its code, as a
     made `unit`'s is.
6. **Macros.** A parameter of type `Code` gets its argument as a tree. A macro returns values and the caller writes
   their names, so what a file defines is known without running anything.
7. **The rest of the proofs.** Universe parameters, quotients, two proofs of one statement being equal, an `as:` for a
   `match` whose result the checker can't work out, and axioms that every theorem lists.
8. **A small checker for finished proofs.** Depends on: step 7. It reads finished terms only, with induction turned into
   the basic step of its type, so that a bug in projects/cvl/src/elab.ts gives an error and not a false theorem.
   Following Lean's rules exactly lets Lean check the same terms.
9. **What an instruction means.** `emit` takes a `meaning`, the value it has while compiling, so that a theorem about a
   library's `I32` is one about 32-bit arithmetic. Its operands are checked against the instruction.
10. **Speed.** Compile what runs while compiling. It has to give exactly what the interpreter gives.
