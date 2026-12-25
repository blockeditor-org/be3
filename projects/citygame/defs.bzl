load("@root//projects/monorepo/buck/dev:browser.bzl", "BROWSER_ENV")
load("@root//projects/monorepo/buck/dev:test.bzl", "be_test")

_NODE = {
    "_node": attrs.default_only(attrs.dep(default = "root//projects/monorepo/buck/tools:node")),
    "_three": attrs.default_only(attrs.dep(default = "root//projects/citygame:three")),
}

def _node(ctx: AnalysisContext) -> cmd_args:
    return cmd_args(ctx.attrs._node[DefaultInfo].default_outputs[0], format = "{}/bin/node")

def _three(ctx: AnalysisContext, file: str) -> cmd_args:
    return cmd_args(ctx.attrs._three[DefaultInfo].default_outputs[0], format = "--three={}/build/" + file)

# The tables that simulated days make (projects/citygame/tools/tables.mjs), as sub-targets by file name.
def _city_tables_impl(ctx: AnalysisContext) -> list[Provider]:
    game = ctx.actions.copied_dir("game", {source.short_path.removeprefix("game/"): source for source in ctx.attrs.srcs})
    out = ctx.actions.declare_output("tables", dir = True)
    ctx.actions.run(
        cmd_args(
            _node(ctx),
            cmd_args(ctx.attrs._make, hidden = [ctx.attrs._day, ctx.attrs._layers]),
            cmd_args(game, format = "--game={}"),
            _three(ctx, "three.cjs"),
            cmd_args(ctx.attrs._world, format = "--world={}"),
            cmd_args(out.as_output(), format = "--out={}"),
        ),
        category = "city_tables",
    )
    return [DefaultInfo(default_output = out, sub_targets = {name: [DefaultInfo(default_output = out.project(name))] for name in ["busy.js", "flow.js"]})]

_city_tables = rule(
    attrs = _NODE
    | {
        "srcs": attrs.list(attrs.source()),
        "_day": attrs.source(),
        "_layers": attrs.source(),
        "_make": attrs.source(),
        "_world": attrs.source(),
    },
    impl = _city_tables_impl,
)

def city_tables(name, srcs):
    _city_tables(name = name, _day = "tools/days/day.js", _layers = "checks/layers.mjs", _make = "tools/tables.mjs", _world = "checks/world.mjs", srcs = srcs)

# The city as it stands, built once here so that the page only reads it (projects/citygame/tools/bake.mjs), as sub-targets by file name.
def _city_stored_impl(ctx: AnalysisContext) -> list[Provider]:
    out = ctx.actions.declare_output("built", dir = True)
    game = ctx.attrs.game[DefaultInfo].default_outputs[0]
    ctx.actions.run(
        cmd_args(
            _node(ctx),
            "--max-old-space-size=9000",
            "--stack-size=8000",
            cmd_args(ctx.actions.copied_dir("bake", {source.short_path: source for source in ctx.attrs.tools}), format = "{}/tools/bake.mjs"),
            cmd_args(game, format = "--game={}"),
            cmd_args(game, format = "--tables={}/tables"),
            _three(ctx, "three.cjs"),
            cmd_args(out.as_output(), format = "--out={}"),
        ),
        category = "city_stored",
    )
    return [
        DefaultInfo(
            default_output = out, sub_targets = {name: [DefaultInfo(default_output = out.project(name))] for name in ["shapes.bin", "world.bin", "world.js"]}
        ),
    ]

city_stored = rule(
    attrs = _NODE
    | {
        "game": attrs.dep(),
        "tools": attrs.list(attrs.source()),
    },
    impl = _city_stored_impl,
)

# A check of the city (projects/citygame/AGENTS.md), run on a worker with the layers its directory names: checks/page/ in
# Chromium with checks/page.mjs, the others in Node alone with checks/world.mjs. What it runs is laid out as the checkout
# is, with no check but its own, so a change to one reruns only that one.
def _city_check_impl(ctx: AnalysisContext) -> list[Provider]:
    page = ctx.attrs.layer == "page"
    directory = ctx.actions.copied_dir("check", {source.short_path: source for source in [ctx.attrs.check] + ctx.attrs.runner})
    game = ctx.attrs.game[DefaultInfo].default_outputs[0]
    command = cmd_args(
        _node(ctx),
        cmd_args(directory, format = "{}/checks/" + ("page.mjs" if page else "world.mjs")),
        cmd_args(game, format = "--game={}"),
        [] if page else cmd_args(game, format = "--tables={}/tables"),
        _three(ctx, "three.min.js" if page else "three.cjs"),
        cmd_args(directory, format = "{}/" + ctx.attrs.check.short_path),
        ctx.attrs.args,
    )
    return [DefaultInfo(default_output = directory), RunInfo(args = command)]

_city_check = rule(
    attrs = _NODE
    | {
        "args": attrs.list(attrs.string(), default = []),
        "check": attrs.source(),
        "game": attrs.dep(),
        "layer": attrs.string(),
        "runner": attrs.list(attrs.source()),
    },
    impl = _city_check_impl,
)

def city_check(name, check, args = []):
    layer = check.split("/")[1]
    _city_check(
        name = name + "-harness",
        args = args,
        check = check,
        game = ":game" if layer == "page" else ":" + layer,
        layer = layer,
        runner = {
            "city": ["checks/surfaces.js", "checks/layers.mjs", "checks/world.mjs"],
            "days": ["checks/surfaces.js", "checks/layers.mjs", "checks/world.mjs"],
            "page": ["checks/page.mjs"],
            "player": ["checks/walking.js", "checks/layers.mjs", "checks/world.mjs"],
        }.get(layer, ["checks/layers.mjs", "checks/world.mjs"]),
    )
    be_test(name = name, env = BROWSER_ENV if layer == "page" else {}, harness = ":" + name + "-harness")
