# The rest of the language

Depends on: none.

The bootstrap compiler (projects/cvl/guides/compiler.md) is a thin slice through everything: dependent types, targets
written in the language, kept facts and outputs patched in place. This is what it leaves out.

## Steps

1. **A smaller runtime.** In projects/cvl/lib/std/wasm.cvl memory only grows, and a program can't keep a function in a variable. Lists and
   structs that are the same every time are made again each time. A release build could pass each value of the context as a
   parameter, where now it walks a chain of them. Measure long programs first.
2. **Optimising between functions.** Small functions are written out where they are called, a struct is returned in parts, and a caller
   knows what a function changes. Each of these is a fact about the function, so that changing a large one redoes no caller. Done
   when: each has numbers that show it is worth it, and an edit to one of 1000 functions takes no longer than before.
3. **A systems language with borrow checking.** A library and its target. The target gets
   a `check` beside `unit`, run on one function at a time, which reads only the signatures of what it calls. The tree
   keeps every use of a value in order, and a region is an ordinary parameter of a type (`Borrow(T, r)`). The target
   adds the cleanup of what goes out of scope.
4. **More of `build`.** Calls that wait only for what they look at (projects/cvl/guides/compiler.md, Unfinished values) don't
   yet:
   - Run at the same time. The facts say what depends on what; Node runs one at a time.
   - Start from a function made while compiling, such as a game for four players. Its key is a hash of its code, as a
     made `unit`'s is.
   - Put off a call that only takes long. One that looks at no unfinished text runs with the fact that it is in.
   - Go away. Facts that no build needs any more are kept, and have to be removed after a while.
5. **Macros.** A parameter of type `Code` gets its argument as a tree. A macro returns values and the caller writes
   their names, so what a file defines is known without running anything.
6. **The rest of the proofs.** Universe parameters, quotients, two proofs of one statement being equal, an `as:` for a
   `match` whose result the checker can't work out, and axioms that every theorem lists.
7. **A small checker for finished proofs.** Depends on: step 6. It reads finished terms only, with induction turned into
   the basic step of its type, so that a bug in projects/cvl/src/elab.ts gives an error and not a false theorem.
   Following Lean's rules exactly lets Lean check the same terms.
8. **Checked instructions.** The operands of an `emit` are checked against the instruction, and what it means against its type,
   so that a theorem about a library's `I32` is one about 32-bit arithmetic.
