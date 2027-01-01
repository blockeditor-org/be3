load("@root//projects/monorepo/buck/dev:test.bzl", "be_test")

# Programs and tests in JavaScript, and in TypeScript that Node runs as it is, by dropping its types:
# nothing is compiled or installed, and a program has no dependencies but Node's own modules.
# They run on the pinned Node (projects/monorepo/buck/tools:node), for Linux on x86_64, whichever machine asks.

# What a rule that runs Node has among its attributes, for node_command: Node, and its libraries, which come
# from the sysroot, as a worker has none.
NODE_ATTRS = {
    "_libraries": attrs.default_only(attrs.dep(default = "root//third-party/sysroot:amd64-browser")),
    "_node": attrs.default_only(attrs.dep(default = "root//projects/monorepo/buck/tools:node")),
}

# The command that runs `main` in Node, with `flags` for Node itself; the program's arguments go after it.
def node_command(ctx: AnalysisContext, main, flags: list[str] = [], hidden = []) -> cmd_args:
    return cmd_args(
        "/usr/bin/env",
        cmd_args(ctx.attrs._libraries[DefaultInfo].default_outputs[0], format = "LD_LIBRARY_PATH={}/usr/lib/x86_64-linux-gnu"),
        cmd_args(ctx.attrs._node[DefaultInfo].default_outputs[0], format = "{}/bin/node"),
        flags,
        main,
        hidden = hidden,
    )

# The env of a test whose program drives a browser: Playwright, and the headless Chromium it installs, both pinned
# downloads (projects/monorepo/buck/tools). Chromium's libraries are among Node's, whose environment it inherits. It
# runs as root, so the program starts it with no sandbox.
BROWSER_ENV = {
    "BE3_CHROME": "$(location //projects/monorepo/buck/tools:chrome-headless-shell)/chrome-headless-shell",
    "NODE_PATH": "$(location //projects/monorepo/buck/tools:playwright-modules)",
}

# A program: `main`, run with `flags` for Node itself. `srcs` is every file it reads, `main` among
# them, at their own paths, so that it finds them beside itself (import.meta.dirname). A genrule runs it as
# `$(exe :NAME)`, for what a build makes with it.
def _node_binary_impl(ctx: AnalysisContext) -> list[Provider]:
    return [DefaultInfo(), RunInfo(args = node_command(ctx, ctx.attrs.main, ctx.attrs.flags, ctx.attrs.srcs))]

node_binary = rule(
    attrs = NODE_ATTRS
    | {
        "flags": attrs.list(attrs.string(), default = []),
        "main": attrs.source(),
        "srcs": attrs.list(attrs.source()),
    },
    impl = _node_binary_impl,
)

# The names ./scripts/test finds a test by (TestRunInfo's names).
def _node_test_names_impl(ctx: AnalysisContext) -> list[Provider]:
    return [DefaultInfo(default_output = ctx.actions.write("names", ctx.attrs.names))]

_node_test_names = rule(
    attrs = {"names": attrs.list(attrs.string())},
    impl = _node_test_names_impl,
)

# A test: a program that exits with a failure when it fails. `args` come before what ./scripts/test
# adds (libtest's --nocapture and a name), which the program may ignore, and may name what other targets
# build, as `$(location :NAME)`. One that drives a browser has BROWSER_ENV as its `env`.
# A costly one is labelled THOROUGH (projects/monorepo/buck/dev/test.bzl).
# It is one test, PACKAGE::NAME, with the package's own directory for PACKAGE. A program that runs several, one after
# another, names them in `tests`: it says what became of each as libtest does (`test PACKAGE::TEST ... ok`), so that the
# time limit is each test's own, and runs only those whose full name contains the name it is given.
def node_test(name, main, srcs, args = [], env = {}, flags = [], labels = [], tests = None):
    package = native.package_name().split("/")[-1]
    node_binary(name = name + "-harness", flags = flags, main = main, srcs = srcs)
    _node_test_names(name = name + "-names", names = ["{}::{}".format(package, test) for test in tests or [name]])
    be_test(name = name, args = args, env = env, harness = ":" + name + "-harness", labels = labels, names = ":" + name + "-names")
