load("@root//projects/monorepo/buck/dev:verify.bzl", "EVERY_PLATFORM")
load("@root//projects/monorepo/buck/platforms:profile.bzl", "PROFILE_REFS", "keep_profile")

# What ./scripts/deploy runs: be-tool-local deploy, handed the server, the be
# bundles and the app's downloads, each built for the platform it runs on
# whatever machine deploys them, in the profile the command asks for
# (-m release). Each download is zipped on a worker by package-tools archive under
# a folder of its own name, so only the zips come back here, and the APKs are
# finalized and signed locally before upload.

def _to(name: str):
    def impl(platform: PlatformInfo, refs: struct) -> PlatformInfo:
        return keep_profile(platform, getattr(refs, name)[PlatformInfo], refs)

    return transition(impl = impl, refs = {name: "root//projects/monorepo/buck/platforms:" + name} | PROFILE_REFS)

_NATIVE = ["linux_x86_64", "linux_arm64", "macos_arm64", "macos_x86_64", "windows_x86_64", "windows_arm64"]

# buck2 names a transition by the variable it is assigned to, so each has one.
_linux_x86_64 = _to("linux_x86_64")
_linux_arm64 = _to("linux_arm64")
_macos_arm64 = _to("macos_arm64")
_macos_x86_64 = _to("macos_x86_64")
_windows_arm64 = _to("windows_arm64")
_windows_x86_64 = _to("windows_x86_64")

def _deploy_impl(ctx: AnalysisContext) -> list[Provider]:
    server = ctx.attrs.server[DefaultInfo].default_outputs[0]
    command = cmd_args(
        ctx.attrs.tool[RunInfo],
        "deploy",
        "--server",
        server,
        "--be",
        cmd_args("x86_64-unknown-linux-gnu=", ctx.attrs.be_linux_x86_64[DefaultInfo].default_outputs[0], delimiter = ""),
        "--be",
        cmd_args("aarch64-unknown-linux-gnu=", ctx.attrs.be_linux_arm64[DefaultInfo].default_outputs[0], delimiter = ""),
        "--web",
        ctx.attrs.web[DefaultInfo].default_outputs[0],
    )
    apps = [(name.replace("_", "-", 1), getattr(ctx.attrs, "app_" + name)) for name in _NATIVE]
    if ctx.attrs.web_download:
        apps.append(("web", ctx.attrs.web))
    for name, bundle in apps:
        if not bundle:
            continue
        folder = "be-host-" + name
        archive = ctx.actions.declare_output(folder + ".zip")
        ctx.actions.run(
            cmd_args(ctx.attrs._archive[RunInfo], "archive", archive.as_output(), folder, bundle[DefaultInfo].default_outputs[0]),
            category = "archive",
            identifier = name,
        )
        command.add("--download", cmd_args(name, "=", archive, delimiter = ""))
    for name, apk in [("android", ctx.attrs.app_android), ("launcher-android", ctx.attrs.launcher_android)]:
        if apk:
            command.add("--download", cmd_args(name, "=", apk[DefaultInfo].default_outputs[0], delimiter = ""))
    if ctx.attrs.app_android:
        command.add("--apk-metadata", ctx.attrs.be_linux_x86_64[DefaultInfo].default_outputs[0].project("build-info.json"))
    if not ctx.attrs.app_android and not [bundle for _, bundle in apps if bundle]:
        # A deploy without downloads, as :deploy-without-downloads is, says so to the tool.
        command.add("--skip-downloads")
    return [DefaultInfo(), RunInfo(args = command)]

deploy = rule(
    attrs = {
        # The app's unsigned APK template (launcher_android is the launcher's), finalized locally with the release key, which builds
        # for Android whatever the command is configured for. It and the
        # other downloads are left out when ./scripts/deploy skips them, so
        # that nothing builds them.
        "app_android": attrs.option(attrs.dep(), default = None),
        "app_linux_arm64": attrs.option(attrs.transition_dep(cfg = _linux_arm64), default = None),
        "app_linux_x86_64": attrs.option(attrs.transition_dep(cfg = _linux_x86_64), default = None),
        "app_macos_arm64": attrs.option(attrs.transition_dep(cfg = _macos_arm64), default = None),
        "app_macos_x86_64": attrs.option(attrs.transition_dep(cfg = _macos_x86_64), default = None),
        "app_windows_arm64": attrs.option(attrs.transition_dep(cfg = _windows_arm64), default = None),
        "app_windows_x86_64": attrs.option(attrs.transition_dep(cfg = _windows_x86_64), default = None),
        "be_linux_arm64": attrs.transition_dep(cfg = _linux_arm64),
        "be_linux_x86_64": attrs.transition_dep(cfg = _linux_x86_64),
        # The fields every build-info.json this deploy ships carries beside the build's id, a
        # JSON object, which ./scripts/deploy reads from this attribute
        # (projects/monorepo/crates/be-tool-bootstrap's deploy.rs).
        "build_info": attrs.string(default = "{}"),
        # EVERY_PLATFORM (projects/monorepo/buck/dev/verify.bzl): it builds for every desktop.
        "labels": attrs.list(attrs.string(), default = [EVERY_PLATFORM]),
        "launcher_android": attrs.option(attrs.dep(), default = None),
        "server": attrs.transition_dep(cfg = _linux_x86_64),
        # Run here, so built for this machine like the command itself.
        "tool": attrs.dep(providers = [RunInfo]),
        # The web bundle with its apps, which builds for wasm whatever the
        # command is configured for.
        "web": attrs.dep(),
        # Whether the web bundle is zipped as a download too.
        "web_download": attrs.bool(default = True),
        "_archive": attrs.default_only(attrs.exec_dep(default = "root//projects/be3/crates/be-tool-package:bin", providers = [RunInfo])),
    },
    impl = _deploy_impl,
)
