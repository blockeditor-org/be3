# The constraints the root PACKAGE's modifiers add to a command's platform
# (`-m release`), each named by what it appends to a configuration's label:
# linux_x86_64_release. Every configuration that has one is named so, whether a
# modifier or a transition made it (with_modifiers).
MODIFIERS = {
    "release": "root//projects/monorepo/buck/constraints:release",
}

# The refs a transition that calls keep_profile or with_modifiers needs.
PROFILE_REFS = MODIFIERS

# `target` with each of `values` (ConstraintValueInfo, in MODIFIERS' order)
# added, and its label named after them.
def with_modifiers(target: PlatformInfo, values: list) -> PlatformInfo:
    if not values:
        return target
    constraints = dict(target.configuration.constraints)
    label = target.label
    for value in values:
        constraints[value.setting.label] = value
        label += "_" + value.label.name
    return PlatformInfo(
        configuration = ConfigurationInfo(constraints = constraints, values = target.configuration.values),
        label = label,
    )

# Which of `values` (ConstraintValueInfo) a configuration has.
def modifiers_of(configuration: ConfigurationInfo, values: list) -> list:
    return [value for value in values if configuration.constraints.get(value.setting.label) == value]

# What every transition in the build does with the platform it replaces: the
# target platform changes, the profile (projects/monorepo/buck/constraints:release) does not, so
# a release build's apps and Android library are release builds too.
def keep_profile(incoming: PlatformInfo, target: PlatformInfo, refs: struct) -> PlatformInfo:
    return with_modifiers(target, modifiers_of(incoming.configuration, [refs.release[ConstraintValueInfo]]))

# Flags for cargo's dev profile alone, which is every build but a release one:
# the [profile.dev.package] overrides in Cargo.toml, which the crates' facts
# carry for each crate they name.
def dev_only(flags):
    if not flags:
        return []
    return select({
        "DEFAULT": flags,
        "root//projects/monorepo/buck/constraints:release": [],
    })

