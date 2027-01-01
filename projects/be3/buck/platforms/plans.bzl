load("@root//projects/monorepo/buck/platforms:plans.bzl", "plan")

# be3's Rust plans (plan() in projects/monorepo/buck/platforms/plans.bzl), and the crates it
# leaves out of the host's: the wasm-only ones.
HOST_EXCLUDES = [
    # Every app with no examples. An editor with examples is built for the host as well, where
    # they run (editor() in projects/be3/buck/wasm/defs.bzl).
    {"prefix": "be-app-", "without_examples": True},
    {"prefix": "be-command-"},
    "be-sdk",
    "be-sdk-beui",
    "be-wasm-gpu-shim",
    "be-wasm-capabilities-shim",
    "be-server-portal-ui",
    "be-server-bin",
    "be-tool-paint-review-web",
    "be-wasm-release-testing",
    "be-wasm-root-web-testing",
    "beui-platform-web-conformance",
    # PDFium, which it links, is built only for the apps' platform.
    "be-worker-pdf-render",
]

# The crates that build on beui's HTML core, for the browser and for the host.
_HTML = [
    "beui",
    "beui-dock",
    "beui-dock-host",
    "beui-dock-state",
    "beui-keyboard",
    "beui-view",
    "beui-html",
    "beui-core-html",
    "beui-components-unstyled",
    "beui-components-styled",
    "be-root-accounts-ui",
    "be-server-portal-ui",
]

# be3's wasm linker, which links the libraries apps share and the apps linked against them
# (projects/be3/guides/app_libraries.md), and every other wasm link of its platforms.
_LINKER = "//projects/be3/crates/be-wasm-link:bin"

# The cfg that picks beui's HTML core (projects/be3/guides/beui.md, Two cores), which its
# platforms' crates are built and planned with: cargo evaluates
# [target.'cfg(beui_html)'.dependencies] against RUSTFLAGS, so each core's dependencies drop out
# of the other's plans.
_HTML_CFG = ["--cfg", "beui_html"]

