load("@prelude//test/inject_test_run_info.bzl", "inject_test_run_info")
load("@root//projects/monorepo/buck:project.bzl", "project_settings")
load("@root//projects/monorepo/buck/platforms:profile.bzl", "LOCAL_BUILD", "REMOTE_PRIORITY", "RUN_HERE")
load("@root//projects/monorepo/buck/tools:defs.bzl", "worker_properties")

# How long a test may run before projects/monorepo/crates/be-tool-run-test stops it. A test that
# hangs would otherwise hold its worker until the build server gives up on it,
# and every later run of the same action would wait on that one. An action is a
# whole group of host tests (projects/be3/crates/be-host-tests/apps.bzl), whose slowest took
# under 3 minutes on a loaded build server, so a hung group gives up its slot in
# 5. A thorough test (THOROUGH) is costly by nature and has longer.
TEST_TIME_LIMIT = "5m"
THOROUGH_TIME_LIMIT = "20m"

# The accepted snapshots, by path from the root, whose tests run a second time
# (_again) even when they make what the checkout holds: ./scripts/ci on a pull
# request names those the pull request changed (`-c monorepo.again=PATH,...`, the
# bootstrap's verify.rs), so that a run after the snapshot was accepted, whether
# by the author's verify or by CI's own autofix, still says whether it is flaky.
# It is read here, when this file loads, on purpose: it decides only whether
# _again declares its actions, and is in none of their digests, so a new list
# analyses the tests again and runs nothing that has run before. Passed into an
# action's command or environment it would make every second run a new action.
_AGAIN = [path for path in read_root_config("monorepo", "again", "").split(",") if path]

# The label of a thorough test: one that stays costly however it is written, which
# ./scripts/verify leaves out and ./scripts/verify --thorough runs alone
# (projects/monorepo/buck/dev/verify.bxl; projects/monorepo/guides/buck2.md, What verify builds, names each and why).
# A thorough test that makes snapshots compares them in the thorough part, and the
# snapshot-tests part keeps them when it runs alone.
THOROUGH = "thorough"

# What a test runs, for ./scripts/verify and ./scripts/test --update
# (projects/monorepo/buck/dev/verify.bxl and projects/monorepo/buck/dev/test.bxl), which run it as an action
# (run_test) rather than through buck2 test: `launcher` is projects/monorepo/crates/be-tool-run-test with the test's
# own flags, to which a runner adds its output flags, then "--" and `command`.
# `hidden` is what the test reads that the command does not name under buck2
# test, such as the accepted snapshots, which run_test's actions leave out. A
# test that `makes_snapshots` writes what it makes into MADE_SNAPSHOTS, and `compare`,
# its project's snapshot_compare (projects/monorepo/buck/project.bzl), compares that with
# `snapshots`, the accepted ones, and `snapshot_sources`, the test's sources, for it to say
# which snapshots they name that the test made none of (its out/missing). `parts` is a run_apart test's tests, one be_test a test
# file, by its part's name; such a test has no [run] of its own, and `runs` is
# each part's [run], or each group's when it has groups (cargo_test in
# projects/monorepo/buck/rust/defs.bzl), where any other test's is its own. `flakes` is, the same
# way, each snapshot test's report of a second run (_again). `libtest` is a part's
# test, the full name it runs with --exact, and empty for any other test. `names` is a file
# of the full names of the test's tests, one a line, which its language's rules make
# (rust_test_names in projects/monorepo/buck/rust/defs.bzl) for ./scripts/test NAME to find it
# (test.bxl's names), or None; `part_labels` is each part's target, by its name.
TestRunInfo = provider(
    fields = {
        "command": provider_field(typing.Any),
        "compare": provider_field(typing.Any),
        "env": provider_field(dict),
        "flakes": provider_field(list),
        "hidden": provider_field(list),
        "launcher": provider_field(typing.Any),
        "libtest": provider_field(str),
        "local": provider_field(bool),
        "makes_snapshots": provider_field(bool),
        "names": provider_field(typing.Any),
        "part_labels": provider_field(dict),
        "parts": provider_field(dict),
        "runs": provider_field(list),
        "snapshot_sources": provider_field(list),
        "snapshots": provider_field(list),
    },
)

# Where buck2 test runs a test: a worker, which can answer a test that passed
# from its cache, or this machine, for a local build, for a test that must run
# here, and with that same cache when the command's actions run here (RUN_HERE).
def _executor(local: bool):
    if local or LOCAL_BUILD:
        return CommandExecutorConfig(local_enabled = True, remote_enabled = False)
    return CommandExecutorConfig(
        allow_cache_uploads = RUN_HERE,
        local_enabled = RUN_HERE,
        priority = REMOTE_PRIORITY,
        remote_cache_enabled = True,
        remote_enabled = not RUN_HERE,
        remote_execution_properties = worker_properties(),
        remote_execution_use_case = "buck2-default",
    )

