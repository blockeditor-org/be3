# be3's crate families and which may depend on which (projects/be3/guides/repository.md),
# which projects/be3/PACKAGE hands the build's layers check as project(rust_layers = ...)
# (projects/monorepo/buck/rust/layers.bzl).

# A crate's family is the one its name equals or starts with followed by "-".
# The order does not matter: no family is another followed by "-".
FAMILIES = [
    "be-app",
    "be-block",
    "be-host",
    "be-lib",
    "be-root",
    "be-sdk",
    "be-server",
    "be-sim",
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
    "be-host": [
        "be-host",
        "be-root",
        "be-sdk",
        "be-type",
        "be-block",
        "be-server",
        "beui",
        "be-lib",
        "be-wasm",
        "tabletop",
    ],
    "be-lib": ["be-lib", "be-wasm"],
    # The root be-host runs, a guest on the apps' platform as an app is, and its parts
    # (be-root-accounts-ui).
    "be-root": ["be-root", "be-sdk", "beui", "be-lib", "be-wasm"],
    "be-sdk": ["be-sdk", "be-block", "be-type", "beui", "be-lib", "be-wasm"],
    "be-server": ["be-server", "be-block", "be-lib", "be-wasm"],
    # The deterministic test host: it steps guests, which it reaches through be-wasm, and
    # be-sim-host runs a root on be-host's runtime and test server under it, its network
    # be-block-client's dialing the server in process.
    "be-sim": ["be-sim", "be-host", "be-sdk", "be-block", "be-lib", "be-wasm"],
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
    # The build's wasm linker, which an app's links run on.
    "be-wasm-link": ["be-lib-wasm-ld"],
}

# Crates that may depend on less than their family: the app protocols stay
# independent of any GUI framework.
LAYER_DENY = {
    "be-sdk-api": ["beui"],
    "be-sdk-app-host": ["beui", "be-block"],
    "be-sdk-root": ["beui", "be-block"],
    "be-sdk-type-api": ["beui"],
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
    "exempt_suffixes": EXEMPT_SUFFIXES,
    "extras": LAYER_EXTRAS,
    "families": FAMILIES,
    "layers": LAYERS,
    "spellings": SPELLINGS,
    "why": "projects/be3/guides/repository.md",
}
