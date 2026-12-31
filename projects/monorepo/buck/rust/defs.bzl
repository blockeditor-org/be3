load("@root//:platforms.bzl", "PLANS", "PLAN_SETTINGS")
load("@root//projects/monorepo/buck:project.bzl", "project_settings")
load("@root//projects/monorepo/buck/dev:test.bzl", "THOROUGH", "be_test", "snapshot_attrs")
load("@root//projects/monorepo/buck/dev:verify.bzl", "package_fix")
load("@root//projects/monorepo/buck/platforms:plans.bzl", "per_plan")
load("@root//projects/monorepo/buck/platforms:profile.bzl", "RUST_LOCAL", "SYMBOL_FLAGS", "dev_only", "opt_flags")
load(":inputs.bzl", "cargo_inputs")
load(":layers.bzl", "check_layers")

# The rules for a workspace crate, filled in from its Cargo.toml through the
# crate's facts: its PACKAGE file, which ./scripts/buckify generates from
# cargo's own plans and which sets them as the package value rust.crate, so a
# change to one crate's dependencies re-evaluates that crate's package alone. A
# BUCK file passes what Cargo.toml cannot say as arguments: extra_deps and env
# are added to what the macro works out, and anything else goes to the rule as
# it is. Where a crate's dependencies or features differ between platforms, the
# macro selects them by plan, with the settings in PLAN_SETTINGS.

def _facts():
    crate = native.read_package_value("rust.crate")
    if crate == None or crate["package"] != native.package_name():
        fail(
            "{} is not a workspace member cargo knows about: it has no PACKAGE of its own setting rust.crate. Run ./scripts/buckify, which generates it from Cargo.toml.".format(
                native.package_name()
            )
        )
    return crate

# A crate package's own targets beside the ones its BUCK file asks for: :fix
# (projects/monorepo/buck/dev/verify.bzl) and :cargo-inputs (inputs.bzl, what buckify plans the
# crate from), after checking the crate's dependencies against the layers in
# layers.bzl. Every crate's BUCK file calls it once, before any other macro
# here or in projects/be3/buck/wasm/defs.bzl, unless it calls cargo_crate(), which calls it.
def cargo_package():
    check_layers(_facts())
    settings = project_settings()
    package_fix(
        exclude = ["PACKAGE"],
        fixers = [settings["rust_fixer"] or "root//projects/monorepo/buck/rust:fix-rust", "root//projects/monorepo/buck/rust:rustfmt"],
        globs = ["**/*.rs"] + settings["rust_crate_files"],
    )
    cargo_inputs()

# The crate's facts, for a macro that defines one of its targets.
def _crate():
    crate = _facts()
    if not native.rule_exists("cargo-inputs"):
        fail(
            "{}'s BUCK file defines a target before calling cargo_package(), which every crate's BUCK file calls first unless it calls cargo_crate()".format(
                native.package_name()
            )
        )
    return crate

# One value per platform, as a select() when they differ and a plain list when
# they do not. A platform cargo never planned the crate for gets nothing, since
# _compatible makes the crate's targets incompatible with it.
def _per_platform(crate, pick, extra = []):
    values = {platform: sorted(pick(entry) + extra) for platform, entry in crate["platforms"].items()}
    if not values:
        return sorted(extra)
    distinct = []
    for value in values.values():
        if value not in distinct:
            distinct.append(value)
    if len(distinct) == 1:
        return distinct[0]
    return select({"DEFAULT": []} | {setting: values.get(plan, []) for plan, setting in PLAN_SETTINGS.items()})

# The dependencies a crate renames in its Cargo.toml (`beui = { package = "beui-documents" }`), name
# to label, per platform as _per_platform gives its deps.
def _per_platform_named(crate, pick):
    values = {platform: pick(entry) for platform, entry in crate["platforms"].items()}
    distinct = []
    for value in values.values():
        if value not in distinct:
            distinct.append(value)
    if len(distinct) <= 1:
        return distinct[0] if distinct else {}
    return select({"DEFAULT": {}} | {setting: values.get(plan, {}) for plan, setting in PLAN_SETTINGS.items()})

