load("@root//projects/be3/buck/program:defs.bzl", "app_data", "app_part", "program")
load("@root//projects/be3/buck/wasm:libraries.bzl", "AppWorkersInfo", "WasmLibrariesInfo")
load("@root//projects/monorepo/buck/dev:test.bzl", "be_test", "snapshot_attrs")
load("@root//projects/monorepo/buck/platforms:profile.bzl", "PROFILE_REFS", "RUST_LOCAL", "SYMBOL_FLAGS", "keep_profile", "opt_flags")
load(
    "@root//projects/monorepo/buck/rust:defs.bzl",
    "cargo_entry_library",
    "cargo_example",
    "cargo_library",
    "cargo_library_sources",
    "cargo_manifest_sources",
    "cargo_test",
    "cargo_test_sources",
    "cargo_wasm_facts",
    "rust_test_names",
)

# rustc links a cdylib with --no-entry, which strips the symbols a host needs to
# lay out the memory and leaves nothing to run libc's constructors; the host does
# both itself, so a guest exports them. A guest is single-threaded wasm32-wasip1
# (projects/be3/decisions/guests_are_single_threaded.md), which rustc links with a memory of
# its own, so it asks for one the host makes: the loader places every library
# of an app's closure in it (projects/be3/guides/app_libraries.md).
_guest_exports = [
    "-Clink-arg=--import-memory",
    "-Clink-arg=--export=__heap_base",
    "-Clink-arg=--export=__wasm_call_ctors",
]

# A program in the browser: wasm32-wasip1-threads, which wasm-bindgen prepares
# for threads with the thread-local exports, and wasi-libc's setjmp and
# no-exceptions libc++ for the C and C++ it links. wasm-bindgen itself binds
# nothing on a WASI target since 0.2.123; third-party/rust/fixups.bzl's
# overlays (js-sys) make it bind them as it did before.
_program_flags = [
    "-Clink-arg=--export=__heap_base",
    "-Clink-arg=--export=__tls_base",
    "-Clink-arg=--export=__tls_size",
    "-Clink-arg=--export=__tls_align",
    "-Clink-arg=--export=__wasm_init_tls",
    "-Clink-arg=--export=__wasm_call_ctors",
    "-Clink-arg=-L$(location root//third-party/wasi:sysroot)/lib/wasm32-wasip1-threads/noeh",
    "-Clink-arg=$(location root//third-party/wasi:sysroot)/lib/wasm32-wasip1-threads/libsetjmp.a",
]

# A pure guest's constructors, which its host runs once, before any other
# export. If one that has some did not export them, wasm-ld would run them again
# in every call of an export.
_pure_guest_exports = ["-Clink-arg=--export=__wasm_call_ctors"]

# Where wasi-libc and libc++ for a guest are in the WASI sysroot.
GUEST_SYSROOT = "$(location root//third-party/wasi:sysroot)/lib/wasm32-wasip1"

