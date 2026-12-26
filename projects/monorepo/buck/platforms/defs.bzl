load("@prelude//cfg/exec_platform:marker.bzl", "get_exec_platform_marker")
load("@root//projects/monorepo/buck/platforms:profile.bzl", "REMOTE_PRIORITY", "RUN_HERE")

# prelude//platforms:defs.bzl's execution_platform. With `remote`, actions run on
# the build server unless their rule asks to run locally, or here with the server as
# their cache if the command asks for that (RUN_HERE); without it, every action
# runs on this machine (projects/monorepo/guides/running/local_buck2.md). `label` names the platform,
# and with it the exec configurations (`<label>#<hash>`) and so every output path,
# so a local platform that gives the remote one's label builds into the same paths.
def _execution_platform_impl(ctx: AnalysisContext) -> list[Provider]:
    constraints = dict()
    constraints.update(ctx.attrs.cpu_configuration[ConfigurationInfo].constraints)
    constraints.update(ctx.attrs.os_configuration[ConfigurationInfo].constraints)
    for value in ctx.attrs.constraints:
        constraints[value[ConstraintValueInfo].setting.label] = value[ConstraintValueInfo]
    configuration = ConfigurationInfo(constraints = constraints, values = {})

    name = (ctx.attrs.label or ctx.label).raw_target()
    remote = ctx.attrs.remote
    platform = ExecutionPlatformInfo(
        configuration = configuration,
        executor_config = CommandExecutorConfig(
            allow_cache_uploads = remote and RUN_HERE,
            local_enabled = True,
            priority = REMOTE_PRIORITY,
            remote_cache_enabled = remote,
            remote_enabled = remote and not RUN_HERE,
            remote_execution_properties = ctx.attrs.remote_execution_properties,
            remote_execution_use_case = "buck2-default",
            use_limited_hybrid = remote and not RUN_HERE,
        ),
        label = name,
    )

    return [
        DefaultInfo(),
        platform,
        PlatformInfo(configuration = configuration, label = str(name)),
        ExecutionPlatformRegistrationInfo(
            exec_marker_constraint = get_exec_platform_marker(),
            platforms = [platform],
        ),
    ]

execution_platform = rule(
    attrs = {
        "constraints": attrs.list(attrs.dep(providers = [ConstraintValueInfo]), default = []),
        "cpu_configuration": attrs.dep(providers = [ConfigurationInfo]),
        "label": attrs.option(attrs.label(), default = None),
        "os_configuration": attrs.dep(providers = [ConfigurationInfo]),
        "remote": attrs.bool(default = True),
        "remote_execution_properties": attrs.dict(default = {}, key = attrs.string(), value = attrs.string()),
    },
    impl = _execution_platform_impl,
)

# Every execution platform, in the order buck2 tries them: the first that a
# target is compatible with runs its actions.
def _execution_platforms_impl(ctx: AnalysisContext) -> list[Provider]:
    return [
        DefaultInfo(),
        ExecutionPlatformRegistrationInfo(
            exec_marker_constraint = get_exec_platform_marker(),
            platforms = [platform[ExecutionPlatformInfo] for platform in ctx.attrs.platforms],
        ),
    ]

execution_platforms = rule(
    attrs = {"platforms": attrs.list(attrs.dep(providers = [ExecutionPlatformInfo]))},
    impl = _execution_platforms_impl,
)

# A target platform and its config_setting, <name>_setting, from one list of
# constraints: a select key is one setting, and a platform is several
# constraints.
def target_platform(name: str, constraint_values: list[str]):
    native.platform(
        name = name,
        constraint_values = constraint_values,
    )
    native.config_setting(
        name = name + "_setting",
        constraint_values = constraint_values,
    )
