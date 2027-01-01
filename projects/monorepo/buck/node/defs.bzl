load("@root//projects/monorepo/buck/dev:test.bzl", "be_test")

# Programs and tests in JavaScript, and in TypeScript that Node runs as it is, by dropping its types:
# nothing is compiled or installed, and a program has no dependencies but Node's own modules.
# They run on the pinned Node (projects/monorepo/buck/tools:node), for Linux on x86_64, whichever machine asks.

# A program: `main`, run with `flags` for Node itself. `srcs` is every file it reads, `main` among
# them, at their own paths, so that it finds them beside itself (import.meta.dirname). Node's
# libraries come from the sysroot, as a worker has none.
def _node_binary_impl(ctx: AnalysisContext) -> list[Provider]:
    command = cmd_args(
        "/usr/bin/env",
        cmd_args(ctx.attrs._libraries[DefaultInfo].default_outputs[0], format = "LD_LIBRARY_PATH={}/usr/lib/x86_64-linux-gnu"),
        cmd_args(ctx.attrs._node[DefaultInfo].default_outputs[0], format = "{}/bin/node"),
        ctx.attrs.flags,
        ctx.attrs.main,
        hidden = ctx.attrs.srcs,
    )
    return [DefaultInfo(), RunInfo(args = command)]

node_binary = rule(
    attrs = {
        "flags": attrs.list(attrs.string(), default = []),
        "main": attrs.source(),
        "srcs": attrs.list(attrs.source()),
        "_libraries": attrs.default_only(attrs.dep(default = "root//third-party/sysroot:amd64-browser")),
        "_node": attrs.default_only(attrs.dep(default = "root//projects/monorepo/buck/tools:node")),
    },
    impl = _node_binary_impl,
)

# The names ./scripts/test finds a test by (TestRunInfo's names): it is one test, PACKAGE::NAME, with
# the package's own directory for PACKAGE.
def _node_test_names_impl(ctx: AnalysisContext) -> list[Provider]:
    return [DefaultInfo(default_output = ctx.actions.write("names", ctx.attrs.test + "\n"))]

_node_test_names = rule(
    attrs = {"test": attrs.string()},
    impl = _node_test_names_impl,
)

# A test: a program that exits with a failure when it fails. `args` come before what ./scripts/test
# adds (libtest's --nocapture and a name), which the program may ignore.
# A costly one is labelled THOROUGH (projects/monorepo/buck/dev/test.bzl).
def node_test(name, main, srcs, args = [], flags = [], labels = []):
    node_binary(name = name + "-harness", flags = flags, main = main, srcs = srcs)
    _node_test_names(name = name + "-names", test = "{}::{}".format(native.package_name().split("/")[-1], name))
    be_test(name = name, args = args, harness = ":" + name + "-harness", labels = labels, names = ":" + name + "-names")