# Every role a WebAssembly module has in the build, which is the platform it is
# built for (projects/monorepo/buck/platforms/BUCK) and how it is linked. Each has a transition
# and a module rule below, made from its entry, and nothing else names these
# platforms: wasm32_bindgen_module, wasi_module (guest), wasi_program_module and
# wasi_html_module. `link_flags` are what every module of the role is linked with,
# which a crate's library takes as rustc flags in that configuration; a guest's
# also depend on its libraries (app_module).
#
# - bindgen, wasm32-unknown-unknown with the `bindgen` constraint: the
#   browser's gpu shim, which wasm-bindgen binds to the page.
# - guest, wasm32-wasip1 with the `guest` constraint: every guest, single-threaded
#   (projects/be3/decisions/guests_are_single_threaded.md). An app, its libraries
#   (projects/be3/guides/app_libraries.md) and its workers, and a root that links beui
#   (projects/be3/decisions/a_root_links_beui_as_an_app_does.md), linked by
#   projects/be3/crates/be-wasm-link; and the pure guests (pure_guest_crate below: block
#   types, games, the input remaps and the testing root), run in wasmi or V8 and
#   answered only a few WASI calls (projects/be3/crates/be-wasm-pure-wasi).
# - program, wasm32-wasip1-threads: a program in the browser on beui's native
#   core, run through wasm-bindgen, such as be-host's web bundle.
# - html, the same with the `html` constraint: a program on beui's HTML core.
WASM_ROLES = {
    "bindgen": struct(
        link_flags = [], platform = "root//projects/be3/buck/platforms:wasm32_bindgen", setting = "root//projects/be3/buck/platforms:wasm32_bindgen_setting"
    ),
    "guest": struct(
        link_flags = _guest_exports,
        platform = "root//projects/be3/buck/platforms:wasi_guest",
        setting = "root//projects/be3/buck/platforms:wasi_guest_setting",
    ),
    "html": struct(
        link_flags = _program_flags,
        platform = "root//projects/be3/buck/platforms:wasi_html",
        setting = "root//projects/be3/buck/platforms:wasi_html_setting",
    ),
    "program": struct(
        link_flags = _program_flags, platform = "root//projects/monorepo/buck/platforms:wasi", setting = "root//projects/monorepo/buck/platforms:wasi_setting"
    ),
}

# WebAssembly modules, depended on from targets that are not WebAssembly: the
# app and the native tests only load a game or an app as a module, so the
# module is a dependency in another configuration, which a role's transition
# gives it. A game's test says `env = {"GAME_WASM": "$(location :module)"}`.
def _role_transition_impl(platform: PlatformInfo, refs: struct) -> PlatformInfo:
    return keep_profile(platform, refs.role[PlatformInfo], refs)

def _role_transition(role):
    return transition(impl = _role_transition_impl, refs = {"role": WASM_ROLES[role].platform} | PROFILE_REFS)

wasm32_bindgen_transition = _role_transition("bindgen")

wasi_transition = _role_transition("guest")

wasi_program_transition = _role_transition("program")

wasi_html_transition = _role_transition("html")

# A library's flags for the role it is linked as, in that role's configuration
# alone: the library of a program in the browser is also built for the host,
# such as be-host's.
def role_link_flags(role):
    return select({
        "DEFAULT": [],
        WASM_ROLES[role].setting: WASM_ROLES[role].link_flags,
    })

# A cdylib's "shared" output is the .wasm; this names it as the module it is,
# which for an app is the entry point its manifest names. A release build runs
# wasm-opt over it: after rustc, -O2 takes a further tenth off an app's code
# and a third off a game, where -Oz takes a little more at twice the time. -g
# keeps the name section, which is what a guest's backtrace is read with, and the
# hosts would hold in memory whole: it is then compressed into a section of its own
# (be-wasm-dylink's names), but for a module wasm-bindgen binds, which numbers its
# functions anew.
# A module wasm-bindgen binds after it (every role but a guest's) hands JavaScript
# its closures' functions, which nothing in it calls and only wasm-bindgen exports:
# wasm-opt would empty them, so it skips the pass that does, and wasm-bindgen drops
# what is unused. be-wasm-release-testing's page starts such a module in every
# build, since only a release build has the rest.
# One linked against libraries ends as that module with the plan of its link, which the
# hosts carry out (projects/be3/guides/app_libraries.md, "Loading"); a library has none of its own.
def _wasm_module_impl(ctx: AnalysisContext) -> list[Provider]:
    shared = ctx.attrs.library[DefaultInfo].sub_targets["shared"][DefaultInfo].default_outputs[0]
    name = (ctx.attrs.module or ctx.attrs.name) + ".wasm"
    closure = []
    for library in ctx.attrs.libraries:
        for module in library[WasmLibrariesInfo].closure + [library[DefaultInfo].default_outputs[0]]:
            if module not in closure:
                closure.append(module)
    linked = list(closure)
    workers = []
    for worker in ctx.attrs.workers:
        for module in worker[WasmLibrariesInfo].closure:
            if module not in closure:
                closure.append(module)
        workers.append(worker[DefaultInfo].default_outputs[0])
    libraries = WasmLibrariesInfo(closure = closure)
    staged = AppWorkersInfo(modules = workers)
    planned = linked and not ctx.attrs.is_library
    if not ctx.attrs.optimize:
        module = _planned(ctx, name, shared, linked) if planned else ctx.actions.copy_file(name, shared)
        return [DefaultInfo(default_output = module), libraries, staged]
    packed = not ctx.attrs.bound
    module = ctx.actions.declare_output("optimized.wasm" if planned or packed else name)
    ctx.actions.run(
        cmd_args(
            ctx.attrs._wasm_opt[RunInfo],
            "-O2",
            "-g",
            "--detect-features",
            ["--skip-pass=remove-unused-module-elements"] if ctx.attrs.bound else [],
            shared,
            "-o",
            module.as_output(),
        ),
        category = "wasm_opt",
    )
    if packed:
        optimized = module
        module = ctx.actions.declare_output("packed.wasm" if planned else name)
        ctx.actions.run(
            cmd_args(ctx.attrs._package_tools[RunInfo], "names", module.as_output(), optimized),
            category = "wasm_names",
        )
    if planned:
        module = _planned(ctx, name, module, linked)
    return [DefaultInfo(default_output = module), libraries, staged]