# What makes a crate's targets incompatible with every platform cargo did not
# plan it for (PLANS in projects/monorepo/crates/be-tool-buck/src/plan.rs says which), so that one
# asked for there, such as an app crate built for anything but the guest's
# wasi, fails when the build is configured, rather than building with no
# dependencies. It names a constraint no platform has, which buck2's error
# names. The settings are the ones the root PACKAGE picks a plan by. A binary
# or an example is compatible only with the plans that build it, which may be
# fewer than the crate's (`cargo build --lib` builds none), as `plans` names
# them.
def _planned(crate, plans = None):
    if plans == None:
        plans = crate["platforms"].keys()
    unplanned = [plan for plan in PLAN_SETTINGS if plan not in plans]
    if not unplanned:
        return []
    return select(
        {"DEFAULT": []}
        | {PLAN_SETTINGS[plan]: ["root//projects/monorepo/buck/constraints:planned_by_cargo"] for plan in unplanned}
        | {PLAN_SETTINGS[plan]: [] for plan in plans}
    )

def _compatible(crate, kwargs, plans = None):
    planned = _planned(crate, plans)
    if planned:
        kwargs["target_compatible_with"] = kwargs.get("target_compatible_with", []) + planned

def _env(crate, crate_name, env):
    base = {
        "CARGO_CRATE_NAME": crate_name,
        "CARGO_MANIFEST_DIR": native.package_name(),
        "CARGO_PKG_NAME": crate["name"],
        "CARGO_PKG_VERSION": crate["version"],
    }
    base.update(env)
    return base

# Files a build script or proc macro reads at CARGO_MANIFEST_DIR: the crate's
# own resources, and foreign ones, a target mapped to its path from the root,
# such as another crate's WIT files that this crate's WIT uses, and those its
# project's settings name: its rust_crate_files the crate has, and the
# rust_manifest_sources of the crates it depends on (projects/monorepo/buck/project.bzl).
def cargo_manifest_sources(resources = [], foreign_resources = {}):
    settings = project_settings()
    sources = {"Cargo.toml": native.package_name() + "/Cargo.toml"}
    for resource in resources + native.glob(settings["rust_crate_files"]):
        sources[resource] = native.package_name() + "/" + resource
    sources.update(foreign_resources)
    crate = native.read_package_value("rust.crate")
    for entry in settings["rust_manifest_sources"]:
        if _depends_on_any(crate, entry["deps"]):
            sources.update(entry["sources"])
    return sources

def _depends_on_any(crate, deps):
    if crate == None:
        return False
    for entry in crate["platforms"].values():
        for dep in entry["deps"] + entry.get("test_deps", []):
            if dep in deps:
                return True
    return False

# A library's sources, non-Rust files read at compile time included. Tests take
# all of src/** but src/bin/**, so an asset under a tests/ directory reaches the
# tests and not the library. Sources sit at their path in the package, not under
# CARGO_MANIFEST_DIR, so a file a proc macro reads from there is passed as
# `resources` (be-sdk-type-api's WIT is).
def cargo_library_sources():
    return native.glob(
        ["src/**"],
        exclude = [
            "src/bin/**",
            "src/**/tests.rs",
            "src/**/tests/**",
            "src/**/main_tests.rs",
            "src/**/main_tests/**",
        ],
    )

def cargo_test_sources():
    return native.glob(["src/**"], exclude = ["src/bin/**"])

# A binary or example in a crate with a library takes only its root file, or the
# root's directory when it is a main.rs below src/ or examples/.
def _target_sources(crate, root):
    if crate["library"] == None:
        return cargo_library_sources()
    if root.endswith("/main.rs") and root != "src/main.rs":
        return native.glob([root.removesuffix("main.rs") + "**"])
    return [root]

# The flags every first-party crate is built with on a plan's platform (rustc_flags,
# projects/monorepo/buck/platforms/plans.bzl), such as a cfg its project marks the platform by.
def _plan_flags():
    return per_plan(PLANS, lambda plan: plan["rustc_flags"] or None, [])

