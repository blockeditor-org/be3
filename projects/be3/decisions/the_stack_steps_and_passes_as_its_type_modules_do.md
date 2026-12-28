# The stack steps and passes as its type modules do

The stack's instance sends a type module what it has for it, waits until the module settled, and
only then sends what came meanwhile (projects/be3/crates/be-block-type-host/src/modules/sandboxed.rs).
Each step a module ends wakes the stack's worker, also one in which the module only took in what
it was sent; the worker ends such a pass early.

## Rejected

Both were measured in December 2026, on letters typed into texts of 1 KB to 1 MB, and saved no
CPU. Fewer steps or passes are worth nothing for their own sake: what counts is the work in one.

- **Sending without waiting for the module to settle.** The stack took 9.5 steps a letter instead
  of 11.0. Medians in texts of 1 KB, 100 KB and 1 MB: 3.08, 3.23 and 3.21 ms a letter before, 3.14,
  3.25 and 3.17 ms after.
- **Waking the worker only for a module that said something.** The passes with nothing to do fell
  from 6.6 to 1.9 a letter, the steps not at all. Medians: 3.26, 3.34 and 3.44 ms before, 3.21, 3.31
  and 3.46 ms after, together with less work in the search index. It also took away wakes that
  carried work on without anyone knowing.
