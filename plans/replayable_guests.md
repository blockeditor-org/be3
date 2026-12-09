# Replayable guests

Depends on: plans/host_as_platform_adapter.md, all of it: nothing here starts before it lands.

be-host, run on a testing data folder, always records what every wasm guest is handed: the
frames each step takes, and the result of every import it calls. A person who meets a bug
presses a button, and the report holds a trace that replays each guest's steps exactly, from a
snapshot of its memory, without the host, the other guests or a GPU.

Why:

- A bug that needs a particular session, timing or account to show is reproduced by replaying
  what happened rather than guessed at from a description.
- Once the host is a platform adapter, nearly everything with a bug worth chasing runs in a
  guest (the root, the block stack's instance, type modules, the shell and apps), and every
  guest is single-threaded and stepped (decisions/guests_are_single_threaded.md), so what it
  computes follows from its memory and what crosses its imports. Recording that boundary is
  enough, as rr records a process at its system calls.

## Recording

A guest is a deterministic function of its memory and mutable globals between steps, what each
step is handed, and what each import returns during a step. The recorder keeps, per guest:

- **Steps:** each step's frames from its spawner (`Runnable::step` in
  crates/be-wasm-guest-host/src/thread.rs), each step its own host ran (`HostSteps`), and for
  the root each call be-host makes into it.
- **Imports:** for every import the guest calls (WASI, the GPU's `local` calls, every other
  host function), its return value and the bytes it wrote into the guest's memory, in order.
  Every import that writes guest memory does so through one helper the recorder taps, so no
  import needs knowledge of its own to be recorded. Staged files, which never change, are
  recorded by their hash.
- **Checks:** a hash of what each step produced, so a replay that diverges says at which step.

The GPU is recorded only at the import boundary: its handles, its errors, the bytes a mapped
buffer gave the guest and which completions a poll delivered. Replay answers those from the log,
so it needs no device and never rebuilds a texture, pipeline or buffer; what the GPU drew is not
reproduced, and a bug in the GPU itself or in what the host composites is not caught. Draw calls
return nothing, so they cost the log nothing but their order.

What is not covered: be-host's own code (the platform adapters, compositing, wgpu), which a
trace shows only as what it handed a guest; and which guest's message reached another first,
which shows as the order each guest received them, enough to write a test that holds one
(plans/a_deterministic_test_host.md, Seeds).

## Bounded storage

Each guest's log is cut at a snapshot: at a step boundary, every N seconds or M bytes of log,
the recorder copies the guest's memory and its mutable globals (`__stack_pointer`, which
be-wasm-host already reads, and any other a library exports), compresses them and drops the log
before them. Snapshots of different guests need not be taken together, since each replays from
its own log. A cap on the folder's size drops the oldest snapshot and the log after it first.

## Secrets

A trace holds what every guest held: keys, tokens, decrypted content. Recording runs only on a
testing data folder, one made as such (a marker written when it is made, never added to a
folder that exists), and traces and reports never leave it. The report says it holds them.

## Replay

`be-tool-local replay REPORT GUEST` loads the guest's build (the report names it), restores its
latest snapshot and steps it on its log, answering each import from it, checking each step's
output against its hash. V8 with `--liftoff-only` or wasmi replays it; the floating point
differences between V8's tiers (NaN bits) and relaxed SIMD are what a check would catch first.

## Steps

1. **Record.** be-wasm-host and be-wasm-guest-host record steps and imports for every guest
   when the data folder is a testing one, into a log per guest under it. Done when: a host test
   on a testing folder writes logs for be-root, the stack's instance, a type module and an app.
   Touches be-wasm-host, be-wasm-guest-host, be-wasm-root-host, be-host.
2. **Replay.** `replay` steps one guest from its first step on its log. Depends on step 1.
   Done when: every guest of that test replays with every step's hash matching.
3. **Snapshots and a cap.** Depends on step 2. Done when: a guest replays from a snapshot taken
   mid-session, and a session that runs past the cap keeps the folder under it.
4. **The report.** Depends on step 3. A button in be-root, on testing folders only, packs the
   latest snapshots, the logs after them and the build into a report in the folder. Add a
   painting of it. Touches be-root.
5. **Write guides/replay.md** and list it in AGENTS.md's guides. Depends on step 4.
