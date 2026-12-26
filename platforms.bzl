load("@root//projects/be3/buck/platforms:plans.bzl", BE3_HOST_EXCLUDES = "HOST_EXCLUDES", BE3_LINKED = "LINKED", BE3_PLANS = "PLANS", BE3_SHIPPED = "SHIPPED")
load("@root//projects/monorepo/buck/platforms:plans.bzl", "host_plan", "plan_settings", MONOREPO_SHIPPED = "SHIPPED")

# Every project's Rust plans (plan() in projects/monorepo/buck/platforms/plans.bzl), which the
# build's rules read from here: the repository's one list of them, as Cargo.toml's members is of
# the crates. The host's comes first, without what each project leaves out of it.
PLANS = [host_plan(BE3_HOST_EXCLUDES)] + BE3_PLANS

PLAN_SETTINGS = plan_settings(PLANS)

# What each project ships on the cross platforms (projects/monorepo/buck/platforms/cross.bzl),
# which their plans build the host's whole workspace for: by platform, "*" being every one, the
# targets the broad check checks there (projects/monorepo/buck/dev/broad.bxl).
SHIPPED = [MONOREPO_SHIPPED, BE3_SHIPPED]

# What the broad check links there too: by platform, (target, subtarget) pairs.
LINKED = [BE3_LINKED]