# Cargo.toml's [profile.dev.package] settings for the crate and its plan's flags,
# ahead of the flags its BUCK file passes, at a workspace crate's opt level
# (OPT_LEVELS in projects/monorepo/buck/platforms/profile.bzl). No -Zthreads: with more than
# one thread rustc's output differs from run to run.
def _rustc_flags(crate, kwargs):
    if "srcs" in kwargs:
        fail("Rust sources are inferred; srcs is not supported")
    return SYMBOL_FLAGS + opt_flags("member") + dev_only(crate.get("profile_flags", [])) + _plan_flags() + kwargs.pop("rustc_flags", [])

# A proc macro's own visibility, which the root PACKAGE's default cannot give:
# the prelude's rust_library makes it an alias of the library, and gives the
# alias the visibility it was passed or none at all, where the library takes
# the package default.
def proc_macro_visibility(proc_macro, kwargs):
    if proc_macro and "visibility" not in kwargs:
        return {"visibility": ["PUBLIC"]}
    return {}

# The crate's library, named after the package. Another build of it, such as
# one for a fuzz target, takes a name and extra_features.
def cargo_library(name = None, extra_deps = [], extra_features = [], extra_srcs = [], resources = [], foreign_resources = {}, env = {}, **kwargs):
    crate = _crate()
    library = crate["library"]
    _compatible(crate, kwargs)
    native.rust_library(
        name = name or crate["name"],
        crate = library["crate"],
        crate_root = library["crate_root"],
        deps = _per_platform(crate, lambda entry: entry["deps"], extra_deps),
        edition = crate["edition"],
        env = _env(crate, library["crate"], env),
        features = _per_platform(crate, lambda entry: entry["features"], extra_features),
        mapped_srcs = cargo_manifest_sources(resources, foreign_resources),
        named_deps = _per_platform_named(crate, lambda entry: entry.get("named_deps", {})),
        proc_macro = library["proc_macro"],
        rustc_flags = _rustc_flags(crate, kwargs),
        srcs = cargo_library_sources() + extra_srcs,
        **(kwargs | proc_macro_visibility(library["proc_macro"], kwargs) | RUST_LOCAL),
    )

