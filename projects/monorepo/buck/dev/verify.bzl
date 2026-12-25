load("@root//projects/monorepo/buck:project.bzl", "project_of")

# The rules of what ./scripts/verify and ./scripts/ci build besides the tests
# (projects/monorepo/buck/dev/test.bzl): each package's autofixes and the bootstrap's pins.
# projects/monorepo/buck/dev/verify.bxl finds every fix by kind, any rule named *_fix whose
# default output is such a fix; each builds alone too:
# `./scripts/buck build //projects/monorepo/crates/be-lib-git:fix`.

# The label of a target that configures what it builds for every platform, such as a deploy's,
# which a query of every target in one configuration leaves out (workspace.bxl).
EVERY_PLATFORM = "every_platform"

# A fixer: a command that fixes files in place, which a language or a project defines with
# fixer() and a fix runs (source_fix, combined_fix). With files, it is run on the files whose
# names end in one of suffixes, as absolute paths after its arguments, a few hundred at a time;
# without, once, with the directory holding the files after its arguments, to fix the
# suffixes' files under it as it likes.
FixerInfo = provider(fields = {"arguments": Artifact, "hidden": cmd_args})

def _fixer_impl(ctx: AnalysisContext) -> list[Provider]:
    command = cmd_args(ctx.attrs.tool[RunInfo], ctx.attrs.args)
    arguments = ctx.actions.write(
        "arguments",
        cmd_args("files" if ctx.attrs.files else "directory", ",".join(ctx.attrs.suffixes), command),
        allow_args = True,
    )[0]
    return [DefaultInfo(), FixerInfo(arguments = arguments, hidden = cmd_args(hidden = command))]

fixer = rule(
    attrs = {
        "args": attrs.list(attrs.arg(), default = []),
        "files": attrs.bool(),
        "suffixes": attrs.list(attrs.string()),
        "tool": attrs.exec_dep(providers = [RunInfo]),
    },
    impl = _fixer_impl,
)

# What a package's :fix fixes, by path in the repository, which a combined_fix reads the
# files of many packages from.
SourceFixInfo = provider(fields = {"srcs": dict[str, Artifact]})

def _fix(ctx: AnalysisContext, srcs: dict[str, Artifact], fixers, identifier: str) -> Artifact:
    sources = ctx.actions.copied_dir("sources", srcs)
    out = ctx.actions.declare_output("fix", dir = True)
    ctx.actions.run(
        cmd_args(
            ctx.attrs._tools[RunInfo],
            "fix",
            out.as_output(),
            sources,
            [cmd_args("--fixer", fixer[FixerInfo].arguments, hidden = fixer[FixerInfo].hidden) for fixer in fixers],
        ),
        category = "fix",
        identifier = identifier,
    )
    return out

# The autofixes of one package, as projects/monorepo/crates/be-tool-buck's fix: srcs, by their
# paths in the repository, copied, fixed by each of fixers in turn and compared with what they
# were.
def _source_fix_impl(ctx: AnalysisContext) -> list[Provider]:
    out = _fix(ctx, ctx.attrs.srcs, ctx.attrs.fixers, ctx.label.package or "root")
    return [DefaultInfo(default_output = out), SourceFixInfo(srcs = ctx.attrs.srcs)]

source_fix = rule(
    attrs = {
        "fixers": attrs.list(attrs.exec_dep(providers = [FixerInfo])),
        "srcs": attrs.dict(key = attrs.string(), value = attrs.source()),
        "_tools": attrs.default_only(attrs.exec_dep(default = "root//projects/monorepo/crates/be-tool-buck:bin", providers = [RunInfo])),
    },
    impl = _source_fix_impl,
)

# An autofix over the files of many packages, for a fixer that writes a file from all of them,
# which no package's :fix sees: srcs, and those of each of fixes' files whose name ends in one
# of suffixes, read as they are, fixed by fixers.
def _combined_fix_impl(ctx: AnalysisContext) -> list[Provider]:
    srcs = dict(ctx.attrs.srcs)
    for fix in ctx.attrs.fixes:
        for path, source in fix[SourceFixInfo].srcs.items():
            if any([path.endswith(suffix) for suffix in ctx.attrs.suffixes]):
                srcs[path] = source
    return [DefaultInfo(default_output = _fix(ctx, srcs, ctx.attrs.fixers, ctx.label.name))]

