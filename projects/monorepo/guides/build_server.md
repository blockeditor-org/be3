# The build server

Every buck2 action runs on a remote execution server or on this machine. `BE3_BUILD_SERVER`
picks where, or else the first line of `~/.config/be3/build-server`; at a terminal with neither,
`./scripts/buck` asks and saves the answer (delete the file to be asked again). Otherwise it is
`nl.be3.pfg.pw`, the Buildbarn server below. CI sets `BE3_BUILD_SERVER=nl.be3.pfg.pw` in
.github/workflows/ci.yml.

The build server is slow enough that verify builds only what its tests and lints need: Linux,
the apps' wasm, and beui's HTML core only where a test runs on it. Nothing is compile-checked
for any other platform: not the web's be-host, the libraries planned for the HTML core,
Windows, macOS or Android. Check one by hand when a change is likely to break it, such as
`./scripts/buck build '//projects/be3/crates/be-host:be-host[check]' --target-platforms
//projects/monorepo/buck/platforms:wasi` (or `:windows_x86_64`; a crate on the HTML core, such as
`//projects/be3/crates/beui-html:beui-html[check]`, with `:linux_x86_64_html`). `//projects/monorepo/buck/dev/broad.bxl:main` checks them all
(projects/monorepo/guides/buck2.md, Traps). The bootstrap's six-platform release is built only
when CI is given `--bootstrap`, which it is only on a pull request that changes what the
release is built from (projects/monorepo/guides/bootstrap.md).

