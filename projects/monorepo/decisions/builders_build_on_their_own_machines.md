# Builders build and test on their own machines, with the build server as the cache

`./scripts/buck` and `./scripts/test` on a builder's machine run their actions there, look each one up
on nl.be3.pfg.pw first and upload what they ran. `./scripts/verify`, `./scripts/ci`, CI, the
orchestrator's machine and people's own run on the server as before
(projects/monorepo/guides/build_server.md, A builder's own builds).

## Why

- **The server was the queue.** A verify that takes 8.5 minutes with the server to itself took 113 while
  agents built beside it, and their own machines stood idle.
- **It is as fast or faster**, measured in December 2026 on 4 cores with 15 GB against the busy server: an app
  edit and its suite 13 s (23 s on the server), a beui-core edit and one be-host test 6.5 minutes (12), a
  be-host-stack edit and its tests 4 minutes (12).
- **The results are the server's own.** Of 5,817 actions with one digest run in both places, one gave another
  output: Ghostty's Zig build, whose symbols are numbered by the machine's cores, and which as a genrule is
  never uploaded. Two causes went first: build scripts that looked at the machine, which now cannot
  (`_sealed` in projects/monorepo/buck/rust/third_party.bzl), and `-Zthreads=8`, with which rustc's output
  differed from run to run on the server too. One thread makes a beui-core edit's chain 6 % slower on a
  builder's machine, and no slower on the server.
- **We trust agents not to poison the cache**: they could already run any action on the server. An honest
  mistake reaches every build, deploys' too, so what depends on the machine is kept out: buck2 sees a short list
  of environment variables, and failed tests and release builds are not uploaded.

## Rejected

- **Telling a builder's machine by its environment**: the orchestrator's is the same kind of cloud session, but
  its cores are shared by several agents. A file a builder makes once tells them apart.
- **Large links on the server, the rest here** (buck2's hybrid execution): the links take under a minute here,
  and the server would first need every rlib that was just built.
- **Verify here too**: a full one is over two hours of work, more than half an hour of a four-core machine's
  time at best.
- **Running local actions in the worker's image**: nothing found needs it once build scripts are sealed.
- **The switch in the generated configuration**: buck2's daemon restarts whenever that changes, so each
  verify would have thrown away what the agent's builds had in memory. A `-c` on the command costs 6 seconds.