# The library's own tests, which are #[cfg(test)] modules in its sources, with
# the dev-dependencies added, compiled as :test-harness and run as :test, a
# be_test (projects/monorepo/buck/dev/test.bzl), with env at compile time and run time and run_env
# at run time alone. A proc macro's tests need proc_macro named, since rustc
# takes no --extern for it by itself. LD_LIBRARY_PATH is the test's at run time
# alone: a sysroot's libc in it would load into the compiler.
#
# A test with `snapshots` writes what it makes into MADE_SNAPSHOTS, which its project's
# snapshot_compare compares with the accepted ones in the crate (snapshot_attrs), after its
# own action (run_test in projects/monorepo/buck/dev/test.bzl).
# projects/be3/crates/be-host-tests is one: be-host with its apps, driven headless. With
# run_apart, each test file is a :test-<file> of its own, so the files run
# side by side on workers rather than in one process, and a test that fails
# costs only its own snapshots rather than every one the crate accepts, since a
# failed action keeps no outputs; :test runs them all. A file under src/tests/
# is named by its stem, one in a module's tests/ by its path, such as
# :test-graph-tests-<file> for src/graph/tests/<file>.rs. apart_env adds to
# run_env for the files it names, as projects/be3/crates/be-host-tests names each test's own
# app.
#
# groups, by name, are files a run_apart test runs together, each group in one
# process, one test after another (--test-threads=1), as :test-<group> with its
# env added to run_env: projects/be3/crates/be-host-tests runs the tests that stage the same
# apps against one be-host (projects/be3/guides/testing_a_gui.md, 6, Shared starts). A group
# whose entry has `thorough` is a thorough test of its own (THOROUGH in
# projects/monorepo/buck/dev/test.bzl), not one of :test's, and each snapshot a
# file of it makes has the file's name first, so that verify knows whose it is
# without running it. Each
# file still has its :test-<file>, which runs it alone, and which ./scripts/test
# NAME runs; :test, which ./scripts/verify and buck2 test run, is then its
# groups, and every file must be in one.
#
# thorough names files under src/tests/, by stem, whose test costs too much for
# every verify: :test leaves each out, and it is a thorough test of its own
# (THOROUGH in projects/monorepo/buck/dev/test.bzl), :test-<file>.
def cargo_test(
    name = "test",
    extra_deps = [],
    env = {},
    snapshots = False,
    run_apart = False,
    run_env = {},
    apart_env = {},
    groups = {},
    resources = [],
    foreign_resources = {},
    labels = [],
    thorough = [],
    **kwargs,
):
    crate = _crate()
    library = crate["library"]
    _compatible(crate, kwargs)
    rustc_flags = _rustc_flags(crate, kwargs)
    if library["proc_macro"]:
        rustc_flags = rustc_flags + ["--extern", "proc_macro"]
    compile_env = _env(crate, library["crate"], {key: value for key, value in env.items() if key != "LD_LIBRARY_PATH"})
    native.rust_binary(
        name = name + "-harness",
        crate = library["crate"],
        crate_root = library["crate_root"],
        deps = _per_platform(crate, lambda entry: entry["deps"] + entry["test_deps"], extra_deps),
        edition = crate["edition"],
        env = compile_env,
        features = _per_platform(crate, lambda entry: entry["test_features"]),
        mapped_srcs = cargo_manifest_sources(resources, foreign_resources),
        named_deps = _per_platform_named(crate, lambda entry: entry.get("named_deps", {}) | entry.get("test_named_deps", {})),
        rustc_flags = rustc_flags + ["--test"],
        srcs = cargo_test_sources(),
        **(kwargs | RUST_LOCAL),
    )
    test = dict(
        harness = ":" + name + "-harness",
        labels = labels,
        test_type = "rust",
        **{key: kwargs[key] for key in ["default_target_platform", "target_compatible_with", "visibility"] if key in kwargs},
    )
    if snapshots:
        test.update(manifest = "Cargo.toml", **snapshot_attrs(native.glob(["src/**/*.rs"], exclude = ["src/bin/**"])))
    run_env = compile_env | env | run_env
    parts = {}
    if run_apart:
        tests = {}
        files = {}
        for file in native.glob(["src/**/tests/*.rs"]):
            module = file.removeprefix("src/").removesuffix(".rs")
            part = module.removeprefix("tests/").replace("/", "-")
            stem = module.split("/")[-1]
            tests[part] = "{}::{}".format(module.replace("/", "::"), stem)
            files[part] = file
        for part in apart_env:
            if part not in tests:
                fail("apart_env names {}, which is not a file under src/tests/".format(part))
        for part, libtest in tests.items():
            be_test(
                name = "{}-{}".format(name, part),
                args = ["--exact", libtest],
                env = run_env | apart_env.get(part, {}),
                libtest = libtest,
                part_of = ":" + name,
                **_own_sources(test, [files[part]]),
            )
            parts[part] = ":{}-{}".format(name, part)
    together = {}
    if groups:
        grouped = {part: group for group, entry in groups.items() for part in entry["parts"]}
        for part in parts:
            if part not in grouped:
                fail("{} is in no group".format(part))
        for group, entry in groups.items():
            for part in entry["parts"]:
                if part not in parts:
                    fail("group {} names {}, which is not a file under src/tests/".format(group, part))
            # A thorough group is a test of its own, which verify leaves out (THOROUGH) and keeps
            # the accepted snapshots of: those named after its files.
            apart = entry.get("thorough", False)
            be_test(
                name = "{}-{}".format(name, group),
                args = ["--exact", "--test-threads=1"] + [tests[part] for part in entry["parts"]],
                env = run_env | entry["env"],
                part_of = None if apart else ":" + name,
                **(
                    _own_sources(test, [files[part] for part in entry["parts"]])
                    | (
                        {
                            "labels": test["labels"] + [THOROUGH],
                            "snapshots": native.glob(["snapshots/{}*".format(files[part].split("/")[-1].removesuffix(".rs")) for part in entry["parts"]]),
                        }
                        if apart
                        else {}
                    )
                ),
            )
            if not apart:
                together[group] = ":{}-{}".format(name, group)
    skipped = []
    for file in thorough:
        libtest = "tests::{0}::{0}".format(file)
        skipped.extend(["--skip", libtest])
        rust_test_names(name = "{}-{}-names".format(name, file), srcs = ["src/tests/{}.rs".format(file)])
        be_test(
            name = "{}-{}".format(name, file),
            args = ["--exact", libtest],
            env = run_env,
            names = ":{}-{}-names".format(name, file),
            **(test | {"labels": labels + [THOROUGH]}),
        )
    rust_test_names(
        name = name + "-names",
        srcs = native.glob(["src/**/*.rs"], exclude = ["src/bin/**"] + ["src/tests/{}.rs".format(file) for file in thorough]),
    )
    if skipped:
        test.update(args = skipped)
    be_test(name = name, env = run_env, groups = together, names = ":" + name + "-names", parts = parts, **test)

