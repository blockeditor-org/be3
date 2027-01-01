load("@root//projects/monorepo/buck/dev:test.bzl", "THOROUGH")
load("@root//projects/monorepo/buck/node:defs.bzl", "BROWSER_ENV", "node_test")

# What checks run with besides their own files and checks/world.mjs or checks/page.mjs, by the directory they are in.
_RUNNER = {
    "city": ["checks/layers.mjs", "checks/surfaces.js"],
    "days": ["checks/layers.mjs", "checks/surfaces.js"],
    "life": ["checks/layers.mjs"],
    "page": [],
    "player": ["checks/layers.mjs", "checks/walking.js"],
}

# A group of the city's checks (projects/citygame/AGENTS.md), all from one directory, which names the layers they run
# with: those of checks/page/ one after another in Chromium (checks/page.mjs), all others in Node alone, on one city
# (checks/world.mjs). It reads no check but its own, so a change to one reruns only its group.
def city_checks(name, checks, thorough):
    layer = checks[0]["file"].split("/")[0]
    page = layer == "page"
    main = "checks/page.mjs" if page else "checks/world.mjs"
    node_test(
        name = name,
        args = (
            ["--game=$(location :game)", "--three=$(location :three)/build/three.min.js"]
            if page
            else ["--game=$(location :{})".format(layer), "--tables=$(location :{})/tables".format(layer), "--three=$(location :three)/build/three.cjs"]
        )
        + ["--check=" + ":".join([check["name"], "{}/checks/{}".format(native.package_name(), check["file"])] + check.get("args", [])) for check in checks],
        env = BROWSER_ENV if page else {},
        labels = [THOROUGH] if thorough else [],
        main = main,
        srcs = [main] + _RUNNER[layer] + {"checks/" + check["file"]: None for check in checks}.keys(),
        tests = [check["name"] for check in checks],
    )