# What runs a test, through projects/monorepo/crates/be-tool-run-test, for :test's [run] (what
# ./scripts/verify builds, projects/monorepo/buck/dev/verify.bxl) and for ./scripts/test --update
# (projects/monorepo/buck/dev/test.bxl) alike: an action whose inputs have not changed comes from
# the cache, where buck2 test runs a test again unless a worker ran it. It
# returns the directory or file `name`, by `mode`:
#
# - "passed": a file, written when the test passes. The action fails, with the
#   test's output, when the test does, and is not cached then.
# - "snapshots": a directory, for a test that makes snapshots. The test's action
#   has none of the accepted snapshots among its inputs: it writes every
#   snapshot it makes (MADE_SNAPSHOTS) into `name`-made, and a second action,
#   which the project's snapshot_compare runs, compares those with the accepted
#   ones and writes the ones that changed or are new to changed/ and, for each
#   snapshot made, the SHA-256 of the accepted snapshot it compared with to
#   used/ (that of nothing when there was none), so that the snapshots
#   themselves are never downloaded; ./scripts/verify copies into the package's
#   snapshots the ones in changed/ whose accepted snapshot still has that
#   hash, or under --check fails on them. So a test's cached result is keyed
#   on its code alone: one that makes a different snapshot from run to run
#   gives the same one from the cache until its code changes, rather than one
#   that flips with the accepted snapshot it read. The test's action fails as
#   "passed" does.
# - "record": a directory holding status, the test's exit status, log, its
#   output, and changed/, the snapshots that changed when `update` is set,
#   compared after the test as "snapshots" does; without `update` a snapshot
#   that changed fails the status instead. The test's action succeeds when the
#   test fails, so that its output is kept, and so a failure is cached like a
#   pass: env is where a caller puts what makes a run asked for again a new
#   action (test.bxl's --again). One that ran on a builder's machine is not
#   uploaded: its failure may be the machine's.
#
# filters go to the test after the command, such as libtest's name filters.
def run_test(
    actions, info: TestRunInfo, name: str, mode: str, filters: list = [], update: bool = False, env: dict = {}, identifier: str | None = None
) -> Artifact:
    return _run_test(actions, info, name, mode, filters, update, env, identifier).out

# run_test, with what the snapshots' second run (_again) needs: `ran`, the
# snapshots the test made, and `changed`, a file naming those that are new or
# differ from the accepted ones, which are None unless the test makes snapshots
# and mode is "snapshots".
def _run_test(actions, info: TestRunInfo, name: str, mode: str, filters: list, update: bool, env: dict, identifier: str | None):
    flag = {"passed": "--passed", "record": "--record", "snapshots": "--snapshots"}[mode]
    compared = info.makes_snapshots and mode != "passed"
    if mode == "passed":
        out = actions.declare_output(name)
    elif mode == "snapshots":
        out = actions.declare_output(name, dir = True, has_content_based_path = False)
    else:
        out = actions.declare_output(name, dir = True)
    ran = actions.declare_output(name + "-made" if mode == "snapshots" else name + "-record", dir = True) if compared else out
    actions.run(
        cmd_args(info.launcher, flag, ran.as_output(), "--", info.command, filters, hidden = [] if compared else info.hidden),
        allow_cache_upload = False if mode == "record" else None,
        category = {"passed": "test_run", "record": "test", "snapshots": "snapshot_test"}[mode],
        env = info.env | env,
        identifier = identifier,
        local_only = info.local,
    )
    if not compared:
        return struct(names = None, out = out, ran = None)
    names = actions.declare_output(name + "-names") if mode == "snapshots" else None
    accepted = actions.symlinked_dir(name + "-accepted", {snapshot.basename: snapshot for snapshot in info.snapshots})
    actions.run(
        cmd_args(
            info.compare,
            "--made",
            ran.project("made") if mode == "record" else ran,
            ["--record", ran] if mode == "record" else [],
            "--accepted",
            accepted,
            "--out",
            out.as_output(),
            ["--update"] if mode == "snapshots" or update else [],
            ["--names", names.as_output()] if names else [],
            [["--source", source] for source in info.snapshot_sources] if mode == "snapshots" else [],
        ),
        category = "snapshot_compare",
        identifier = identifier,
    )
    return struct(names = names, out = out, ran = ran if names else None)