# The module with the plan of its link against `libraries`, its closure.
def _planned(ctx: AnalysisContext, name: str, module: Artifact, libraries: list) -> Artifact:
    planned = ctx.actions.declare_output(name)
    ctx.actions.run(
        cmd_args(ctx.attrs._package_tools[RunInfo], "plan", planned.as_output(), module, libraries),
        category = "wasm_plan",
    )
    return planned

_PACKAGE_TOOLS = attrs.exec_dep(default = "root//projects/be3/crates/be-tool-package:bin")

def _module_rule(cfg, bound = True):
    return rule(
        attrs = {
            # Whether wasm-bindgen binds it.
            "bound": attrs.default_only(attrs.bool(default = bound)),
            "is_library": attrs.bool(default = False),
            # The libraries it is linked against (wasm_library), whose
            # closure it gives as WasmLibrariesInfo.
            "libraries": attrs.list(attrs.dep(providers = [WasmLibrariesInfo]), default = []),
            "library": attrs.transition_dep(cfg = cfg),
            "module": attrs.option(attrs.string(), default = None),
            "optimize": attrs.default_only(
                attrs.bool(
                    default = select({
                        "DEFAULT": False,
                        "root//projects/monorepo/buck/constraints:release": True,
                    })
                )
            ),
            # An app's worker modules (worker), which the program stages
            # under workers/<app id>/ beside it (AppWorkersInfo), with every
            # library they need in its closure.
            "workers": attrs.list(attrs.dep(providers = [WasmLibrariesInfo]), default = []),
            "_package_tools": _PACKAGE_TOOLS,
            "_wasm_opt": attrs.exec_dep(default = "root//projects/monorepo/buck/tools:wasm-opt"),
        },
        impl = _wasm_module_impl,
    )

wasm32_bindgen_module = _module_rule(wasm32_bindgen_transition)

wasi_module = _module_rule(wasi_transition, bound = False)

wasi_program_module = _module_rule(wasi_program_transition)

wasi_html_module = _module_rule(wasi_html_transition)

# A crate that is a pure guest's module too (projects/be3/guides/app_libraries.md, Pure
# guests): the package's library, for the host, and the same crate with
# extra_features as :wasm, built only for wasm32, so asking for it on the host
# is a configuration error rather than a link failure, and linked as :module, a
# plain wasm32-wasip1 cdylib, whatever the thing asking for it is built for.
# module names the .wasm, which is the crate's own name without it.
def pure_guest_crate(module = None, extra_features = []):
    cargo_library()
    pure_guest_module("module", "wasm", module, extra_features)

