# `#[interface]`'s missing parts

Depends on: none.

Set aside, since no protocol needs any of these yet; build each when one does.

Protocols are Rust traits under `#[interface]` (be-wasm-interface;
projects/be3/plans/unified_serialization.md, Design, says what it keeps from WIT and why). What that
names and is not built, each with what it would be for:

- **`Future<T>`** as WASI 0.3 has it: one value that comes later, beside an answer that comes now,
  where today a call is split in two or a stream yields once.
- **Streams as arguments and from exports**: a caller feeding data in as it has it (an upload, a
  file written), and a guest streaming to its host, back-pressured as results' streams are.
- **Borrowed resource arguments** (`&Document`): lending a resource for one call without giving
  it up.
- **A `flags` derive in be-wasm-schema**: named bits that can grow, in place of a struct of bools
  or a closed set, where an older build must keep the bits it does not know.
- **`#[since(..)]` and `#[unstable(..)]`**, recorded in the lockfile: what a handshake that
  negotiates versions reads, and what freezing leaves out. Wanted by freezing
  (projects/be3/plans/unified_serialization.md step 19), not before it.
- **Names independent of Rust, and a descriptor of each interface recorded**: for an app or a
  server written in another language.

## Steps

1. Whichever part a protocol needs, built and tested in be-wasm-interface-test. Worlds are not one
   of them (projects/be3/plans/a_smaller_app_protocol.md step 5).
