# be3's crate families and which may depend on which (projects/be3/guides/repository.md),
# which projects/be3/PACKAGE hands the build's layers check as project(rust_layers = ...)
# (projects/monorepo/buck/rust/layers.bzl).

# A crate's family is the one its name equals or starts with followed by "-".
# The order does not matter: no family is another followed by "-".
FAMILIES = [
    "be-app",
    "be-block",
    "be-command",
    "be-host",
    "be-lib",
    "be-root",
    "be-sdk",
    "be-server",
    "be-sim",
    "be-reports",
    "be-space",
    "be-tool",
    "be-type",
    "be-wasm",
    "be-worker",
    "beui",
    "tabletop",
]

# What each family's crates may depend on: a crate whose name is an entry or
# starts with it followed by "-". A family not named here (be-tool) may depend
# on anything, and as no family names be-tool, nothing else may depend
# on them.
LAYERS = {
    # Not be-app: each app is a module of its own.
    "be-app": ["be-sdk", "be-type", "be-worker", "be-block", "beui", "be-lib", "be-wasm", "tabletop"],
    # be-sdk-type-*: the type-module protocol the block stack runs types through.
    "be-block": ["be-block", "be-lib", "be-wasm", "be-sdk-type"],
    # An app's commands show nothing, and may use other apps' (be-command-*).
    "be-command": ["be-command", "be-sdk", "be-type", "be-block", "be-lib", "be-wasm"],
    "be-host": [
        "be-host",
        "be-root",
        "be-sdk",
        "be-reports",
        "be-space",
        "be-type",
        "be-block",
        "be-server",
        "beui",
        "be-lib",
        "be-wasm",
        "tabletop",
    ],
    "be-lib": ["be-lib", "be-wasm"],
    # The root that shows a person's reports, a guest as be-root is.
    "be-reports": ["be-sdk", "beui", "be-lib", "be-wasm"],
    # The root be-host runs, a guest on the apps' platform as an app is, and its parts
    # (be-root-accounts-ui, be-root-desk).
    "be-root": ["be-root", "be-sdk", "beui", "be-lib", "be-wasm"],
    "be-sdk": ["be-sdk", "be-block", "be-type", "beui", "be-lib", "be-wasm"],
    "be-server": ["be-server", "be-block", "be-lib", "be-wasm"],
    # The deterministic test host: it steps guests, which it reaches through be-wasm, and
    # be-sim-host runs a root on be-host's runtime and test server under it, its network
    # be-block-client's dialing the server in process.
    "be-sim": ["be-sim", "be-host", "be-sdk", "be-block", "be-lib", "be-wasm"],
    # The root that shows another's windows in 3D, a guest as be-root is.
    "be-space": ["be-sdk", "beui", "be-lib", "be-wasm"],
    "be-type": ["be-type", "be-sdk-type", "be-block", "be-lib", "be-wasm", "tabletop"],
    # The guest ABI and running wasm guests: the base, under be-lib.
    "be-wasm": ["be-wasm"],
    # An app's workers compute with no gpu and no host services, so they need no more.
    "be-worker": ["be-worker", "be-sdk-worker", "be-lib", "be-wasm"],
    "beui": ["beui", "be-lib", "be-wasm"],
    # A game is a pure guest, answered the WASI every pure guest is (be-wasm-pure-wasi).
    "tabletop": ["tabletop", "be-lib", "be-wasm"],
}

# Crates that may depend on more than their family.
LAYER_EXTRAS = {
    # projects/be3/decisions/be_server_portal_ui_only_in_the_executable.md
    "be-server-portal-ui": ["beui"],
    # How a root has its host set the displays and the input devices up, and a person's
    # preferences, in the vocabulary beui and the app protocol share (be-lib-ui-types): what
    # both interfaces carry of them is typed, so any root and any host speak it.
    "be-wasm-host-types": ["be-lib-ui-types"],
    # The build's wasm linker, which an app's links run on.
    "be-wasm-link": ["be-lib-wasm-ld"],
    "be-wasm-root-api": ["be-lib-ui-types"],
    "be-wasm-root-host": ["be-lib-ui-types"],
    "be-wasm-stack-api": ["be-lib-ui-types"],
}

