load("@root//projects/monorepo/buck/dev:browser.bzl", "BROWSER_ENV")
load("@root//projects/monorepo/buck/dev:test.bzl", "be_test")

# The tables a simulated day makes (projects/citygame/tools/build.mjs), as sub-targets by file name. Its sources are only the
# scripts that plan the city, so that a change to how it looks does not simulate them again.
def _city_tables_impl(ctx: AnalysisContext) -> list[Provider]:
    game = ctx.actions.copied_dir("scripts", {source.basename: source for source in ctx.attrs.srcs})
    out = ctx.actions.declare_output("tables", dir = True)
    ctx.actions.run(
        cmd_args(
            cmd_args(ctx.attrs._node[DefaultInfo].default_outputs[0], format = "{}/bin/node"),
            cmd_args(ctx.attrs.build, hidden = ctx.attrs.day),
            cmd_args(game, format = "--game={}"),
            cmd_args(ctx.attrs._three[DefaultInfo].default_outputs[0], format = "--three={}/build/three.cjs"),
            cmd_args(ctx.attrs.world, format = "--world={}"),
            cmd_args(out.as_output(), format = "--out={}"),
        ),
        category = "city_tables",
    )
    return [DefaultInfo(default_output = out, sub_targets = {name: [DefaultInfo(default_output = out.project(name))] for name in ["busy.js", "flow.js"]})]

city_tables = rule(
    attrs = {
        "build": attrs.source(),
        "day": attrs.source(),
        "srcs": attrs.list(attrs.source()),
        "world": attrs.source(),
        "_node": attrs.default_only(attrs.dep(default = "root//projects/monorepo/buck/tools:node")),
        "_three": attrs.default_only(attrs.dep(default = "root//projects/citygame:three")),
    },
    impl = _city_tables_impl,
)

# A check of the city (projects/citygame/AGENTS.md), run on a worker: checks/page/ in Chromium with
# checks/page.mjs, checks/world/ in Node alone with checks/world.mjs. What it runs is laid out as
# the checkout is, with no check but its own, so a change to one reruns only that one.
def _city_check_impl(ctx: AnalysisContext) -> list[Provider]:
    page = ctx.attrs.check.short_path.startswith("checks/page/")
    runner = "page.mjs" if page else "world.mjs"
    files = {"checks/" + source.basename: source for source in ctx.attrs._runners if source.basename in ([runner, "walking.mjs"] if page else [runner])}
    files[ctx.attrs.check.short_path] = ctx.attrs.check
    directory = ctx.actions.copied_dir("check", files)
    three = ctx.attrs._three[DefaultInfo].default_outputs[0]
    command = cmd_args(
        cmd_args(ctx.attrs._node[DefaultInfo].default_outputs[0], format = "{}/bin/node"),
        cmd_args(directory, format = "{}/checks/" + runner),
        cmd_args(ctx.attrs._game[DefaultInfo].default_outputs[0], format = "--game={}"),
        cmd_args(three, format = "--three={}/build/" + ("three.min.js" if page else "three.cjs")),
        cmd_args(directory, format = "{}/" + ctx.attrs.check.short_path),
        ctx.attrs.args,
    )
    return [DefaultInfo(default_output = directory), RunInfo(args = command)]

_city_check = rule(
    attrs = {
        "args": attrs.list(attrs.string(), default = []),
        "check": attrs.source(),
        "_game": attrs.default_only(attrs.dep(default = "root//projects/citygame:game")),
        "_node": attrs.default_only(attrs.dep(default = "root//projects/monorepo/buck/tools:node")),
        "_runners": attrs.list(attrs.source()),
        "_three": attrs.default_only(attrs.dep(default = "root//projects/citygame:three")),
    },
    impl = _city_check_impl,
)

def city_check(name, check, args = []):
    _city_check(name = name + "-harness", _runners = native.glob(["checks/*.mjs"]), args = args, check = check)
    be_test(name = name, env = BROWSER_ENV, harness = ":" + name + "-harness")