| `BE3_BUILD_SERVER` | Where | Key |
|---|---|---|
| `nl.be3.pfg.pw` (default, and CI's) | our Buildbarn server on one Hetzner machine, behind Caddy (below) | Caddy's token, `BE3_NL_TOKEN` |
| `custom` | a remote execution server of your own at `host:port`, dialed directly, without TLS | none |
| `local` | this machine, with no build server (projects/monorepo/guides/running/local_buck2.md) | none |

`custom`'s address is `BE3_BUILD_SERVER_ADDRESS` or the saved file's second line. Each server
has its own cache. `./scripts/buck` writes the server's address and header, or `local`'s
settings, into `target/build-server.buckconfig`, which `.buckconfig` includes if it exists
(`<?file:...>`), and restarts buck2's daemon when that file changes, since buck2 reads its
remote execution settings only when the daemon starts.

`.buckconfig.local` is read after it and is only ever a person's, handwritten: `./scripts/buck`
never writes it. When it exists, buck2 builds where it says, on the server it names or on this
machine: `./scripts/buck` asks for no server or key and removes `target/build-server.buckconfig`,
so its addresses and header are not mixed into the person's; it refuses one that names neither. Every server runs actions in the one
image `worker_properties` (projects/monorepo/buck/tools/defs.bzl) names; nothing in the rules depends on which
server it is.

## A builder's own builds

On a builder's machine, one with the file `~/.config/be3/builder`
(projects/monorepo/guides/parallel_agents/protocol.md), `./scripts/buck` and `./scripts/test` run their
actions there, with the server as the cache: buck2 looks each action up there first, and uploads what it
ran. `./scripts/verify`, `./scripts/ci`, `./scripts/deploy`, CI, which runs pull requests' code, and every
other machine build on the server and upload nothing
(projects/monorepo/decisions/builders_build_on_their_own_machines.md). They do read what a builder
uploaded, as every build reads the one cache: a wrong result reaches all of them (A wrong result, below). The bootstrap decides in its
`here.rs`, which passes `-c monorepo.run_here=true`; `RUN_HERE` in
projects/monorepo/buck/platforms/profile.bzl is what the execution platform and the tests read. It
changes no action's digest, so all of them share one cache. Changing between the two costs a running
daemon about 6 seconds.

- An action must therefore depend on nothing but its inputs: a tool, library or environment variable it finds
  on one machine and not on another puts a wrong result in everyone's cache. A third-party crate's build script
  is run by `_sealed` (projects/monorepo/buck/rust/third_party.bzl), without git, pkg-config or the checkout's path.
  Of this machine's environment the bootstrap gives buck2 only a short list of variables (its `buck2.rs`), on
  every machine; what a rule needs beyond them it names itself.
- Not uploaded: a genrule (buck2's prelude allows that only for one that must run locally); a test run for its
  record, as under `./scripts/test --update`, whose action succeeds when the test fails; and anything of a
  command that names `release`, the profile a deploy ships. What a release build shares with other builds,
  such as proc macros and build scripts, a deploy does find as a builder made it.
- Its tests' results are found by the next `./scripts/test`, but not by verify, which runs each test as an
  action of its own (projects/monorepo/guides/buck2.md) on the binaries it finds.
- The first build after a change to beui downloads about 4.5 GB of what it links against, and `buck-out` grows
  to 16 GB and more, on a disk with a fixed allowance. With less than 15 GB free (`df -h /`), run
  `./scripts/buck kill`, then `rm -rf buck-out`, all of it: the next build downloads what it needs in a few
  minutes.
- Its build records have the kind `COMMAND-builder` (The dashboard, below).
- `-c monorepo.run_here=false` at the end of a `./scripts/buck` command runs that one on the server, though its
  record still says `-builder`. Use it for what has more to do than one machine's cores: a release of several
  apps, or a whole suite such as be-host's (`./scripts/buck test //projects/be3/crates/be-host:test -c
  monorepo.run_here=false`).
- Name the targets: `//projects/be3/crates/CRATE:` alone is every target of the crate, for macOS, Windows and
  Android too.
- When the server refuses connections, the same command builds everything here, uncached. When the relay is
  up and the server behind it is not, buck2 waits for the relay's retries.

### A wrong result

An action's result is wrong when running it again gives another. To find and remove one:

- `target/tools/buck2-*/buck2 log what-ran`, after a build that shows the fault, lists each action with its
  digest, `HASH:SIZE`, those from the cache too. Build the suspect target on a builder's machine with
  `--no-remote-cache` and `-c buck2.default_allow_cache_upload=false`, and compare the output.
- The rest is on the server. The entry is `ac/XX/HASH-SIZE` in re-storage's directory (Storage, below), XX being HASH's
  first two digits; it says which outputs, not who made it. `index.sqlite`'s `results` has when it was
  `created`, in seconds, and the `builds` table (The dashboard, below) which `-builder` builds ran then, on
  which branch and commit. When none did, the worker made it.
- Remove the `ac/` file. re-storage then answers that it has no result, without a restart, and the next build
  runs the action. Its row in the index goes when re-storage next starts.
- Relays answer what they hold for up to 20 minutes, and buck2's daemon keeps what it built: on each machine
  that built with it, `./scripts/buck kill`, kill the relay by PID (below) and remove `buck-out`.
- A build still running while its checkout changes (a branch switched, a file edited) uploads a result under the
  digest of what it read first. Stop the build itself (`./scripts/buck kill`) before switching: killing the script
  that started it leaves it running.
- Fix what made it depend on the machine before anyone builds it again. A builder's failed test is never such an
  entry: only one that passed is uploaded.

## nl.be3.pfg.pw

One Hetzner CPX62 (16 shared AMD EPYC Genoa vCPUs, 32 GB, 643 GB of local disk, in Helsinki, €111 a month) runs
`re-storage` (projects/monorepo/crates/be-tool-re-storage), the cache and the front end every call reaches, which passes Execute and
WaitExecution on to Buildbarn (projects/monorepo/decisions/build_server_is_buildbarn_with_our_storage.md): `bb-scheduler`; `bb-worker`,
which takes actions from the scheduler, builds each one's input root by hardlinking from a file cache of its own that
it fills from re-storage, and uploads the outputs; and `bb-runner`, which runs the action inside the image
`worker_properties` names, in a directory it shares with the worker. Each Buildbarn component is a container of its
October 2026 release image (the last before its CAS stores blobs as chunks), pinned by digest, run by Docker on the
host's network, listening on 127.0.0.1; the runner's container is the action image, with `bb_runner` copied in from
Buildbarn's installer image. The machine is the NixOS configuration `build` in projects/monorepo/servers/ (`projects/monorepo/servers/build`,
projects/monorepo/guides/servers.md), deployed like any other server; Buildbarn's configurations are `buildbarn.nix`. Their logs are
`journalctl -u re-storage` (and `bb-scheduler`, `bb-worker`, `bb-runner`).

- **Deploying re-storage.** The configuration runs the program third-party/dependencies.lock.json pins. After a change
  to the crate, `./scripts/buck build -m release //projects/monorepo/crates/be-tool-re-storage:bin --out
  target/re-storage` on Linux, give `re-storage` the day as its version in third-party/dependencies.json,
  `./scripts/deps pin re-storage "" target/re-storage` (projects/monorepo/guides/dependencies.md), and deploy the
  server like any other change (projects/monorepo/guides/servers.md). A restart answers nothing until it has looked at
  every file (minutes, with millions); buck2 retries the calls it breaks.

- **The front door** is Caddy on port 443 (`Caddyfile`), with a Let's Encrypt certificate it gets
  itself for nl.be3.pfg.pw. It answers 401 to any request without `Authorization: Bearer TOKEN` and forwards the rest
  to re-storage on 127.0.0.1 over cleartext HTTP/2. The token is `NL_TUNNEL_TOKEN` in `/var/lib/nl-secrets/caddy.env` on
  the server, made once when the server first starts and kept there.
- **The key** is that token: `BE3_NL_TOKEN`, `.nl-token` at the checkout's root or `~/.config/be3/nl-token`, asked
  for at a terminal. CI has it as the secret `BE3_NL_TOKEN`. buck2 reaches the server directly over TLS; behind an HTTPS proxy, through the relay.
- **Behind a proxy, through the tunnel.** A cloud session's proxy speaks only HTTP/1.1, handles about 240 requests a
  second however many connections carry them, and adds about 80 ms to each request on its way up; a cache-warm
  `./scripts/verify` makes about 24,000 calls, a GetActionResult and then a BatchReadBlobs for each cached action, one
  after the other. With each call its own request that took about 1m45 from Iowa. So for nl.be3.pfg.pw the relay runs
  with `-tunnel` (scripts/internal/re-relay/tunnel.go): HTTP/2 inside one byte stream, carried up by one long chunked
  POST and down by one long GET, both of which the proxy passes along as they come. Each is replaced every 4 minutes,
  under the proxy's five-minute cut, from where the other side got to, and the relay asks `/__be3-tunnel/status` about
  once a second how far the server got, so that each side can forget what the other has. Caddy passes
  `/__be3-tunnel/*` to re-relay's `tunnel-server` (`nl-tunnel.service`), which joins each tunnel to re-storage.
  `BE3_NL_TUNNEL=0` sends each call as its own request instead, to compare.
- **Behind a proxy, a cache hit costs no round trip.** buck2 asks GetActionResult for every action and, on a hit, reads
  the result's Trees (and its stderr, to show warnings) with BatchReadBlobs: two round trips one after the other, and
  it cannot ask about an action before it has its dependencies' results, so a cache-warm build's dependency chain
  paid them in a row (40 hits, 21 s of a fresh checkout's verify at 160 ms a round trip). So re-storage has calls
  only the relay makes (`projects/monorepo/crates/be-tool-re-storage/proto/relay.proto`, the relay's `results.go`): `Preload` streams
  every result a client was given within the window, each with its Trees and small stdout and stderr, the most
  recently given first, up to 256 MB before gzip (17,000 results, 15 MB gzipped, in 3 s for one branch's builds;
  42,000 and 217 MB before gzip with agents on several), which the relay asks for as it starts (`-preload`, with the token
  the bootstrap passes it) or else at buck2's first lookup, and again after 20 minutes; and `Relay/GetActionResult`
  answers a lookup it did not preload with those blobs in one round trip. The relay answers what it holds for 20
  minutes (`resultsFor`), so that with buck2's hour after it a result's outputs stay inside the window; re-storage
  counts everything it sends as used, which keeps it for its window, and the relay forgets a
  result with any blob the server says it lacks. A fresh checkout's cache-warm `./scripts/verify` at 160 ms took
  47 s before and 21 s with them, its lookups answered in under a millisecond. A server without them answers
  UNIMPLEMENTED and the relay makes the standard calls. re-storage takes 4,096 calls at once on a connection, since a
  tunnel carries a whole build's on one (hyper's default of 200 queued them).
- **Measuring the way.** Every 30 s the relay writes each gRPC method's count and times (a lookup it answered itself
  as `(here)`, or `(relay call)`), each preload's results, bytes and time, and each tunnel's bytes and
  requests, to `target/re-relay.log`; the tunnel-server logs the most bytes that queued behind each GET
  (`journalctl -u nl-tunnel`). `re-relay tunnel-probe -upstream nl.be3.pfg.pw` (the token in `BE3_NL_TOKEN` unless a
  proxy adds it) times each way through the proxy: POSTs up, lines streamed 100 ms apart down, which arrive in bunches
  when the proxy holds a stream back, and one streaming POST, whose lines arrive late when it collects a body first.
- **In a cloud session** the proxy adds `Authorization: Bearer TOKEN` for the host nl.be3.pfg.pw as a network secret,
  and the session's environment sets `BE3_BUILD_SERVER=nl.be3.pfg.pw` and no key, so buck2 sends no header.
- **Storage** is the server's own disk, which survives a reboot. re-storage keeps each blob as a file,
  `/var/lib/re-storage/cas/XX/HASH-SIZE`, or `HASH-SIZE.zst` compressed with zstd as every blob of 64 KiB or more is
  written (linked binaries and rlibs, nearly all the bytes, shrink to a third, and compressing as an upload arrives
  costs it no time); each action result as `ac/XX/HASH-SIZE`; and an index of them in `index.sqlite`: each blob's last
  use, and each result's outputs and slot. The index is written once a second, and a crash loses at most that second,
  since startup also adds any blob file the index lacks. It evicts once the files fill 450 GB (`--max-gb`) of the
  disk, counted in whole 4 KiB blocks, since most blobs are far smaller than one, or once there are 12 million
  (`MAX_BLOBS`: each takes an inode of the disk's 40 million, and memory), when it drops the least recently used that
  no result names first, mostly actions' small inputs, and the worker keeps a file cache of its own of 60 GB
  (`/var/lib/buildbarn/worker/cache`).
  - **Eviction keeps what will be asked for again.** An action's *slot* is its Command, with the contents of the
    `@` files it names (rustc's flags), and with the content hashes in its `buck-out` paths masked: the prelude
    names outputs by content on a build server (`RUST_LOCAL`, profile.bzl), the hash right after a target's
    `__NAME__/`, so two commits' builds of one rlib differ only there. Configuration hashes (right after the cell,
    or after `#`), the target triple, flags and environment keep targets and configurations apart: no two actions
    of one verify share a slot. A slot's newest result (`--keep-versions`) is current, and older ones replaced; a
    result is *stable* when an output's path is under `third-party/` or `projects/monorepo/buck/tools/` (`--stable-path`), what
    seldom changes between commits or deploys. Eviction goes least recently used first within each tier, in order:
    blobs only replaced results name; blobs no result names (sources, toolchain archives); current outputs; and
    stable current outputs, last. A commit's rlibs and test binaries go once later commits replace them, while a
    deploy's third-party outputs for each platform stay however long ago they were last used, and are a small part
    of the whole (about 6 GB compressed for Linux). Evicting a blob drops every result naming it, so a result answers
    only while all its outputs are held, and buck2 runs the action again otherwise.
  - **What a client was told is held stays 90 minutes** (`--window-minutes`). buck2 trusts FindMissingBlobs' answers,
    and the outputs of a result it was given, for `cas_ttl_secs` (an hour, `.buckconfig`), and then sends an Execute
    naming them without asking again; the window adds the relay's 20 minutes and some room. The three move together. Every answer that a blob is held, every read and every result returned marks the blob used, and
    eviction takes nothing used within the window while anything older is left. When nothing is, it takes the first
    tier's least recently used blob there, so what goes is most often an output a newer build replaced, and counts
    it on the dashboard; that is when a daemon can fail with `Record not found`. Agents building on several branches
    at once write 70 GB an hour or more before compression, mostly linked test binaries (be-host's is 670 MB).
  - Nothing is copied elsewhere: a lost server means a new one and a cold cache, whose first `./scripts/verify`
    took about 40 minutes. buck2 remembers for hours which blobs the server holds (the relay for ten minutes, and
    less once the server says one is missing), so after emptying the cache by hand restart every client's daemon
    (`./scripts/buck kill`).
- **One worker runs 16 actions**, one per vCPU. A rustc runs many threads, so a full queue keeps the load far above 16
  (up to 280), and a lone tail action, such as the last big compile or link, gets all 16 vCPUs. The worker's platform
  is `worker_properties`; buck2 names it only in each action's Command, which the scheduler does not read, so the
  scheduler gives every action that platform (`platformKeyExtractor.static`).
- **Builds share the worker, and CI's take what is left.** The scheduler keeps a queue per buck2 command (its
  `tool_invocation_id`, which re-storage passes on with buck2's RequestMetadata), and a free slot goes to the command
  with the fewest actions running, each command's share weighed by its priority, lower first: 2^0.01 a step. So an
  agent that runs several commands at once takes several shares. CI's builds send 1000 and everything else,
  `./scripts/verify` too, sends 0 (`REMOTE_PRIORITY`, projects/monorepo/buck/platforms/profile.bzl), so a
  `./scripts/test` started during a verify, or during a merge queue's build, still gets slots as soon as some free. The
  priority is in the request, not the action, so it changes no cache key. When two commands ask for one action, it
  runs once for both.
- **Only the merge queue's last entry is built.** Every merge queue run shares one concurrency group in
  `.github/workflows/ci.yml`, and the newest cancels the rest: its merge group holds every entry ahead of it. The
  queue is set not to require every entry's checks to pass, so when it passes, the entries ahead merge with it.
- **Speed**, measured when it was set up:
  - `./scripts/verify` with everything cached: 23 s on Buildbarn, 56 s on NativeLink. From a fresh checkout behind a
    proxy with 160 ms to the server (no daemon, no `buck-out`, new relays): 21 s, 47 s without preloading.
  - A cold `./scripts/verify`: 18 minutes.
  - A one-file change to be-lib-geometry, one build alone: 192 s.
  - 8 such builds at once, each a different change, from 3 client VMs: all passed, in 918-1414 s. The CPU was
    86% busy (61% user, 25% system) with no steal, memory peaked at 11 GB, and 50 GB of the cache was in use. It is
    CPU-bound: a second machine would be the way to more.
- **Cost**: €110.99 a month flat with its IPv4 address and 20 TB of traffic, whatever it builds.

### The dashboard

https://nl.be3.pfg.pw/ is a Grafana dashboard of the server and of every build (`projects/monorepo/servers/build/dashboard`).
Caddy lets a browser through when it holds the cookie `be3_dash=NL_DASH_TOKEN` (from
`/var/lib/nl-secrets/caddy.env`); without it, the only page is `/gate`, which asks for the token and sets the cookie.

- **The machine**: node_exporter's CPU by mode (steal is a shared vCPU given to another machine), pressure (the share of
  time something waited for a CPU, memory or the disk), memory and swap, disk and network.
- **The build server**: Prometheus scrapes re-storage's metrics (`re_storage_*`, port 9980) and each Buildbarn
  component's (ports 9981 to 9983, labelled `component`): actions running and queued, from the scheduler's counts of
  actions entering and leaving each stage (it has no gauge of either), queue time, actions finished, each action's
  peak memory as the runner measured it, cache misses (blobs not found, results dropped with an evicted output,
  blobs evicted inside the window), CAS bytes, the bytes of each tier and what was used inside the window, bytes
  evicted per tier, and how far back each tier reaches (when its least recently used blob was used).
  Prometheus keeps a year of these and the machine's (`/var/lib/nl-prometheus`), NativeLink's from before Buildbarn
  among them.
- **Builds**: every build sends a record when buck2 finishes (projects/monorepo/crates/be-lib-build-record, from buck2's event log) to
  `/__be3-stats/build` with the build token, when it built on a named server: be-tool-verify for `./scripts/verify` and
  `./scripts/ci`, and the bootstrap for `./scripts/test` and `./scripts/buck` build, run (before the program starts),
  test and bxl. `nl-stats.py` keeps them in `/var/lib/nl-stats/builds.db`: how long buck2 took, the actions that ran
  and were cached, their total queue time, the critical path, every test run and every other action over 10 s. Its
  kind is the command (`verify`, `test`, `build`, `run`, `bxl`), with `-cloud` behind a proxy; in CI it is `ci-EVENT`
  for `./scripts/ci` and `ci-EVENT-COMMAND` for the rest. `target/build-record.json` is the last one sent. Ask it
  anything with `sqlite3 /var/lib/nl-stats/builds.db` on the server.
- **Server time per build**: `nl-stats.py` also follows bb-worker's log, where each action it ran carries its CPU time,
  when it took and gave back its worker slot, and the buck2 invocation id (the build record's id), and sums them in
  `build_cpu`, keeping its place in `journal_position`. How long a build would take with the server to itself is at
  least the longer of its slot time over the 16 slots (a hung test holds a slot without using CPU, so CPU time
  understates it) and its time less its critical path's queueing. The total `queue_seconds` of a build sums every action's,
  so it exceeds the build's own time when actions queue side by side; and an action Buildbarn joined to one another
  build asked for first reports that one's queue time and counts for that build.
- The dashboard is `build-server.json`; the UI cannot save changes to it, so change the file and deploy.

## When a build keeps failing

Behind an HTTPS proxy, as in a cloud session, buck2 reaches nl.be3.pfg.pw through `scripts/internal/re-relay`
(projects/monorepo/guides/buck2.md), whose errors are in `target/re-relay.log`.

- **`unexpected EOF`, `context canceled`, a connection reset**: a dropped call. buck2 fails with
  an infrastructure error and `./scripts/buck` retries the command (three runs in all), finding
  what finished cached. Failing every time means the server is down or overloaded. The proxy
  also cuts every call after five minutes; the relay then repeats the `Execute`, which joins the
  running action (`broke off ..., making it again` in its log), and buck2 sees nothing.
- **`http2 error`, `KeepAliveTimedOut`**: this machine is short of memory (`free -m`), so buck2 is too slow to answer
  the server, which looks like an outage. Each checkout keeps its own daemon and relay, 1 to 3 GB together once it
  has built the apps: run `./scripts/buck kill` in the worktrees that build nothing, kill their relays by PID
  (below), and run the command again.
- **`Failed to obtain input file ...: Record not found`**, or another `Record not found` from the server: it lost a blob
  that a client remembers it holding. re-storage does that only when the disk holds nothing used longer ago than the
  window (Storage, above), or when its cache was emptied by hand. Two layers remember. The relay recovers by itself: when an `Execute` is refused FAILED_PRECONDITION, or a read
  NOT_FOUND, it forgets the blobs the server named (or, when it named none, all it remembered), logging `forgot ...`
  with the digests and why. buck2's daemon does not: it keeps its own record of what `FindMissingBlobs` answered for
  `cas_ttl_secs` (an hour), never forgets on a refused `Execute`, and so
  never asks the relay again or uploads; buck2's restarter (on in .buckconfig) does not count that refusal as
  corrupt state. buck2 exits 3 for it, as for an action that failed, so `./scripts/buck` tells the two apart by the
  relay's log: when a run exits 3 and the log gained a `forgot` line during it, it runs `buck2 kill` and tries again,
  and the new daemon asks the relay, which has forgotten, and uploads. With no proxy there is no relay to log it:
  `./scripts/buck kill` and run the command again. If it keeps failing, in order:
  kill this checkout's relay (each checkout, a worktree included, runs its own,
  `target/tools/re-relay-*/re-relay serve` under that checkout, and it outlives `./scripts/buck kill`;
  `pgrep -a re-relay` lists them; kill this checkout's by PID, and the next `./scripts/buck` starts it again;
  a removed agent worktree leaves its own running, under a path that no longer exists: kill those too);
  then `./scripts/buck kill`, kill the relays and `rm -rf ~/.buck/buckd buck-out` together before running it.
- **`could not run ...: No such file`** after a full disk forced clearing part of `buck-out`:
  the daemon still believes the outputs it deleted exist. `./scripts/buck kill`, then remove all of
  `buck-out`, never only part of it.
- **`Failed to create build directory "...": file exists`**: a worker left behind the directory of
  an action it did not finish, which is named after the action's digest. That action fails each
  time it is run, so retrying does not help, while the same action with other inputs passes.
  Someone with access to the server has to remove the directory: say which one the error names.
- **`the proxy answered 401 Unauthorized`**: the session has no key for that server
  (`credentials missing`) or a refused one (`invalid token`).
- **A test's output**: `./scripts/test` prints it from the `--event-log` buck2 test wrote, or
  what buck2 said when a test did not run. Each run has an event log of its own, gone once it
  ends, so runs in one checkout at once do not mix.
- **A test that hangs**: a test run is stopped after `TEST_TIME_LIMIT` (projects/monorepo/buck/dev/test.bzl);
  libtest's `has been running for over 60 seconds` line names it. Build the binary with
  `./scripts/buck build -M all //projects/<project>/crates/X:test --show-full-output` and run it here with a name filter
  and `CARGO_MANIFEST_DIR=$PWD/crates/X` (painting tests need it). A timing-dependent hang can
  take dozens of runs; run several copies at once in a loop, and
  `gdb -p PID -batch -ex 'thread apply all bt'` shows what a hung one waits on. A `run_apart`
  crate's binary (projects/monorepo/guides/buck2.md) runs every test its filter matches in one process, which buck
  never does: process-wide state (be-block-type-host's registry of types, a
  test's counters) carries from one to the next, so a test that fails only there may read what
  an earlier one left. Run it with `--exact` and the full name to run one alone.
