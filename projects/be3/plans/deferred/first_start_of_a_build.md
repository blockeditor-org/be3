# The first start of a new build

Depends on: none.

A new build has no code cache (projects/be3/crates/be-wasm-host/src/cache.rs), so V8 compiles each
function as it is first called, inside the step that calls it: about 21,900 of the 162,500 functions
of all modules run in a start. Release build, five starts each, `host-bench starts`, the window left
open before, median and range:

| | first start | a later one |
| --- | --- | --- |
| files shown | 2,674 ms (2,480–3,124) | 1,242 ms |
| still | 2,993 ms (2,948–3,605) | 1,312–1,397 ms |
| longest app step | 287 ms (219–300), the stack's | 52–64 ms |
| longest frame | 144 ms (131–327) | 24–55 ms |
| CPU | 8,774 ms (8,088–10,185) | 2,650–2,880 ms |

The proposal: the build ships a list of the functions a start runs, about 100 KB for all modules, and
the host adds it to each module as a `metadata.code.compilation_priority` section, by which V8
compiles them before they are called. It is no compiled code, which
projects/be3/decisions/guests_run_on_v8.md rules out. A list out of date only helps less.

Against it: it helps no start but the first after an update and saves no CPU, the section works only
under V8's `--experimental-wasm-compilation-hints`, which an update of V8 may drop, and a release build
would have to run a bench to write the list. So it waits until such a start is worth that.

1. **Measure what it gains**, which nobody has. The branch `b/first-start-measuring` has what is
   needed: `HOST_BENCH_FORGET=DIR` moves the code cache to `DIR` before each start,
   `starts_hints.py` (`hints(DIR, HINTS)`) reads out of it which functions ran, and
   `BE3_HINTS=HINTS` adds them to the modules. Compare cold starts with and without `BE3_HINTS`, both
   with `BE3_V8_FLAGS=--experimental-wasm-compilation-hints`. Done when: the table has a column for it,
   and the plan goes on only if the longest step is about half or less.
2. **Ship the list.** Done when: a release build writes it, the host hands it to V8, the decision
   says so, and a test holds by a count that no listed function is compiled in a step of a start
   (whether V8 tells that count is to be found out first).