# The names of a Rust test's tests, one a line, from its sources (be-tool-buck's test-names):
# TestRunInfo's `names` (projects/monorepo/buck/dev/test.bzl).
def _rust_test_names_impl(ctx: AnalysisContext) -> list[Provider]:
    out = ctx.actions.declare_output("names.txt")
    ctx.actions.run(cmd_args(ctx.attrs._tools[RunInfo], "test-names", out.as_output(), ctx.attrs.srcs), category = "test_names")
    return [DefaultInfo(default_output = out)]

rust_test_names = rule(
    attrs = {
        "srcs": attrs.list(attrs.source(), default = []),
        "_tools": attrs.default_only(attrs.exec_dep(default = "root//projects/monorepo/crates/be-tool-buck:bin", providers = [RunInfo])),
    },
    impl = _rust_test_names_impl,
)

# A part or group of a test that makes snapshots names only its own files as the sources its
# compare reads: a snapshot a shared file takes may be another part's.
def _own_sources(test, files):
    return test | ({"snapshot_sources": files} if "snapshot_sources" in test else {})

# One of the crate's [[bin]] targets: :bin, or, in a crate with several, the
# binary's own name.
def cargo_binary(bin = None, name = None, extra_deps = [], env = {}, **kwargs):
    crate = _crate()
    binaries = {binary["name"]: binary for binary in crate["binaries"]}
    if bin == None:
        if len(binaries) != 1:
            fail("{} has {} binaries; name the one this is with bin".format(crate["name"], len(binaries)))
        bin = binaries.keys()[0]
    _compatible(crate, kwargs, [plan for plan, entry in crate["platforms"].items() if bin in entry["binaries"]])
    binary = binaries[bin]
    default = "bin" if len(binaries) == 1 else bin
    crate_name = bin.replace("-", "_")
    own = []
    if crate["library"] != None:
        own = [":" + crate["name"]]
    native.rust_binary(
        name = name or default,
        crate = crate_name,
        crate_root = binary["crate_root"],
        deps = _per_platform(crate, lambda entry: entry["binaries"].get(bin, []), own + extra_deps),
        edition = crate["edition"],
        env = _env(crate, crate_name, env),
        mapped_srcs = cargo_manifest_sources(),
        named_deps = _per_platform_named(crate, lambda entry: entry.get("named_deps", {})),
        rustc_flags = _rustc_flags(crate, kwargs),
        srcs = _target_sources(crate, binary["crate_root"]),
        **(kwargs | RUST_LOCAL),
    )

