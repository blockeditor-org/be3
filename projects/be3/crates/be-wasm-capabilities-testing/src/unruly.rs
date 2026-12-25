//! How every host answers a guest that breaks the ABI, which be-wasm-host's tests and
//! be-wasm-root-web-testing's page hold theirs to with one guest (be-wasm-host's
//! src/tests/unruly.wat). It breaks the rule its first frame's one byte names, once a second
//! frame comes for the rules of `cabi_realloc`.

/// Each rule it breaks, and part of why it is stopped.
pub const STOPPED: [(u8, &str); 5] = [
    // A result pointer that is not aligned.
    (1, "the pointer 1002 is not aligned to 4 bytes"),
    // `cabi_realloc` finding room outside the memory.
    (2, "run past the guest's memory of 65536"),
    // One that traps.
    (3, "unreachable"),
    // One that calls the host.
    (4, "the app called its host from cabi_realloc"),
    // A panic's message that is not UTF-8.
    (5, "broken"),
];

/// A rule kept: `cabi_realloc` grows the memory, and the guest sends its second frame back.
pub const GROWS: u8 = 6;
