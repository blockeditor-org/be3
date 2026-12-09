# Which crate families may depend on which (guides/repository.md), checked for
# every workspace crate when its BUCK file loads (check_layers, which
# cargo_package() in buck/cargo/defs.bzl calls) from its dependencies in its
# facts (its PACKAGE), on every platform cargo planned it for. Only normal and build
# dependencies are checked: dev-dependencies, which end-to-end tests use to
# reach across the stack, are not.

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
    "cvl2",
    "logicgame",
    "tabletop",
]

# What each family's crates may depend on: a crate whose name is an entry or
# starts with it followed by "-". A family not named here (be-tool) may depend
# on anything, and as no family names be-tool or cvl2, nothing else may depend
# on them.
LAYERS = {
    # Not be-app: each app is a module of its own.
    "be-app": ["be-sdk", "be-type", "be-worker", "be-block", "beui", "be-lib", "be-wasm", "logicgame", "tabletop"],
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
        "logicgame",
        "tabletop",
    ],
    "be-lib": ["be-lib", "be-wasm"],
    # The root be-host runs in place of its own UI, a guest on the apps' platform as an app is,
    # and what it shares with be-host's own UI (be-root-accounts-ui).
    "be-root": ["be-root", "be-sdk", "beui", "be-lib", "be-wasm"],
    "be-sdk": ["be-sdk", "be-block", "be-type", "beui", "be-lib", "be-wasm"],
    "be-server": ["be-server", "be-block", "be-lib", "be-wasm"],
    # The deterministic test host: it steps guests, which it reaches through be-wasm, and
    # be-sim-host runs a root on be-host's runtime and test server under it, its network
    # be-block-client's dialing the server in process, its tree and paintings read with beui's.
    "be-sim": ["be-sim", "be-host", "be-sdk", "be-block", "beui", "be-lib", "be-wasm"],
    "be-type": ["be-type", "be-sdk-type", "be-block", "be-lib", "be-wasm", "logicgame", "tabletop"],
    # The guest ABI and running wasm guests: the base, under be-lib.
    "be-wasm": ["be-wasm"],
    # An app's workers compute with no gpu and no host services, so they need no more.
    "be-worker": ["be-worker", "be-sdk-worker", "be-lib", "be-wasm"],
    "beui": ["beui", "be-lib", "be-wasm"],
    "cvl2": [],
    "logicgame": ["be-lib"],
    # A game is a pure guest, answered the WASI every pure guest is (be-wasm-pure-wasi).
    "tabletop": ["tabletop", "be-lib", "be-wasm"],
}

# Crates that may depend on more than their family.
LAYER_EXTRAS = {
    # decisions/be_server_portal_ui_only_in_the_executable.md
    "be-server-portal-ui": ["beui"],
}

# Crates that may depend on less than their family: the app protocols stay
# independent of any GUI framework.
LAYER_DENY = {
    "be-sdk-api": ["beui"],
    "be-sdk-app-host": ["beui", "be-block"],
    "be-sdk-root": ["beui", "be-block"],
    "be-sdk-type-api": ["beui"],
}

# Test harnesses and benchmarks, which drive whole programs, are not checked.
LAYER_EXEMPT_SUFFIXES = ["-bench", "-tests", "-testing"]

def _matches(name, entry):
    return name == entry or name.startswith(entry + "-")

def _family(name):
    for family in FAMILIES:
        if _matches(name, family):
            return family
    return None

def _workspace_deps(crate):
    deps = {}
    for entry in crate["platforms"].values():
        named = entry.get("named_deps", {}).values()
        for dep in entry["deps"] + list(named) + [dep for bin in entry["binaries"].values() for dep in bin]:
            if dep.startswith("//crates/"):
                deps[dep.removeprefix("//crates/").split(":")[0]] = True
    return deps.keys()

# One spelling for each of beui's items: a crate outside beui that needs beui without the components
# depends on beui-documents under the name `beui`, so it writes `beui::Pos` as every other crate
# does, and never on the facade as well (decisions/beui_facade_excludes_the_engine.md).
def _check_one_spelling(crate):
    name = crate["name"]
    for entry in crate["platforms"].values():
        plain = [dep.removeprefix("//crates/").split(":")[0] for dep in entry["deps"] + entry["test_deps"] if dep.startswith("//crates/")]
        # The library's renames and the tests' alike: a test naming beui-documents otherwise would
        # spell its items a second way.
        named = entry.get("named_deps", {}) | entry.get("test_named_deps", {})
        documents_named = [alias for alias, dep in named.items() if dep == "//crates/beui-documents:beui-documents"]
        if "beui-documents" in plain and not _matches(name, "beui"):
            fail(
                '{} depends on beui-documents by its own name; depend on it as `beui = {{ path = "../beui-documents", package = "beui-documents" }}`, so its items are spelled as everywhere else (decisions/beui_facade_excludes_the_engine.md)'.format(
                    name
                )
            )
        if any([alias != "beui" for alias in documents_named]):
            fail("{} names beui-documents something other than `beui` (decisions/beui_facade_excludes_the_engine.md)".format(name))
        if documents_named and "beui" in plain:
            fail("{} depends on both the beui facade and beui-documents; depend on one (decisions/beui_facade_excludes_the_engine.md)".format(name))

def check_layers(crate):
    name = crate["name"]
    family = _family(name)
    if family == None:
        fail(
            "{} is in no crate family; name it with one of {} (guides/repository.md), or add its family to FAMILIES and LAYERS in buck/cargo/layers.bzl".format(
                name, ", ".join(FAMILIES)
            )
        )
    _check_one_spelling(crate)
    if family not in LAYERS or any([name.endswith(suffix) for suffix in LAYER_EXEMPT_SUFFIXES]):
        return
    allowed = LAYERS[family] + LAYER_EXTRAS.get(name, [])
    denied = LAYER_DENY.get(name, [])
    for dep in _workspace_deps(crate):
        if any([_matches(dep, entry) for entry in denied]) or not any([_matches(dep, entry) for entry in allowed]):
            fail(
                (
                    "{name} depends on {dep}, which its layer may not: a {family} crate may depend only on {allowed}{denied} "
                    + "(buck/cargo/layers.bzl, guides/repository.md). Move what {name} needs from {dep} into a crate it may use, "
                    + "move {name} into a family that may use {dep} by renaming it, or make {dep} a dev-dependency if only tests need it."
                ).format(
                    name = name,
                    allowed = ", ".join([entry + "-*" for entry in allowed]) or "nothing first-party",
                    denied = "".join([", and not on " + entry + "-*" for entry in denied]),
                    dep = dep,
                    family = family,
                )
            )