# One of the crate's examples, as a binary, named example-<example>:
# `./scripts/buck run //projects/be3/crates/beui-host-window:example-survey`. It is built the way cargo
# builds it, with the library and the dev-dependencies.
def cargo_example(example, extra_deps = [], env = {}, **kwargs):
    crate = _crate()
    examples = {entry["name"]: entry for entry in crate["examples"]}
    if example not in examples:
        fail("{} has no example {}; run ./scripts/buckify, which regenerates the crate's PACKAGE".format(crate["name"], example))
    _compatible(crate, kwargs, [plan for plan, entry in crate["platforms"].items() if example in entry["examples"]])
    crate_name = example.replace("-", "_")
    own = []
    if crate["library"] != None:
        own = [":" + crate["name"]]
    native.rust_binary(
        name = "example-" + example,
        crate = crate_name,
        crate_root = examples[example]["crate_root"],
        deps = _per_platform(crate, lambda entry: entry["examples"].get(example, {}).get("deps", []), own + extra_deps),
        edition = crate["edition"],
        env = _env(crate, crate_name, env),
        features = _per_platform(crate, lambda entry: entry["examples"].get(example, {}).get("features", [])),
        mapped_srcs = cargo_manifest_sources(),
        rustc_flags = _rustc_flags(crate, kwargs),
        srcs = _target_sources(crate, examples[example]["crate_root"]),
        **(kwargs | RUST_LOCAL),
    )

# A program's entry, the root of one of the crate's [[bin]]s, as a library for one
# plan: a browser runs no binary, but calls what the module exports, which
# beui_host_window::main! makes there (web_program in projects/be3/buck/wasm/defs.bzl). It is
# built as the binary would be, with the crate's library and its dependencies on
# that plan, and compatible with that plan alone.
def cargo_entry_library(name, plan, root = "src/main.rs", extra_deps = [], **kwargs):
    crate = _crate()
    binaries = [binary["name"] for binary in crate["binaries"] if binary["crate_root"] == root]
    if len(binaries) != 1:
        fail("{} has no [[bin]] whose root is {}".format(crate["name"], root))
    _compatible(crate, kwargs, [plan])
    crate_name = binaries[0].replace("-", "_")
    native.rust_library(
        name = name,
        crate = crate_name,
        crate_root = root,
        deps = _per_platform(crate, lambda entry: entry["deps"], [":" + crate["name"]] + extra_deps),
        edition = crate["edition"],
        env = _env(crate, crate_name, {}),
        mapped_srcs = cargo_manifest_sources(),
        named_deps = _per_platform_named(crate, lambda entry: entry.get("named_deps", {})),
        rustc_flags = _rustc_flags(crate, kwargs),
        srcs = _target_sources(crate, root),
        **(kwargs | RUST_LOCAL),
    )

# A crate's every target from its Cargo.toml: the library, if it has one, and
# its tests, unless test = False, every [[bin]] and every example, and
# cargo_package()'s. Most BUCK files are this one line, and a new crate starts
# with it; one that needs arguments for a target calls cargo_package() and then
# the macros above for each target instead.
def cargo_crate(test = True):
    cargo_package()
    crate = _crate()
    if crate["library"] != None:
        cargo_library()
        if test:
            cargo_test()
    for binary in crate["binaries"]:
        cargo_binary(bin = binary["name"])
    for example in crate["examples"]:
        cargo_example(example["name"])

# What the wasm macros in projects/be3/buck/wasm/defs.bzl need from a crate's Cargo.toml:
# the crate and its wasm dependencies, without the dev-dependencies and with,
# and what its targets are compatible with beyond wasm.
def cargo_wasm_facts():
    crate = _crate()
    library = crate["library"]
    return struct(
        name = crate["name"],
        compatible = _planned(crate),
        crate = library["crate"],
        crate_root = library["crate_root"],
        deps = _per_platform(crate, lambda entry: entry["deps"]),
        edition = crate["edition"],
        env = _env(crate, library["crate"], {}),
        features = _per_platform(crate, lambda entry: entry["features"]),
        test_deps = _per_platform(crate, lambda entry: entry["deps"] + entry["test_deps"]),
        test_features = _per_platform(crate, lambda entry: entry["test_features"]),
    )

# The crate a crate's package holds, by its directory's name: NAME of projects/PROJECT/crates/NAME.
def package_crate(package):
    return package.split("/")[-1]