PLANS = [
    # be-host, beui's demo drawn with wgpu and the entry it runs through, the paint
    # review page, beui-html's live DOM, the pages that test a release module and the root entry for
    # the web and the page that holds the web platform to the window contract.
    plan(
        name = "wasi",
        lib = True,
        packages = {
            "only": [
                "be-host",
                "beui-demo",
                "beui-host-window",
                "be-tool-paint-review-web",
                "beui-html",
                "be-wasm-release-testing",
                "be-wasm-root-web-testing",
                "beui-platform-web-conformance",
            ]
        },
        platform = "root//projects/monorepo/buck/platforms:wasi",
        triple = "wasm32-wasip1-threads",
        wasm_linker = _LINKER,
    ),
    # Every guest (projects/be3/guides/app_libraries.md): the apps, their commands, the libraries apps are linked
    # against (wasm_library in projects/be3/buck/wasm/defs.bzl), the echo guest, pure and staged
    # as an app, the guests that drive the gpu (one through wasi:webgpu's bindings, one awaiting
    # it across its steps), the guest that asks its spawner, and its worker, the guests that test
    # capabilities and the block stack's crates over them, the block stack's instance, the apps'
    # workers, beui's demo, the paint review, whose tests paint as an app's do, be-root, be-space and be-reports, the
    # roots linked as apps are (projects/be3/decisions/a_root_links_beui_as_an_app_does.md), and
    # the pure guests: the games, every app's type module (be-type-bundle runs them in process on
    # the host), the remap module and the testing root, which the host's own tests run. A plan of
    # their own, single-threaded wasm32-wasip1
    # (projects/be3/decisions/guests_are_single_threaded.md), since they want a different wgpu
    # from the web bundle's. Their binaries and examples run on the host, not as guests.
    #
    # `be_guest` marks a guest: `target_arch = "wasm32"` alone is also the browser's program, so
    # code for one or the other says `be_guest`. A Cargo.toml cannot read it, so a crate's
    # dependencies for a guest are under
    # `cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))`, which only a guest's
    # wasm32-wasip1 is, and the browser's under `target_feature = "atomics"`. An app's C and C++
    # is linked into position-independent modules (projects/be3/guides/app_libraries.md), and
    # cc-rs leaves -fPIC out on wasm, so the C and C++ a build script compiles for one asks for
    # it.
    plan(
        name = "wasi-guest",
        c_flags = ["-fPIC"],
        mode = "test",
        packages = {
            "only": [
                {"prefix": "be-app-"},
                {"prefix": "be-command-"},
                {"prefix": "be-sdk-library-"},
                "be-wasm-guest-echo",
                "be-wasm-guest-asking",
                "be-wasm-capabilities-testing",
                "be-block-client-guest-testing",
                "be-host-stack-guest-testing",
                "be-host-stack-instance",
                "be-wasm-guest-webgpu",
                "be-wasm-guest-paced-gpu",
                "be-wasm-painter-testing",
                "be-sdk-worker-echo",
                {"prefix": "be-worker-"},
                "be-sdk",
                "be-sdk-beui",
                "beui-demo",
                "be-tool-paint-review",
                "be-root",
                "be-reports",
                "be-space",
                "be-space-testing",
                {"prefix": "tabletop-rules-"},
                {"except": ["be-type-bundle"], "prefix": "be-type-"},
                "be-lib-remap-module",
                "be-wasm-root-testing",
            ]
        },
        platform = "root//projects/be3/buck/platforms:wasi_guest",
        programs = False,
        rustc_flags = ["--cfg", "be_guest"],
        triple = "wasm32-wasip1",
        verified = True,
        wasm_linker = _LINKER,
    ),
    # The browser's gpu and capabilities shims, which wasm-bindgen binds to the page:
    # wasm-bindgen code for wasm32-unknown-unknown, not a guest.
    plan(
        name = "wasm32-bindgen",
        packages = {"only": ["be-wasm-gpu-shim", "be-wasm-capabilities-shim"]},
        platform = "root//projects/be3/buck/platforms:wasm32_bindgen",
        triple = "wasm32-unknown-unknown",
        wasm_linker = _LINKER,
    ),
    # beui's HTML core in the browser, with the crates whose native side runs
    # only on the native core, such as the shared tests' fixtures program, and
    # beui's demo in the browser and the entry it runs through.
    plan(
        name = "wasi-html",
        cargo_rustflags = " ".join(_HTML_CFG),
        lib = True,
        packages = {"only": _HTML + ["beui-tests", "beui-demo", "beui-host-window"]},
        platform = "root//projects/be3/buck/platforms:wasi_html",
        rustc_flags = _HTML_CFG,
        triple = "wasm32-wasip1-threads",
        wasm_linker = _LINKER,
    ),
    # And on the host, with be-server-bin, the server's executable, which
    # renders its account portal on that core.
    plan(
        name = "linux-x86_64-html",
        cargo_rustflags = " ".join(_HTML_CFG),
        mode = "test",
        packages = {"only": _HTML + ["be-server-bin"]},
        platform = "root//projects/be3/buck/platforms:linux_x86_64_html",
        rustc_flags = _HTML_CFG,
        triple = "x86_64-unknown-linux-gnu",
    ),
]

# What be3 ships on the cross platforms, which the broad check checks there (SHIPPED in
# @root//:platforms.bzl), "*" being every one: be-host (as a library on Android), and on linux
# arm64 `be` too (projects/be3/crates/be-tool-local:deploy).
SHIPPED = {
    "*": ["//projects/be3/crates/be-host:bin", "//projects/be3/crates/be-host-recording:bin"],
    "android_arm64": ["//projects/be3/crates/be-host:be-host", "//projects/be3/crates/be-host-recording:be-host-recording"],
    "linux_arm64": ["//projects/be3/crates/be-host:bin", "//projects/be3/crates/be-host-recording:bin", "//projects/be3/crates/be-tool-cli:bin"],
}

# What the broad check links beyond checking, per platform: be-host's library on Android, recorder
# and all
# (libbe_host.so), which only the APK targets link otherwise, so a link that fails there (two
# C++ runtimes, projects/be3/decisions/one_cpp_runtime_beside_v8_on_android.md, or a missing
# native library) shows before a deploy. A check pass never links.
LINKED = {"android_arm64": [("//projects/be3/crates/be-host-recording:be-host-recording", "cdylib")]}
