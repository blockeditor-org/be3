# The rest of the language

Depends on: none.

The bootstrap compiler (projects/cvl/guides/compiler.md) is a thin slice through everything: dependent types, targets
written in the language, kept facts and outputs patched in place. This is what it leaves out.

## Steps

1. **Binary outputs.** The linker (projects/cvl/src/link.ts) only takes text. A `Chunk` holds bytes too, and a
   reference in one is an address, relative or absolute, of a width the target says. Pad with bytes the format ignores
   (`nop`, zeros). Done when: a small target writes a native Linux or wasm program, and the random edits pass on it.
2. **Taking values apart at run time.** A target is given `match` on a value that is only known at run time, and the
   fields of one. Today it gets structs, enums, tuples and lists that are put together (`.data`), but nothing that takes
   one apart: only its own instructions can.
3. **Context at run time.** In a debug build a function passes on one pointer to a chain of provided values, so a new
   need redoes no function between; in a release build each key is a parameter.
4. **A systems language with borrow checking.** Depends on: steps 1, 2 and 3. A library and its target. The target gets
   a `check` beside `unit`, run on one function at a time, which reads only the signatures of what it calls. The tree
   keeps every use of a value in order, and a region is an ordinary parameter of a type (`Borrow(T, r)`). The target
   adds the cleanup of what goes out of scope.
5. **More of `build`.** Calls that wait only for what they look at (projects/cvl/guides/compiler.md, Unfinished values) don't
   yet:
   - Run at the same time. The facts say what depends on what; Node runs one at a time. Do it in step 10's compiler.
   - Start from a function made while compiling, such as a game for four players. Its key is a hash of its code, as a
     made `unit`'s is.
   - Put off a call that only takes long. One that looks at no unfinished text runs with the fact that it is in.
   - Go away. Facts that no build needs any more are kept, and have to be removed after a while.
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