# The package's crate as the pure guest :name, linked from :library, the crate with
# extra_features.
def pure_guest_module(name, library, module = None, extra_features = []):
    cargo_library(
        name = library,
        extra_features = extra_features,
        preferred_linkage = "shared",
        rustc_flags = _pure_guest_exports + opt_flags("pure_guest"),
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"],
    )
    wasi_module(
        name = name,
        library = ":" + library,
        module = module,
    )

# An app's block types (projects/be3/guides/type_modules.md): the content as a plain
# library, which the editor and its tests depend on, its tests unless test =
# False, and :module, the type module the app runs it in. :module is :wasm, a
# crate of one line (type_module.rs) that exports the entry points over the
# library, so nothing that links the library exports them. Outside a release
# build that is the library the apps compile for wasm32-wasip1 already, at the
# opt level the module wants (OPT_LEVELS' type in projects/monorepo/buck/platforms/profile.bzl),
# so the crate compiles once for wasm; a release build links :release-library,
# the crate again at `s`, while the apps' copy stays at 3
# (projects/be3/decisions/type_modules_link_their_library.md).
def type_module(module, test = True):
    facts = cargo_wasm_facts()
    cargo_library(rustc_flags = opt_flags("type"))
    cargo_library(
        name = "release-library",
        rustc_flags = opt_flags("pure_guest"),
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"],
    )
    native.rust_library(
        name = "wasm",
        crate = module,
        crate_root = "type_module.rs",
        deps = ["root//projects/be3/crates/be-sdk-type-guest:be-sdk-type-guest"],
        edition = facts.edition,
        mapped_srcs = {"root//projects/be3/buck/wasm:type_module.rs": "type_module.rs"},
        named_deps = {
            "types": select({
                "DEFAULT": ":" + facts.name,
                "root//projects/monorepo/buck/constraints:release": ":release-library",
            })
        },
        preferred_linkage = "shared",
        rustc_flags = SYMBOL_FLAGS + _pure_guest_exports + opt_flags("pure_guest"),
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"] + facts.compatible,
        **RUST_LOCAL,
    )
    wasi_module(
        name = "module",
        library = ":wasm",
        module = module,
    )
    if test:
        cargo_test()

# An app's commands (projects/be3/guides/adding_an_app.md, Commands): the package's crate as a plain
# library, which other apps' commands may use, its tests, and :module, the program `be` runs,
# linked against the base library alone. :module is :wasm, a crate of one line (commands.rs) that
# exports the entry points and runs the library's `run`, as type_module's is.
def commands_module(module):
    facts = cargo_wasm_facts()
    cargo_library()
    native.rust_library(
        name = "wasm",
        crate = module,
        crate_root = "commands.rs",
        deps = ["root//projects/be3/crates/be-sdk:be-sdk"],
        edition = facts.edition,
        linker_flags = _needs([BASE_LIBRARY]),
        mapped_srcs = {"root//projects/be3/buck/wasm:commands.rs": "commands.rs"},
        named_deps = {"commands": ":" + facts.name},
        preferred_linkage = "shared",
        rustc_flags = _guest_exports + opt_flags("app") + SYMBOL_FLAGS,
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"] + facts.compatible,
        **RUST_LOCAL,
    )
    wasi_module(
        name = "module",
        libraries = [BASE_LIBRARY],
        library = ":wasm",
        module = module,
    )
    app_tests(libraries = [BASE_LIBRARY])

# The rules of one game (projects/be3/guides/adding_a_game.md), twice: as :module, the only
# form the app ever loads, and natively, so that the tests drive :module,
# GAME_WASM, through the host.
def game_module():
    pure_guest_crate()
    cargo_test(env = {"GAME_WASM": "$(location :module)"})

# The library of a program in the browser, linked as role ("program" or
# "html") in that role's configuration (role_link_flags), and built as it is
# everywhere else.
def web_library(role, rustc_flags = [], **kwargs):
    if role not in ["program", "html"]:
        fail("a web library is a program or html, not " + role)
    cargo_library(rustc_flags = role_link_flags(role) + rustc_flags, **kwargs)

