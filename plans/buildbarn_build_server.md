# The build server's storage: checking its eviction, and what follows

Depends on: none.

nl.be3.pfg.pw runs re-storage (crates/be-tool-re-storage) in front of Buildbarn's scheduler and worker
(guides/build_server.md, decisions/build_server_is_buildbarn_with_our_storage.md). It evicts replaced versions
first, then blobs no result names, then current versions, then current third-party and toolchain outputs, and keeps
for 12 hours whatever a client was told is held, compressing what it stores. What is left is checking that this does what it is for, and the steps that depend on what that shows.

## Steps

1. **Check the slots across commits.** A cold verify's 5,936 results had 5,936 slots, so no two configurations of
   one output share one. What is left to check is the other way: record the slots of a verify on two commits and of
   a Windows build (a scan of the results' Commands on the server, as was done for the first verify), and check that
   each rlib and test binary lands in the same slot on both commits and that no Linux and Windows action share one. Where they do, add what tells them apart to the slot
   (crates/be-tool-re-storage/src/slot.rs), with a test on the Commands that showed it. Done when: the Commands
   check out, and after a week of agents' verifies, a Windows build of be-host and a deploy run their third-party
   actions from cache (the build records' `cached` count).
2. **Check the window over a week.** Done when: a week of normal use evicts nothing inside the window
   (`re_storage_evicted_inside_window_total` stays 0), and `forgot` lines in `target/re-relay.log` come only from a
   full disk. When buck2 is next moved, if the release ties its FindMissingBlobs cache to `cas_ttl_secs`, the
   bootstrap writes `cas_ttl_secs = 3600` beside the server's addresses and re-storage runs with
   `--window-hours 1`.
3. **Run a dropped output's action again, only if step 2 shows the window is not enough.** That is, if the window
   holds more than the disk can spare, or dropping intermediates whose consumers' outputs are kept (v8's object
   files) is wanted. The server records the action that produced each output, keeps every result's Action, Command
   and Directory blobs, and when an `Execute`'s input, a read, or a result it is about to return names a dropped
   blob, it runs the producer again through the scheduler first, recursively, in the asking build's invocation and
   at its priority. A producer whose output comes out with a different digest cannot stand in, so the server drops
   the results that named it and the client recovers as it does today; the metrics count these. About 1,250 lines
   and 800 of tests against a fake scheduler whose actions are deterministic. If it is not needed, remove this step
   and the decision's line that leaves it open. Depends on: step 2.