# A snapshot test's second run, which says whether its snapshots are flaky: when
# the first run (`ran`, the run_test `name`) made a snapshot that is new or
# differs from the accepted one, or one of `again` (`names` says which it made
# and which changed), the test runs once more as run_test's "record" does,
# and the project's snapshot_compare with --again compares what it made with what the
# first run made, writing `flaky` (a line for each difference, empty when the
# runs agree), changed/ and the second run's log. It only reports: the test's
# own actions and the snapshots they made stay as they are, and
# projects/monorepo/crates/be-tool-verify prints what it found. When nothing changed it is an
# empty directory and nothing runs. The second run's action is keyed, as the
# first's is, on the test's code, so it runs once per build of the test whose
# snapshots changed and comes from the cache after that.
def _again(actions, info: TestRunInfo, name: str, ran: Artifact, names: Artifact, again: list[str]) -> Artifact:
    report = actions.declare_output(name + "-again", dir = True)

    def run_again(ctx, artifacts, outputs):
        out = outputs[report]
        made = [line.split(" ", 1) for line in artifacts[names].read_string().splitlines()]
        if not [True for state, snapshot in made if state == "changed" or snapshot in again]:
            ctx.actions.symlinked_dir(out, {})
            return
        record = ctx.actions.declare_output(name + "-again-record", dir = True)
        ctx.actions.run(
            cmd_args(info.launcher, "--record", record.as_output(), "--", info.command),
            allow_cache_upload = False,
            category = "snapshot_test_again",
            env = info.env,
            local_only = info.local,
        )
        ctx.actions.run(
            cmd_args(
                info.compare,
                "--again",
                "--made",
                record.project("made"),
                "--record",
                record,
                "--accepted",
                ran,
                "--out",
                out.as_output(),
            ),
            category = "snapshot_flaky",
        )

    actions.dynamic_output(dynamic = [names], f = run_again, inputs = [], outputs = [report.as_output()])
    return report

# A test's [run], and for a snapshot test the report of its second run.
def _run(ctx: AnalysisContext, info: TestRunInfo) -> (Artifact, list):
    if not info.makes_snapshots:
        return run_test(ctx.actions, info, "passed", "passed"), []
    ran = _run_test(ctx.actions, info, "snapshots", "snapshots", [], False, {}, None)
    accepted = {ctx.label.package + "/" + snapshot.short_path: snapshot.basename for snapshot in info.snapshots}
    again = [accepted[path] for path in _AGAIN if path in accepted]
    return ran.out, [_again(ctx.actions, info, "snapshots", ran.ran, ran.names, again)]

# Every test: harness, a RunInfo, run with args and env through
# projects/monorepo/crates/be-tool-run-test, for buck2 test and as the action [run] alike. An
# LD_LIBRARY_PATH in env is the test's alone (the launcher's --library-path),
# so a sysroot's libc in it does not load into the launcher. manifest is the
# crate's Cargo.toml, whose directory is the test's CARGO_MANIFEST_DIR, for a
# test that reads its snapshots/ from there. A local test, which needs this
# machine (a browser), runs here and has no time limit.
def _be_test_impl(ctx: AnalysisContext) -> list[Provider]:
    env = dict(ctx.attrs.env)
    library_path = env.pop("LD_LIBRARY_PATH", None)
    if ctx.attrs.manifest:
        env["CARGO_MANIFEST_DIR"] = cmd_args(ctx.attrs.manifest, parent = 1)
    launcher = cmd_args(
        ctx.attrs._launcher[RunInfo],
        ["--library-path", library_path] if library_path != None else [],
        [] if ctx.attrs.local else ["--time-limit", THOROUGH_TIME_LIMIT if THOROUGH in ctx.attrs.labels else TEST_TIME_LIMIT],
        ["--one-test"] if ctx.attrs.libtest else [],
    )
    fields = dict(
        command = cmd_args(ctx.attrs.harness[RunInfo], ctx.attrs.args),
        compare = ctx.attrs.compare[RunInfo] if ctx.attrs.compare else None,
        env = env,
        hidden = ctx.attrs.snapshots,
        launcher = launcher,
        libtest = ctx.attrs.libtest,
        local = ctx.attrs.local,
        makes_snapshots = ctx.attrs.compare != None,
        names = ctx.attrs.names,
        part_labels = {name: str(part.label.raw_target()) for name, part in ctx.attrs.parts.items()},
        parts = {name: part[TestRunInfo] for name, part in ctx.attrs.parts.items()},
        snapshot_sources = ctx.attrs.snapshot_sources,
        snapshots = ctx.attrs.snapshots,
    )
    sub_targets = {}
    if ctx.attrs.parts:
        # Run as its groups when it has them, else as its parts.
        ran = (ctx.attrs.groups or ctx.attrs.parts).values()
        runs = [part[DefaultInfo].sub_targets["run"][DefaultInfo].default_outputs[0] for part in ran]
        flakes = [flake for part in ran for flake in part[TestRunInfo].flakes]
    else:
        run, flakes = _run(ctx, TestRunInfo(flakes = [], runs = [], **fields))
        sub_targets["run"] = [DefaultInfo(default_output = run)]
        if flakes:
            sub_targets["again"] = [DefaultInfo(default_output = flakes[0])]
        runs = [run]
    info = TestRunInfo(flakes = flakes, runs = runs, **fields)
    command = cmd_args(launcher, "--", info.command, hidden = info.hidden)
    sub_targets["command"] = [_command(ctx, info)]
    providers = [
        info,
        DefaultInfo(default_outputs = ctx.attrs.harness[DefaultInfo].default_outputs, sub_targets = sub_targets),
    ]
    if ctx.attrs.parts:
        # buck2 test runs a run_apart test as its groups or else its parts,
        # which be_test names in its tests attribute, each as a test of its
        # own, side by side: all of them in one process outlast buck2 test's
        # time limit.
        return providers
    remote = not (ctx.attrs.local or LOCAL_BUILD)
    return providers + inject_test_run_info(
        ctx,
        ExternalRunnerTestInfo(
            command = [command],
            default_executor = _executor(ctx.attrs.local),
            env = env,
            labels = ctx.attrs.labels + (["local"] if ctx.attrs.local else []),
            run_from_project_root = True,
            supports_test_execution_caching = remote,
            type = ctx.attrs.test_type,
            use_project_relative_paths = True,
        ),
    )

