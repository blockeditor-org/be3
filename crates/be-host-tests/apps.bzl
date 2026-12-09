load("@root//buck/cargo:defs.bzl", "app_packages")
load("@root//buck/program:defs.bzl", "program")
load(":costs.bzl", "COSTS", "DEFAULT")

# The apps every test's host stages whatever else it names: the apps the host
# needs to start, open the dev workspace and show the Files, and be-root, which
# be-host runs by default, with the block stack's instance it spawns.
BASE = ["file-tree", "workspace", "//crates/be-root", "//crates/be-host-stack-instance"]

# What a test's host runs from (be-lib-build-id's BE_BUNDLE): the apps it stages,
# which are all that is in the directory, and the libraries in a directory every
# test shares, beside the one be-host built. A host that held its own copy of the
# binary and of every library took 800 MB, and there are twenty.
def _host_with(name, apps, libraries = "exclude"):
    packages = [_package(app) for app in apps]
    program(
        name = name,
        app_types = [package + ":types" for package in packages],
        data = [package + ":data" for package in packages],
        files = ["build-info.json"],
        index = libraries != "only",
        libraries = libraries,
        manifests = [package + ":manifest" for package in packages],
        modules = [package + ":module" for package in packages],
    )

# An app's package: crates/be-app-<app>, or a package named by its label, such
# as a root a test runs with --root (ROOTS in BUCK), which stages as an app does
# (:manifest, :module, :data and :types) but ships in no host.
def _package(app):
    return app if app.startswith("//") else "//crates/be-app-" + app

# The name an app goes by in its host's name and HOST_TEST_APPS.
def _short(app):
    return app.split("/")[-1] if app.startswith("//") else app

# The CPU seconds of tests a group holds at most (guides/testing_a_gui.md, 6, Shared starts),
# each test at its cost alone in COSTS. A group is one action, its tests one after another:
# a larger one shares more of a start, but takes longer, and the longest group is the end of
# ./scripts/verify's critical path; its tests also rerun together when one fails or makes a
# painting that changed.
BUDGET = 64.0

# Defines the apps each test's host stages, one :host-with-<apps> for each
# distinct set of apps and :host-with-all with every app, and gives each test
# named in `apps` its host as apart_env for cargo_test, with the apps it stages
# and every app's manifest, which HostTest names the missing app from when the
# host shows a block no staged app edits. It answers that and the groups for
# cargo_test: the tests that stage the same apps, in as many groups as their
# costs (COSTS) come to in BUDGETs, each run against one be-host
# (BE3_DRIVE_SHARED, crates/be-tool-drive/src/shared.rs) as
# :test-shared-<apps>-<n>. The costliest test goes first, each into the group
# that costs least so far (the first of those that cost the same), so the
# groups cost about the same and the same table always makes the same groups.
#
# The tests named in `thorough` are grouped apart, as :test-thorough-<apps>-<n>,
# each group a thorough test of its own (THOROUGH in buck/dev/test.bzl), which
# ./scripts/verify leaves out.
def host_test_apps(apps, thorough = []):
    every = [package.removeprefix("crates/be-app-") for package in app_packages()]
    hosts = {"host-with-all": every + ["//crates/be-root", "//crates/be-host-stack-instance"]}
    apart_env = {}
    hosted = {}
    tests = [path.removeprefix("src/tests/").removesuffix(".rs") for path in glob(["src/tests/*.rs"])]
    for test, wanted in apps.items():
        if test not in tests:
            fail("{} names no test under crates/be-host-tests/src/tests".format(test))
        for app in wanted:
            if app not in every and not app.startswith("//crates/"):
                fail("{} names {}, which is not an app: there is no crates/be-app-{}".format(test, app, app))
        extra = sorted({app: True for app in wanted if app not in BASE}.keys())
        name = "host-with-" + ("+".join([_short(app) for app in extra]) if extra else "base")
        hosts[name] = sorted(BASE + extra)
        hosted[test] = name
        apart_env[test] = {
            "BE_BUNDLE": "$(location :{}):$(location :host-libraries)".format(name),
            "HOST_TEST_APPS": ",".join([_short(app) for app in hosts[name]]),
            "HOST_TEST_MANIFESTS": ":".join(["$(location //crates/be-app-{}:manifest)".format(app) for app in every]),
        }
    for name, staged in hosts.items():
        _host_with(name, staged, "include" if name == "host-with-all" else "exclude")
    _host_with("host-libraries", every, "only")
    for test in COSTS:
        if test not in tests:
            fail("costs.bzl names {}, which is no test under crates/be-host-tests/src/tests".format(test))
    for test in thorough:
        if test not in tests:
            fail("thorough names {}, which is no test under crates/be-host-tests/src/tests".format(test))
    by_host = {}
    for test in sorted(tests):
        kind = "thorough" if test in thorough else "shared"
        by_host.setdefault((kind, hosted.get(test, "host-with-all")), []).append(test)
    groups = {}
    for (kind, host), grouped in by_host.items():
        env = apart_env.get(grouped[0], {}) | {"BE3_DRIVE_SHARED": "1"}
        cost = {test: COSTS.get(test, DEFAULT) for test in grouped}
        total = 0.0
        for test in grouped:
            total += cost[test]
        count = max(1, int((total + BUDGET - 0.001) // BUDGET))
        loads = [0.0] * count
        parts = [[] for _ in range(count)]
        for test in sorted(grouped, key = lambda test: (-cost[test], test)):
            lightest = 0
            for index in range(count):
                if loads[index] < loads[lightest]:
                    lightest = index
            loads[lightest] += cost[test]
            parts[lightest].append(test)
        for index in range(count):
            groups["{}-{}-{}".format(kind, host.removeprefix("host-with-"), index + 1)] = {
                "env": env,
                "parts": sorted(parts[index]),
                "thorough": kind == "thorough",
            }
    return apart_env, groups
