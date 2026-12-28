# A type module takes the next frames once its step settled

The stack's instance sends a type module what it has for it, waits until the module settled, and
only then sends what came meanwhile (projects/be3/crates/be-block-type-host/src/modules/sandboxed.rs).

## Rejected

- **Sending without waiting for the module to settle.** Measured in December 2026, letters typed
  into texts of 1 KB to 1 MB: the stack took 9.5 steps a letter instead of 11.0, and no less CPU
  (medians of three sizes 3.08, 3.23 and 3.21 ms before, 3.14, 3.25 and 3.17 ms after). Fewer
  steps are worth nothing for their own sake: what counts is the work in a pass.