combined_fix = rule(
    attrs = {
        "fixers": attrs.list(attrs.exec_dep(providers = [FixerInfo])),
        "fixes": attrs.list(attrs.dep(providers = [SourceFixInfo])),
        "srcs": attrs.dict(key = attrs.string(), value = attrs.source()),
        "suffixes": attrs.list(attrs.string()),
        "_tools": attrs.default_only(attrs.exec_dep(default = "root//projects/monorepo/crates/be-tool-buck:bin", providers = [RunInfo])),
    },
    impl = _combined_fix_impl,
)

# The Starlark files' fixer, which every package's :fix runs last.
_STARLARK_FIXER = "root//projects/monorepo/buck/dev:fix-starlark"

# The package's :fix, once: every language's macros define it with the files they fix (the
# Rust ones, projects/monorepo/buck/rust/defs.bzl, with globs and fixers), and a package with
# no language's files calls it itself. starlark names its Starlark files; a glob stops at a
# package below, so each file is fixed by the package that holds it. Generated files, which a
# tool writes as it formats them, are left out. directory is where the package is in the
# repository, for a package in a cell of its own, which also names the platform its :fix is
# built for, as the root cell's PACKAGE does for it. Only the root package and the project's
# own (projects/NAME) may depend on it, for a combined_fix.
def package_fix(globs = [], fixers = [], starlark = ["BUCK", "BUCK.v2", "PACKAGE", "**/*.bzl", "**/*.bxl"], exclude = [], directory = None):
    if native.rule_exists("fix"):
        return
    package = native.package_name() if directory == None else directory
    prefix = package + "/" if package else ""
    paths = native.glob(starlark + globs, exclude = exclude)
    platform = {} if directory == None else {"default_target_platform": "root//projects/monorepo/buck/platforms:linux_x86_64"}
    project = project_of(package)
    source_fix(
        name = "fix",
        fixers = fixers + [_STARLARK_FIXER],
        srcs = {prefix + path: path for path in paths},
        visibility = ["root//:"] + (["root//projects/{}:".format(project)] if project else []),
        **platform,
    )

# The binaries of projects/monorepo/crates/be-tool-bootstrap's release, compared with the ones
# scripts/internal/pins names (projects/monorepo/crates/be-tool-buck's unpinned), so that nothing
# is downloaded while they match: the default output lists each that does not,
# and [publish] holds each such binary too, for ./scripts/ci to upload and pin.
def _bootstrap_unpinned_impl(ctx: AnalysisContext) -> list[Provider]:
    def unpinned(name, publish):
        out = ctx.actions.declare_output(name, dir = True)
        ctx.actions.run(
            cmd_args(
                ctx.attrs._tools[RunInfo],
                "unpinned",
                out.as_output(),
                ctx.attrs.dist[DefaultInfo].default_outputs[0],
                ctx.attrs.pins,
                ["--publish"] if publish else [],
            ),
            category = "bootstrap_unpinned",
            identifier = name,
        )
        return out

    return [
        DefaultInfo(
            default_output = unpinned("unpinned", False),
            sub_targets = {"publish": [DefaultInfo(default_output = unpinned("publish", True))]},
        )
    ]

bootstrap_unpinned = rule(
    attrs = {
        "dist": attrs.dep(),
        "pins": attrs.source(),
        "_tools": attrs.default_only(attrs.exec_dep(default = "root//projects/monorepo/crates/be-tool-buck:bin", providers = [RunInfo])),
    },
    impl = _bootstrap_unpinned_impl,
)

# A report ./scripts/ci makes after its build (the reports part of
# projects/monorepo/buck/dev/verify.bxl), such as a project's previews of what a pull request
# changed: projects/monorepo/crates/be-tool-verify runs `tool` with `args`, then the build's
# manifest, `--reports BASE OUT` as ./scripts/ci was given them, and `--unchecked PACKAGE` for
# each package whose test outputs a failed build cannot stand behind, or `--unchecked-all`. The
# manifest names each of `inputs` by its key, as "KEY<TAB>PATH", built for the same platform.
VerifyReportInfo = provider(fields = {"inputs": dict[str, Artifact]})

def _verify_report_impl(ctx: AnalysisContext) -> list[Provider]:
    return [
        DefaultInfo(),
        RunInfo(args = cmd_args(ctx.attrs.tool[RunInfo], ctx.attrs.args)),
        VerifyReportInfo(inputs = {key: dep[DefaultInfo].default_outputs[0] for key, dep in ctx.attrs.inputs.items()}),
    ]

verify_report = rule(
    attrs = {
        "args": attrs.list(attrs.string(), default = []),
        "inputs": attrs.dict(default = {}, key = attrs.string(), value = attrs.dep()),
        "tool": attrs.dep(providers = [RunInfo]),
    },
    impl = _verify_report_impl,
)