# What every program in the browser serves beside its module: be-host's shims
# for WASI and threads, which the module's JavaScript imports.
WEB_SHIMS = [
    "//projects/be3/crates/be-host:wasi.js",
    "//projects/be3/crates/be-host:threads.js",
    "//projects/be3/crates/be-host:thread.js",
    "//projects/be3/crates/be-host:dylink.js",
    "//projects/be3/crates/be-host:env.js",
    "//projects/be3/crates/be-wasm-guest-host:fetch_module.js",
]

# The fonts beui's HTML core loads from beside the page.
_HTML_FONTS = [
    "//projects/be3/crates/beui-fonts:Inter-Variable.ttf",
    "//projects/be3/crates/beui-fonts:Hack-Regular.ttf",
    "//projects/be3/crates/beui-fonts:NotoEmoji-Regular.ttf",
    "//projects/be3/crates/beui-fonts:lucide.ttf",
]

# Which plan builds each role's library (PLANS in projects/be3/buck/platforms/plans.bzl).
_WEB_PLANS = {"html": "wasi-html", "program": "wasi"}

# A program in the browser (projects/be3/buck/program/defs.bzl), linked as role into
# :NAME-module, named module.wasm, through wasm-bindgen, with files, the shims
# and, for the HTML core, beui's fonts. serve is the address `./scripts/buck run`
# serves it on with Caddy, which run_with replaces for a program that serves
# itself another way, and either can be left out for one nothing runs.
#
# Its library is the package's web_library, or with entry, one of the crate's
# [[bin]] roots built as a library for the role's plan (cargo_entry_library):
# a program whose main is beui_host_window::main!, which runs natively from the
# same file. Such a program gets a page of its own, which binds the module and
# calls its beui_start("app"); globalThis.beuiStarted resolves to the module once
# it runs, as drive's browser tests wait for.
def web_program(name, role, module, files = [], serve = None, entry = None, **kwargs):
    module_rule = {"html": wasi_html_module, "program": wasi_program_module}[role]
    library = ":" + cargo_wasm_facts().name
    if entry != None:
        library = ":{}-entry".format(name)
        cargo_entry_library(
            name = library.removeprefix(":"),
            extra_deps = ["root//projects/be3/crates/beui-host-window:beui-host-window"],
            plan = _WEB_PLANS[role],
            root = entry,
            rustc_flags = role_link_flags(role),
            target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"],
        )
        native.genrule(
            name = name + "-index",
            cmd = "$(exe //projects/be3/crates/be-tool-local:bin) web-page program {} $OUT".format(module),
            out = "index.html",
        )
        files = files + [":{}-index".format(name)]
    if role == "html":
        files = files + _HTML_FONTS
    module_rule(
        name = name + "-module",
        library = library,
        module = module,
    )
    if serve != None:
        kwargs["run_with"] = [
            "sh",
            "$(location //projects/be3/buck/program:serve-bundle.sh)",
            "$(location //projects/monorepo/buck/tools:caddy)",
            "$(location //projects/be3/buck/program:bundle.Caddyfile)",
            serve,
        ]
    program(
        name = name,
        bindgen = [":{}-module".format(name)],
        files = files + WEB_SHIMS,
        manifests = [],
        modules = [],
        wasm_bindgen = "//projects/monorepo/buck/rust:wasm-bindgen",
        **kwargs,
    )

# The libraries every editor is linked against unless it names its own
# (projects/be3/guides/app_libraries.md): base, the root that holds std, wasi-libc, wgpu and
# be-sdk, and beui above it.
BASE_LIBRARY = "root//projects/be3/crates/be-sdk-library-base:module"

DEFAULT_LIBRARIES = [BASE_LIBRARY, "root//projects/be3/crates/be-sdk-library-beui:module"]

# What an app's tests link that the app does not: be-sdk-test and what only
# it uses, and libtest, above DEFAULT_LIBRARIES (app_tests).
TEST_LIBRARY = "root//projects/be3/crates/be-sdk-library-test:module"