# Every opt level the build sets, by what is compiled: (cargo's dev profile on
# the host, the dev profile on wasm, the release profile, the release profile on
# wasm32-unknown-unknown, which is only the browser's gpu shim), None where the
# kind keeps the toolchain's. The
# toolchain's applies to every crate, third-party ones included; the rest are
# added to a first-party crate's own flags, after the toolchain's, which they
# override.
#
# - toolchain: cargo's dev profile on the host, its app profile on wasm, since
#   an unoptimised module is far slower to compile to machine code and to run,
#   and its release profile.
#   The opt level is also what tells build scripts OPT_LEVEL, so the
#   toolchain's release level is 3 everywhere: libm's build script fails at s.
# - member, every workspace crate: on wasm outside a release build, 1 rather
#   than the app profile's 2. A change under beui recompiles each of them for
#   the apps, and at 2 that took a third of the CPU ./scripts/verify spent on a
#   change to geometry, for modules no slower to test. At 0 they compiled about
#   four times faster, but a host test, which runs them, took a third more CPU
#   (12.5 s to 16.7), which cost as much as it saved (December 2026). In a
#   release build on wasm32-unknown-unknown, which is only the browser's gpu
#   shim (whose heavy part is third-party), `s`. Every guest, the type modules,
#   games and input remaps too, is built for wasm32-wasip1 in one plan
#   (projects/be3/guides/app_libraries.md, Pure guests), where a crate a pure guest shares
#   with the apps compiles once, at the apps' release 3: the release checklist
#   module grew from 1,895,013 bytes at `s` to 2,497,166, and text's from
#   1,957,971 to 2,566,523, a third (November 2026).
# - pure_guest, a pure guest's own top crate (pure_guest_crate's :wasm in
#   projects/be3/buck/wasm/defs.bzl, and a type module's :wasm and :release-library): `s`
#   in a release build, while the crates it shares with the apps stay at 3
#   (projects/be3/decisions/shipped_bundle_size_settings.md). It took the release checklist
#   module from 2,489,484 bytes to 2,351,015 and text's from 2,558,927 to
#   2,415,342, about a twentieth (November 2026); most of a type module is
#   the block stack it shares. When the type modules were wholly at `s`, the
#   checklist's module went from 2.29 MB to 1.67 MB
#   (1.64 MB at z), every type module a quarter to a third smaller, and
#   compiling them took about half the CPU it did at 3. Saving a 50 MB paste
#   in be-host-bench, which is the text type module's seal and its publish to a
#   server 30 ms away, took a third longer by wall time (3.5 s to 4.6 s, the
#   medians of three runs each), and half again at z. The type module's own CPU
#   in a perf profile of the whole bench was a twentieth to a fifth more (two
#   runs each, which disagreed), so the wall time is partly noise. Outside a
#   release build it is 0 on wasm: be-type-logic-grid's :wasm took 38.6 CPU s to
#   compile at 1 and 7.3 at 0, and a host test cost the same with every type
#   module at 0 (December 2026). Apps and their libraries (WASI)
#   keep 3: at s their frames were a fifth to a third slower, and at z the
#   canvas's slowest frame took four times as long, for apps two fifths smaller.
# - type, a type crate's library (type_module in projects/be3/buck/wasm/defs.bzl), which
#   outside a release build is its type module's own code too: 0 on wasm, as
#   pure_guest is, so the module links the library the apps compile rather than
#   compiling the crate again. be-type-logic-grid's library took 52 CPU s to
#   compile for wasm at member's 1 and 10 at 0, and its module's second compile
#   of the crate 10.5 (December 2026). The apps' tests that run much of their
#   type crate cost a little more: database's 12.6 CPU s to 15.0, text's 8.8 to
#   10.1, infinite-canvas's about 59 to 64. A release build keeps the
#   toolchain's 3 for the apps and links the module against a copy at
#   pure_guest's `s`.
# - app, an app's own crate (app_module in projects/be3/buck/wasm/defs.bzl): 0 outside a
#   release build. Most of an app's code is beui's generics instantiated anew,
#   so a change under beui recompiles every app, and at 2 LLVM made that the
#   longest part of ./scripts/verify: thirty apps took 1,130 seconds of
#   compiling at 2 and 270 at 0. The modules are about two and a half times the
#   size, and the app tests ran no slower.
# - app_test, a crate's tests compiled to wasm (app_tests): 0. A change to
#   beui recompiles about thirty test crates at once, and since the modules
#   are linked against the app libraries, a module is only its crate and its
#   tests, mostly beui's generics instantiated anew: at 1, be-app-database's
#   took 149 CPU s to compile and at 0 29, and the tests of database,
#   infinite-canvas, desktop and beui-demo took the same CPU at either level
#   (December 2026).
# - fuzz, a fuzz target and the library under it (cargo_fuzz): optimised, as
#   cargo-fuzz builds one.
OPT_LEVELS = {
    "app": (None, 0, None, None),
    "app_test": (None, 0, 0, 0),
    "fuzz": (3, 3, 3, 3),
    "member": (None, 1, None, "s"),
    "pure_guest": (None, 0, "s", None),
    "toolchain": (0, 2, 3, 3),
    "type": (None, 0, None, None),
}

def _opt_flag(level):
    return [] if level == None else ["-Copt-level={}".format(level)]

# A kind's opt level other than the toolchain's, as flags.
def opt_flags(kind):
    host, wasm, release, release_bindgen = OPT_LEVELS[kind]
    if host == wasm and wasm == release and release == release_bindgen:
        return _opt_flag(host)
    return select({
        "DEFAULT": select({
            "DEFAULT": _opt_flag(host),
            "prelude//cpu:wasm32": _opt_flag(wasm),
        }),
        "root//projects/monorepo/buck/constraints:release": select({
            "DEFAULT": _opt_flag(release),
            # wasm32-unknown-unknown: only the gpu shim (wasm32_bindgen).
            "prelude//os:none": _opt_flag(release_bindgen),
        }),
    })

# A target in cargo's release profile whatever the command asked for, for what
# a command downloads: projects/monorepo/crates/be-tool-verify, which it runs here, and the paint review
# page, a quarter the size of its dev build.
def _release_impl(platform: PlatformInfo, refs: struct) -> PlatformInfo:
    release = refs.release[ConstraintValueInfo]
    return with_modifiers(platform, [] if modifiers_of(platform.configuration, [release]) else [release])