# rustc's sancov pass, which libFuzzer reads coverage and comparisons from, and
# an optimised build that still checks for overflow and debug assertions, as
# cargo-fuzz builds one.
_FUZZ_FLAGS = (
    [
        "-Cpasses=sancov-module",
        "-Cllvm-args=-sanitizer-coverage-level=4",
        "-Cllvm-args=-sanitizer-coverage-inline-8bit-counters",
        "-Cllvm-args=-sanitizer-coverage-pc-table",
        "-Cllvm-args=-sanitizer-coverage-trace-compares",
    ]
    + opt_flags("fuzz")
    + [
        "-Cdebug-assertions=on",
        "-Coverflow-checks=on",
    ]
)

# Every file in a crate's fuzz/ is a coverage-guided fuzz target: a
# #![no_main] crate defining LLVMFuzzerTestOneInput over the crate's library,
# which is built again with extra_features and the coverage instrumentation, and
# linked with libFuzzer (//projects/monorepo/buck/tools:libfuzzer) for its main. fuzz/NAME.rs is
# :fuzz-NAME, which `./scripts/buck run` fuzzes until it is stopped, keeping
# what it finds in target/fuzz/<crate>/NAME (projects/monorepo/crates/be-tool-fuzz); //:fuzz runs
# every one, taking turns. :fuzz-NAME-test runs it briefly from a fixed seed, so a
# target that stops building or running fails verify.
def cargo_fuzz(extra_features = []):
    crate = _crate()
    library = "fuzz-lib"
    compatible = ["prelude//os:linux", "prelude//cpu:x86_64"]
    cargo_library(
        name = library,
        extra_features = extra_features,
        rustc_flags = _FUZZ_FLAGS,
        target_compatible_with = compatible,
        visibility = [],
    )
    for root in native.glob(["fuzz/*.rs"]):
        stem = root.removeprefix("fuzz/").removesuffix(".rs")
        name = "fuzz-" + stem
        native.rust_binary(
            name = name + "-bin",
            crate = stem.replace("-", "_"),
            crate_root = root,
            deps = [":" + library, "root//projects/monorepo/buck/tools:libfuzzer"],
            edition = crate["edition"],
            rustc_flags = _FUZZ_FLAGS + SYMBOL_FLAGS,
            srcs = [root],
            target_compatible_with = compatible,
            **RUST_LOCAL,
        )
        fuzz_target(
            name = name,
            binary = ":{}-bin".format(name),
            id = crate["name"] + "/" + stem,
            target_compatible_with = compatible,
        )
        be_test(
            name = name + "-test",
            args = ["-runs=20000", "-seed=1"],
            harness = ":{}-bin".format(name),
            target_compatible_with = compatible,
        )

# What //projects/monorepo/buck/dev/fuzz.bxl finds every fuzz target by.
FuzzTargetInfo = provider(fields = {"binary": Artifact, "id": str})

# A fuzz target's binary under the id its corpus is kept by, run here by
# projects/monorepo/crates/be-tool-fuzz, which reads them from a list of "id<TAB>binary" lines:
# here the one, and for //:fuzz every one.
def _fuzz_target_impl(ctx: AnalysisContext) -> list[Provider]:
    binary = ctx.attrs.binary[DefaultInfo].default_outputs[0]
    targets = ctx.actions.write("targets", [cmd_args(ctx.attrs.id, binary, delimiter = "\t")])
    return [
        DefaultInfo(default_output = targets, other_outputs = [binary]),
        RunInfo(args = cmd_args(ctx.attrs._runner[RunInfo], "--list", targets, hidden = binary)),
        FuzzTargetInfo(binary = binary, id = ctx.attrs.id),
    ]

fuzz_target = rule(
    attrs = {
        "binary": attrs.dep(providers = [RunInfo]),
        "id": attrs.string(),
        "_runner": attrs.default_only(attrs.dep(default = "root//projects/monorepo/crates/be-tool-fuzz:bin", providers = [RunInfo])),
    },
    impl = _fuzz_target_impl,
)