# What a test that runs guests on V8 gives it (BE3_V8_FLAGS, projects/be3/crates/be-wasm-host/src/engine.rs):
# Liftoff alone. A test's process lives a few seconds, in which TurboFan optimising hot code in
# the background was about a fifth of a host test's CPU and paid for nothing (December 2026:
# 12.5 CPU s to 9.8).
TEST_V8_FLAGS = "--liftoff-only"

# The test harness every app test is compiled against in place of the
# toolchain's, which is not position-independent (third-party/libtest).
_LIBTEST = "root//third-party/libtest:test"

# What makes a module the root of every closure: wasi-libc's crt1-reactor.o,
# whose _initialize sets up libc's main thread and runs the constructors. The
# root and a standalone app are each a WASI reactor linked at fixed
# addresses, which the host instantiates as it is.
_reactor = [
    "-Clink-arg={}/crt1-reactor.o".format(GUEST_SYSROOT),
    "-Clink-arg=--export=_initialize",
]

def _needs(libraries):
    return ["--be3-needs=$(location {})".format(library) for library in libraries]

# A library apps are linked against (projects/be3/guides/app_libraries.md): the package's
# crate linked whole into a module of its own that exports everything, which
# the host links each app that names it to when it loads. libraries names
# every library under it, the whole closure; with none it is the root, linked
# at fixed addresses with std and wasi-libc, and with some it is
# position-independent and leaves out everything they link.
def wasm_library(module, libraries = [], rustc_flags = []):
    facts = cargo_wasm_facts()
    native.rust_library(
        name = "wasm",
        crate = facts.crate,
        crate_root = facts.crate_root,
        deps = facts.deps,
        edition = facts.edition,
        env = facts.env,
        features = facts.features,
        linker_flags = _needs(libraries) + ["--be3-library=" + module],
        mapped_srcs = cargo_manifest_sources(),
        preferred_linkage = "shared",
        rustc_flags = _guest_exports + rustc_flags + ([] if libraries else _reactor) + SYMBOL_FLAGS,
        srcs = cargo_library_sources(),
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"] + facts.compatible,
        **RUST_LOCAL,
    )
    wasi_module(
        name = "module",
        is_library = True,
        libraries = libraries,
        library = ":wasm",
        module = module,
    )

# The package's app linked as :<name>, its module named module.wasm: what
# app() makes :module with, and a second build of the same app linked
# another way, such as triangle's :standalone. libraries = None links it
# against DEFAULT_LIBRARIES; a list names every library in its closure; [] links
# every crate it uses into it, a standalone app (projects/be3/guides/app_libraries.md, "The
# raw app interface"), a WASI reactor the host instantiates as it is.
# extra_features are features only the module builds with, such as one that
# exports its entry points while its plain library only gives constants.
def app_module(name, module, libraries = None, extra_deps = [], extra_features = [], visibility = None, workers = []):
    kwargs = {"visibility": visibility} if visibility != None else {}
    facts = cargo_wasm_facts()
    if libraries == None:
        libraries = DEFAULT_LIBRARIES
    linker_flags = _needs(libraries)
    rustc_flags = [] if libraries else _reactor
    library = "wasm" if name == "module" else name + "-wasm"
    native.rust_library(
        name = library,
        crate = facts.crate,
        crate_root = facts.crate_root,
        deps = facts.deps + extra_deps,
        edition = facts.edition,
        env = facts.env,
        features = facts.features + extra_features,
        linker_flags = linker_flags,
        mapped_srcs = cargo_manifest_sources(),
        preferred_linkage = "shared",
        rustc_flags = _guest_exports + rustc_flags + opt_flags("app") + SYMBOL_FLAGS,
        srcs = cargo_library_sources() + native.glob(["manifest.json"]),
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"] + facts.compatible,
        **(kwargs | RUST_LOCAL),
    )
    wasi_module(name = name, libraries = libraries, library = ":" + library, module = module, workers = workers, **kwargs)