# The test's [command]: a JSON file of the launcher with the test's own flags,
# the command and the environment, by paths from the root, with all of them as
# its other outputs, for a tool that runs the test itself through the launcher,
# adding its own flags (a later --time-limit wins), as be-tool-local's `stress`
# does many times at once.
def _command(ctx: AnalysisContext, info: TestRunInfo) -> DefaultInfo:
    described = ctx.actions.declare_output("command.json")
    inputs = ctx.actions.write_json(
        described,
        {
            "command": info.command,
            "env": {key: cmd_args(value) for key, value in info.env.items()},
            "launcher": info.launcher,
        },
        pretty = True,
        with_inputs = True,
    )
    return DefaultInfo(default_output = described, other_outputs = [inputs])

_be_test = rule(
    attrs = {
        "args": attrs.list(attrs.arg(), default = []),
        "compare": attrs.option(attrs.exec_dep(providers = [RunInfo]), default = None),
        "env": attrs.dict(default = {}, key = attrs.string(), value = attrs.arg()),
        "groups": attrs.dict(default = {}, key = attrs.string(), value = attrs.dep(providers = [TestRunInfo])),
        "harness": attrs.dep(providers = [RunInfo]),
        "labels": attrs.list(attrs.string(), default = []),
        "libtest": attrs.string(default = ""),
        "local": attrs.bool(default = False),
        "manifest": attrs.option(attrs.source(), default = None),
        "names": attrs.option(attrs.source(), default = None),
        "part_of": attrs.string(default = ""),
        "parts": attrs.dict(default = {}, key = attrs.string(), value = attrs.dep(providers = [TestRunInfo])),
        "snapshot_sources": attrs.list(attrs.source(), default = []),
        "snapshots": attrs.list(attrs.source(), default = []),
        "test_type": attrs.string(default = "custom"),
        "_inject_test_env": attrs.default_only(attrs.dep(default = "prelude//test/tools:inject_test_env")),
        "_launcher": attrs.default_only(attrs.exec_dep(default = "root//projects/monorepo/crates/be-tool-run-test:bin", providers = [RunInfo])),
    },
    impl = _be_test_impl,
)

# A test, which ./scripts/verify runs ([tests] or [snapshot-tests],
# projects/monorepo/buck/dev/verify.bxl) wherever it is, on its default_target_platform if it
# names one: a crate's :test or any other, but not a part or group of one
# (part_of, its :test), which verify runs only as that test runs it.
# A test with parts is no test of its own under buck2 test, which runs its
# groups or parts instead (the tests attribute, which buck2 test follows).
def be_test(name, part_of = None, **kwargs):
    _be_test(name = name, part_of = part_of or "", tests = list((kwargs.get("groups") or kwargs.get("parts", {})).values()), **kwargs)

# The attributes of a test that makes snapshots, for a macro to pass to be_test: its project's
# snapshot_compare (projects/monorepo/buck/project.bzl), the accepted snapshots, every file in
# the package's snapshots/, and `sources`, the test's sources.
def snapshot_attrs(sources = []):
    settings = project_settings()
    if not settings["snapshot_compare"]:
        fail("a test that makes snapshots needs its project's snapshot_compare (projects/monorepo/buck/project.bzl)")
    return {"compare": settings["snapshot_compare"], "snapshot_sources": sources, "snapshots": native.glob(["snapshots/*"])}