# What be-host's platform crates never depend on, however far down: the blocks, the block types,
# the server, the block stack, the apps staged, what reads an app's manifest, and the interfaces the
# stack and the type modules speak. be-host runs wasm and serves the interfaces granted, knowing
# nothing of be3's types or stack (projects/be3/plans/host_as_platform_adapter.md).
HOST_PLATFORM_DENY = [
    "be-block",
    "be-type",
    "be-server",
    "be-host-stack",
    "be-host-core",
    "be-host-blocks",
    "be-sdk-type",
    "be-wasm-stack-api",
    "be-host-staged",
    "be-sdk-manifest",
]

# be-host and the crates it links for the platform, which depend on none of HOST_PLATFORM_DENY.
HOST_PLATFORM = [
    "be-host",
    "be-host-base",
    "be-host-desktop",
    "be-host-grants",
    "be-host-programs",
    "be-host-recorder",
    "be-host-recording",
    "be-host-remap-host",
    "be-host-root",
    "be-host-services",
    "be-host-shipped",
    "be-host-space",
    "be-host-wayland",
    "be-host-win32",
    "be-host-win32-capture",
    "be-host-win32-input",
    "be-sdk-app-host",
    "be-wasm-guest-host",
    "be-wasm-host",
    "be-wasm-host-types",
    "be-wasm-panic",
    "be-wasm-password",
    "be-wasm-root-api",
    "be-wasm-root-host",
    "be-wasm-sandbox-host",
    "be-wasm-threads",
]

# Crates that may depend on less than their family by their own rule: the app protocols stay
# independent of any GUI framework.
LAYER_DENY = {
    "be-sdk-api": ["beui"],
    "be-sdk-app-host": ["beui", "be-block"],
    "be-sdk-root": ["beui", "be-block"],
    "be-sdk-type-api": ["beui"],
}

# What these may never come to depend on, at any depth: what be-host's platform crates may not, for
# them and for the crates of families that may reach it which they depend on.
LAYER_DENY_REACHING = {crate: HOST_PLATFORM_DENY for crate in HOST_PLATFORM + ["be-sdk-api", "be-sdk-descriptors"]}

# Who may build UI of beui's components, by themselves or with the facade that holds them: every
# family that may use beui but be-host's, as the host shows its root and draws no UI of its own.
COMPONENT_USERS = [
    "be-app",
    "be-root",
    "be-sdk",
    "be-server-portal-ui",
    "be-reports",
    "be-space",
    "beui",
]

# Who may depend on what only some may: the block stack's interface is for the stack, what
# serves it, and the roots that reach it.
LAYER_USERS = {
    # No be-host that is deployed records, so none reaches what does.
    "be-host-recorder": ["be-host-recording", "be-host-tests", "be-tool"],
    "be-host-recording": [],
    "be-wasm-stack-api": ["be-host", "be-root", "be-sdk", "be-sim", "be-tool"],
    "beui": COMPONENT_USERS,
    "beui-components-styled": COMPONENT_USERS,
    "beui-components-unstyled": COMPONENT_USERS,
}

# One spelling for each of beui's items: a crate outside beui that needs beui without the
# components depends on beui-documents under the name `beui`, so it writes `beui::Pos` as every
# other crate does, and never on the facade as well
# (projects/be3/decisions/beui_facade_excludes_the_engine.md).
SPELLINGS = [
    {
        "crate": "beui-documents",
        "name": "beui",
        "outside": "beui",
        "why": "projects/be3/decisions/beui_facade_excludes_the_engine.md",
    },
]

# Test harnesses and benchmarks, which drive whole programs, are not checked.
EXEMPT_SUFFIXES = ["-bench", "-tests", "-testing"]

LAYERS_SETTINGS = {
    "deny": LAYER_DENY,
    "deny_reaching": LAYER_DENY_REACHING,
    "exempt_suffixes": EXEMPT_SUFFIXES,
    "extras": LAYER_EXTRAS,
    "families": FAMILIES,
    "layers": LAYERS,
    "spellings": SPELLINGS,
    "users": LAYER_USERS,
    "why": "projects/be3/guides/repository.md",
}