_release = transition(impl = _release_impl, refs = PROFILE_REFS)

def _released_impl(ctx: AnalysisContext) -> list[Provider]:
    actual = ctx.attrs.actual
    return [actual[DefaultInfo]] + ([actual[RunInfo]] if RunInfo in actual else [])

released = rule(
    attrs = {"actual": attrs.transition_dep(cfg = _release)},
    impl = _released_impl,
)

# Every crate's own flags in every build, given by every rule that runs rustc:
# first-party crates, their tests, fuzz targets and apps' modules, third-party
# crates and their build scripts (they cannot be the toolchain's, whose
# rustc_cfg runs rustc without nightly options). Legacy mangling names a generic
# instance by its path and a hash rather than by every type argument, so a
# symbol is a third the length. In a release build that is 16 MB less in
# be-host, whose backtraces still name each function, and a seventh off the
# apps, whose name sections and exports are made of these symbols. In a dev
# build the symbol names were the largest part of a native test binary, ahead of
# its code: legacy takes be-host's from 454 MB to 370 MB (its names from 169 MB
# to 86 MB) and be-host-stack's from 260 MB to 209 MB (96 MB to 46 MB), and the
# build server stores every test binary a change relinks.
SYMBOL_FLAGS = ["-Zunstable-options", "-Csymbol-mangling-version=legacy"]

# Whether every action runs on this machine: a local build names
# :execution_platforms_local when no build server is reachable
# (projects/monorepo/guides/running/local_buck2.md). A rule cannot ask whether its execution
# platform runs remotely (ExecutionPlatformInfo is not handed to analysis), and
# nothing else tells a local build apart, so this reads build.execution_platforms
# in any spelling of either list and fails on anything else, rather than
# taking a misspelling of the local list for the build server.
def _local_build() -> bool:
    value = read_root_config("build", "execution_platforms", "").strip().removeprefix("@").removeprefix("root")
    lists = {
        "//projects/monorepo/buck/platforms:execution_platforms": False,
        "//projects/monorepo/buck/platforms:execution_platforms_local": True,
    }
    if value not in lists:
        fail(
            "build.execution_platforms is '{}', which is neither root//projects/monorepo/buck/platforms:execution_platforms (a build server) nor root//projects/monorepo/buck/platforms:execution_platforms_local (this machine): projects/monorepo/guides/running/local_buck2.md".format(
                read_root_config("build", "execution_platforms", "")
            )
        )
    return lists[value]

LOCAL_BUILD = _local_build()

# The priority of every action this build sends the build server, lower first. Buildbarn's scheduler shares free
# slots between the buck2 commands with actions queued, each command's share weighed by 2^-0.01 for each step of its
# priority: CI's builds send 1000 (projects/monorepo/crates/be-tool-bootstrap's server.rs writes monorepo.remote_priority into the generated
# config), about a thousandth of an agent's or a person's share, so they are not stuck behind a merge queue's, and
# ./scripts/verify sends -300 (its verify.rs), eight times it, since a landing waits on it. buck2
# puts it in the Execute request rather than the action, so it changes no cache key.
REMOTE_PRIORITY = int(read_root_config("monorepo", "remote_priority", "0"))

# The threads rustc's frontend runs on. The flag is on every first-party rustc
# command line, so it is part of every cache key: on a build server it is eight
# whoever asks, and monorepo.rustc_threads is read only when the build is local, where
# nothing is shared.
RUSTC_THREADS = "-Zthreads=" + (read_root_config("monorepo", "rustc_threads", "8") if LOCAL_BUILD else "8")

# What a rust target takes on a local build. The prelude's rust rules name their
# outputs by content, which lets a build server share them, and buck2 then writes
# each output where the action ran and copies it to the path named for its hash,
# leaving two copies that are a third of buck-out. Spread into every rust target;
# empty on a build server, so nothing there changes.
RUST_LOCAL = {"use_content_based_paths": False} if LOCAL_BUILD else {}