# A worker module (be_sdk_worker::worker!; projects/be3/guides/adding_an_app.md, Workers),
# named module.wasm: worker.rs beside the package's Cargo.toml, which only calls
# worker! on the crate's Work, linked as :module as app_module links an app.
# The crate itself exports nothing, so the app that spawns the worker and its
# tests (which serve it in their own instance) depend on it without linking a
# second entry point. extra_deps are what cargo cannot name, such as a C
# library the worker links. An app stages it by naming it in app()'s workers
# and its manifest's "workers".
def worker(module, libraries = None, extra_deps = [], visibility = None):
    kwargs = {"visibility": visibility} if visibility != None else {}
    facts = cargo_wasm_facts()
    if libraries == None:
        libraries = DEFAULT_LIBRARIES
    native.rust_library(
        name = "wasm",
        crate = facts.crate + "_worker",
        crate_root = "worker.rs",
        deps = [":" + facts.name, "root//projects/be3/crates/be-sdk-worker:be-sdk-worker"] + extra_deps,
        edition = facts.edition,
        linker_flags = _needs(libraries),
        preferred_linkage = "shared",
        rustc_flags = _guest_exports + ([] if libraries else _reactor) + opt_flags("app") + SYMBOL_FLAGS,
        srcs = ["worker.rs"],
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"] + facts.compatible,
        **(kwargs | RUST_LOCAL),
    )
    wasi_module(name = "module", libraries = libraries, library = ":wasm", module = module, **kwargs)

# An app: the guest cdylib, :wasm (wasm32 only; an app is all behind
# cfg(target_arch = "wasm32")), :module named after its manifest's entry point,
# :manifest (manifest.json, or what is generated of it), and its wasm :test. test_env is extra environment for compiling the
# tests, which is how a test names a module it loads with include_bytes!.
# extra_deps are what cargo cannot name, such as a C library the app links.
# An app is linked against DEFAULT_LIBRARIES, or as libraries says
# (app_module above). types is the app's type module
# (a pure guest's module, such as checklist's //projects/be3/crates/be-type-checklist:module),
# which :types names for the app to stage beside :module, and commands its commands
# (commands_module, such as //projects/be3/crates/be-command-text:module), which :commands
# names as well. workers are its
# worker modules (worker), which :module carries for the program to stage.
#
# The app crate itself, its tests, its workspace dependencies and its
# third-party ones are each compiled at their own opt level (OPT_LEVELS in
# projects/monorepo/buck/platforms/profile.bzl).
#
# An app with examples/ is built for the host too (PLANS in
# projects/be3/buck/platforms/plans.bzl plans it there), as the library named after its package, and each
# examples/NAME.rs is :example-NAME on the host, such as a benchmark that
# drives the editor through be-sdk-test.
def app(module, visibility = None, test_env = {}, data = {}, extra_deps = [], types = None, commands = None, libraries = None, workers = [], manifest = "manifest.json"):
    kwargs = {"visibility": visibility} if visibility != None else {}
    app_module(
        name = "module",
        extra_deps = extra_deps,
        libraries = libraries,
        module = module,
        workers = workers,
        visibility = visibility,
    )
    native.export_file(name = "manifest", src = manifest, **kwargs)
    app_data(name = "data", files = data, **kwargs)
    app_part(name = "types", module = types, **kwargs)
    app_part(name = "commands", module = commands, **kwargs)
    app_tests(
        env = test_env,
        exports = _guest_exports,
        extra_deps = extra_deps,
        libraries = libraries,
    )
    examples = native.glob(["examples/*.rs"])
    if examples:
        cargo_library(extra_srcs = ["manifest.json"])
        for root in examples:
            cargo_example(root.removeprefix("examples/").removesuffix(".rs"))

