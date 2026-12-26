load(":cross.bzl", "CROSS_PLATFORMS", "cross_setting", "plan_name")

# A Rust plan: one build buck2 stands in for, as cargo is asked for it (buckify,
# projects/monorepo/crates/be-tool-buck/src/plan.rs), and the platform its crates are built for.
# Every project names the plans of its own platforms (projects/PROJECT/buck/platforms/plans.bzl),
# and the root's platforms.bzl joins them; the host's comes first.
#
# - name: the plan's name, which the crates' facts key what cargo planned by;
# - platform: the target platform, and setting its config_setting (target_platform() in
#   defs.bzl);
# - triple: rustc's target, which the toolchains build the platform for;
# - packages: {"only": PICKS}, or {"workspace_except": PICKS}, each pick a crate's name or
#   {"prefix": PREFIX, "except": [NAME, ...], "without_examples": BOOL}, the workspace crates
#   whose names start with PREFIX;
# - mode: "build", or "test" where there are tests, so the plan has the dev-dependencies;
# - lib: the libraries alone; programs: whether the crates' binaries and examples are built;
# - rustc_flags: what every first-party crate is built with there, and cargo_rustflags what
#   cargo plans under, so a cfg picks dependencies as it picks code;
# - c_flags: what the C and C++ a build script compiles there is compiled with;
# - verified: whether ./scripts/verify's tests compile on the platform, which the broad check
#   then leaves to them (projects/monorepo/buck/dev/broad.bxl);
# - wasm_linker: for a wasm platform, the linker its links run, in place of
#   projects/monorepo/crates/be-lib-wasm-ld, which it is run as (projects/monorepo/buck/tools:wasm-ld, and :wasm-ld-PLAN for one that names its own).
def plan(
    name, platform, triple, packages, mode = "build", lib = False, programs = True, rustc_flags = [], cargo_rustflags = "", c_flags = [], verified = False, wasm_linker = None
):
    return {
        "c_flags": c_flags,
        "cargo_rustflags": cargo_rustflags,
        "lib": lib,
        "mode": mode,
        "name": name,
        "packages": packages,
        "platform": platform,
        "programs": programs,
        "rustc_flags": rustc_flags,
        "setting": platform + "_setting",
        "triple": triple,
        "verified": verified,
        "wasm_linker": wasm_linker,
    }

# The host, Linux on x86_64: every workspace crate but those the projects leave out of it
# (exclude), and made again for each cross platform (cross.bzl).
def host_plan(exclude):
    return plan(
        name = "linux-x86_64",
        mode = "test",
        packages = {"workspace_except": exclude},
        platform = "root//projects/monorepo/buck/platforms:linux_x86_64",
        triple = "x86_64-unknown-linux-gnu",
        verified = True,
    )

# Every plan's name to its setting, the cross platforms' included.
def plan_settings(plans):
    return {entry["name"]: entry["setting"] for entry in plans} | {plan_name(name): cross_setting(name) for name in CROSS_PLATFORMS}

# A select() over the plans' settings: value(plan), or default where it gives None.
def per_plan(plans, value, default):
    branches = {"DEFAULT": default}
    for entry in plans:
        chosen = value(entry)
        if chosen != None:
            branches[entry["setting"]] = chosen
    return select(branches)

# What be-tool-buck's plan reads (plan.rs).
def plans_for_cargo(plans):
    return [{key: entry[key] for key in ["cargo_rustflags", "lib", "mode", "name", "packages", "programs", "triple"]} for entry in plans]

# What the build's own crates ship on the cross platforms, which the broad check checks there
# (SHIPPED in @root//:platforms.bzl): the bootstrap, on every desktop.
SHIPPED = {"*": ["//projects/monorepo/crates/be-tool-bootstrap:bin"], "android_arm64": []}
