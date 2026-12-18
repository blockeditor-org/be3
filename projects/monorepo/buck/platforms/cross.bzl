# The platforms that are cross-compiled from a Linux worker, and the select()
# every rule that differs between them is written with. Everything that lists
# the platforms - their targets and settings in projects/monorepo/buck/platforms/BUCK, their
# toolchains, the plans projects/monorepo/buck/rust/buckify.bxl asks cargo for and the selects
# the generated rules pick those plans by - comes from here.
#
# Each is a target platform in projects/monorepo/buck/platforms/BUCK with a config_setting beside
# it, <name>_setting, since a select key is one setting and a platform is two
# constraints. The host - Linux on x86_64 - is DEFAULT everywhere, and the wasm
# platforms are told apart by their os constraint, which none of these share.

# name: (buck2 cpu, buck2 os, Rust triple)
CROSS_PLATFORMS = {
    "android_arm64": ("arm64", "android", "aarch64-linux-android"),
    "linux_arm64": ("arm64", "linux", "aarch64-unknown-linux-gnu"),
    "macos_arm64": ("arm64", "macos", "aarch64-apple-darwin"),
    "macos_x86_64": ("x86_64", "macos", "x86_64-apple-darwin"),
    "windows_arm64": ("arm64", "windows", "aarch64-pc-windows-msvc"),
    "windows_x86_64": ("x86_64", "windows", "x86_64-pc-windows-msvc"),
}

def cross_setting(name: str) -> str:
    return "root//projects/monorepo/buck/platforms:{}_setting".format(name)

def cross_triple(name: str) -> str:
    return CROSS_PLATFORMS[name][2]

# A select() with the host's value as DEFAULT and one entry per cross platform,
# from value(name), where a platform value() gives None for keeps the default.
def per_cross_platform(default, value, extra = {}):
    branches = {"DEFAULT": default}
    branches.update(extra)
    for name in CROSS_PLATFORMS:
        chosen = value(name)
        if chosen != None:
            branches[cross_setting(name)] = chosen
    return select(branches)

# The name cargo's plan for a platform has in the crates' facts.
def plan_name(platform: str) -> str:
    return platform.replace("_", "-", 1)

# Every plan, and the setting a configuration is matched to it by. The wasi
# and wasi-html plans are one triple, the guests' another (wasm32-wasip1), the
# gpu shim's a third (wasm32-unknown-unknown) and the two host plans a fourth:
# the guests' and the HTML core's settings are the plain one's with one more
# constraint, so select() takes them as the more specific.
PLAN_SETTINGS = {
    "linux-x86_64": "root//projects/monorepo/buck/platforms:linux_x86_64_setting",
    "linux-x86_64-html": "root//projects/monorepo/buck/platforms:linux_x86_64_html_setting",
    "wasi": "root//projects/monorepo/buck/platforms:wasi_setting",
    "wasi-guest": "root//projects/monorepo/buck/platforms:wasi_guest_setting",
    "wasi-html": "root//projects/monorepo/buck/platforms:wasi_html_setting",
    "wasm32-bindgen": "root//projects/monorepo/buck/platforms:wasm32_bindgen_setting",
} | {plan_name(name): cross_setting(name) for name in CROSS_PLATFORMS}

# The plans for beui's HTML core (projects/monorepo/buck/constraints:html), and the platform each
# is built for: the crates cargo plans in them are what ./scripts/verify
# checks there.
HTML_PLANS = {
    "linux-x86_64-html": "root//projects/monorepo/buck/platforms:linux_x86_64_html",
    "wasi-html": "root//projects/monorepo/buck/platforms:wasi_html",
}