# A crate's tests compiled to wasm and run by app-test-runner, which gives
# the module an app's imports; an editor's, be-sdk's and be-sdk-beui's. The
# module is linked against libraries as the app is (DEFAULT_LIBRARIES unless
# given), and against TEST_LIBRARY too where those hold both of
# DEFAULT_LIBRARIES, so it holds
# only the crate, its tests and the generics they instantiate, and runs
# against the libraries apps ship with (projects/be3/guides/app_libraries.md, Tests).
# libraries = [] links a standalone test module. Every test module names
# third-party/libtest as its `test` crate, which rustc --test then links in
# place of the toolchain's.
# The test crate itself is compiled at app_test's opt level, and its
# dependencies as the app's are.
def app_tests(exports = [], env = {}, extra_deps = [], libraries = None):
    facts = cargo_wasm_facts()
    if libraries == None:
        libraries = DEFAULT_LIBRARIES
    if all([library in libraries for library in DEFAULT_LIBRARIES]):
        libraries = libraries + [TEST_LIBRARY]
    native.rust_binary(
        name = "test-module",
        crate = facts.crate,
        crate_root = facts.crate_root,
        deps = facts.test_deps + extra_deps + [_LIBTEST],
        edition = facts.edition,
        env = facts.env | env,
        features = facts.test_features,
        linker_flags = _needs(libraries),
        mapped_srcs = cargo_manifest_sources(),
        rustc_flags = exports + ["--test"] + opt_flags("app_test") + SYMBOL_FLAGS,
        srcs = cargo_test_sources() + native.glob(["manifest.json"]),
        target_compatible_with = ["prelude//cpu/constraints:cpu[wasm32]"] + facts.compatible,
        **RUST_LOCAL,
    )
    wasm_test_harness(
        name = "test-harness",
        libraries = libraries,
        module = ":test-module",
        runner = "//projects/be3/crates/be-sdk-test-runner:bin",
    )
    rust_test_names(name = "test-names", srcs = native.glob(["src/**/*.rs"]))
    be_test(
        name = "test",
        env = {
            "BE3_V8_FLAGS": TEST_V8_FLAGS,
            "LD_LIBRARY_PATH": "$(location //third-party/sysroot:amd64-test)/usr/lib/x86_64-linux-gnu",
            "VK_ICD_FILENAMES": "$(location //third-party/sysroot:lavapipe_icd.json)",
        },
        harness = ":test-harness",
        labels = ["app"],
        manifest = "Cargo.toml",
        names = ":test-names",
        test_type = "rust",
        **snapshot_attrs(native.glob(["src/**/*.rs"])),
    )

# Compiled to wasm, an app's tests paint with the font code it ships, so the
# accepted paintings in the crate's snapshots/ stay put. The guest
# finds them from CARGO_MANIFEST_DIR, taken from the crate's real Cargo.toml
# rather than a staged copy, and app-test-runner opens that directory, and
# MADE_SNAPSHOTS' when it is set, to it and nothing else.
#
# The app test's command: app-test-runner, each library in the module's
# closure in order, and the module, which draws through the sysroot's
# lavapipe, as the renderer's tests do (the env app_tests gives its be_test).
def _wasm_test_harness_impl(ctx: AnalysisContext) -> list[Provider]:
    module = ctx.attrs.module[DefaultInfo].default_outputs[0]
    closure = []
    for library in ctx.attrs.libraries:
        for wasm in library[WasmLibrariesInfo].closure + [library[DefaultInfo].default_outputs[0]]:
            if wasm not in closure:
                closure.append(wasm)
    if closure:
        module = _planned(ctx, "tests.wasm", module, closure)
    libraries = [cmd_args("--library", wasm) for wasm in closure]
    return [
        DefaultInfo(default_output = module, sub_targets = {"check": [ctx.attrs.module[DefaultInfo].sub_targets["check"][DefaultInfo]]}),
        RunInfo(args = cmd_args(ctx.attrs.runner[RunInfo], libraries, module)),
    ]

wasm_test_harness = rule(
    attrs = {
        "libraries": attrs.list(attrs.dep(providers = [WasmLibrariesInfo]), default = []),
        "module": attrs.transition_dep(cfg = wasi_transition),
        "runner": attrs.dep(providers = [RunInfo]),
        "_package_tools": _PACKAGE_TOOLS,
    },
    impl = _wasm_test_harness_impl,
)
