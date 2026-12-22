# Which crates a workspace crate may depend on, checked when its BUCK file loads (check_layers,
# which cargo_package() in projects/monorepo/buck/rust/defs.bzl calls) from its dependencies in
# its facts (its PACKAGE), on every platform cargo planned it for. Only normal and build
# dependencies are checked: dev-dependencies, which end-to-end tests use to reach across the
# stack, are not.
#
# First its project's: a crate may depend on crates of its own project and of the projects its
# project's depends_on names (project() in projects/monorepo/buck/project.bzl,
# projects/monorepo/guides/projects.md). Then, within the project, its family's, when the project
# gives rust_layers: a dict of
#
# - families: the crate families; a crate's family is the one its name equals or starts with
#   followed by "-", and a crate in none fails;
# - layers: what each family's crates may depend on, in any project, a crate whose name is an
#   entry or starts with it followed by "-"; a family not named may depend on anything;
# - extras: crates that may depend on more than their family, by name;
# - deny: crates that may depend on less than their family, by name;
# - deny_reaching: crates that may come to depend on less than their family at any depth, by name.
#   Each first-party crate one depends on is itself denied reaching as much, or is of a family
#   whose layer leads to none of it, so checking each crate's own dependencies checks all under
#   them;
# - users: crates only some may depend on, by name: the families and crates that may;
# - exempt_suffixes: endings of the names of crates not checked;
# - spellings: crates others depend on under one name only, each
#   {"crate", "name", "outside", "why"}: outside family `outside`, `crate` is depended on as
#   `name` and never by its own name, nor beside a crate called `name`;
# - why: the guide the failures point at.

load("@root//projects/monorepo/buck:project.bzl", "project_of", "project_settings")

def _matches(name, entry):
    return name == entry or name.startswith(entry + "-")

# A first-party crate's (project, name) from its label, //projects/PROJECT/...DIRECTORY:target,
# the crate being named by its directory, or None for a third-party one.
def _first_party(dep):
    project = project_of(dep)
    if project == None:
        return None
    return (project, dep.split(":")[0].split("/")[-1])

# Every first-party crate `crate` depends on, by name, to its project.
def _workspace_deps(crate):
    deps = {}
    for entry in crate["platforms"].values():
        named = entry.get("named_deps", {}).values()
        for dep in entry["deps"] + list(named) + [dep for bin in entry["binaries"].values() for dep in bin]:
            found = _first_party(dep)
            if found:
                deps[found[1]] = found[0]
    return deps

def _check_spellings(crate, layers):
    name = crate["name"]
    for spelling in layers.get("spellings", []):
        if _matches(name, spelling["outside"]):
            continue
        for entry in crate["platforms"].values():
            plain = [_first_party(dep)[1] for dep in entry["deps"] + entry["test_deps"] if _first_party(dep)]
            # The library's renames and the tests' alike: a test naming the crate otherwise would
            # spell its items a second way.
            named = entry.get("named_deps", {}) | entry.get("test_named_deps", {})
            aliases = [alias for alias, dep in named.items() if _first_party(dep) and _first_party(dep)[1] == spelling["crate"]]
            if spelling["crate"] in plain:
                fail(
                    '{} depends on {} by its own name; depend on it as `{} = {{ path = "...", package = "{}" }}`, so its items are spelled as everywhere else ({})'.format(
                        name,
                        spelling["crate"],
                        spelling["name"],
                        spelling["crate"],
                        spelling["why"],
                    )
                )
            if any([alias != spelling["name"] for alias in aliases]):
                fail("{} names {} something other than `{}` ({})".format(name, spelling["crate"], spelling["name"], spelling["why"]))
            if aliases and spelling["name"] in plain:
                fail("{} depends on both {} and {}; depend on one ({})".format(name, spelling["name"], spelling["crate"], spelling["why"]))

def _any_matches(name, entries):
    return any([_matches(name, entry) for entry in entries])

# Whether a crate that may depend on `entry` may depend on one of `denied`, `family`'s crates being
# the ones that may.
def _names_denied(entry, family, denied, users):
    for denies in denied:
        if _matches(entry, denies):
            return True
        if _matches(denies, entry) and (denies not in users or any([_matches(user, family) for user in users[denies]])):
            return True
    return False

# Whether the crate `name` can come to depend on none of `denied`, at any depth: it is denied
# reaching as much itself, or its family's layer, extras included, and those of the families that
# names lead to none.
def _reaches_none(name, denied, layers):
    own = layers.get("deny_reaching", {}).get(name, [])
    if not [entry for entry in denied if entry not in own]:
        return True
    allows = layers["layers"]
    reached = {family: True for family in layers["families"] if _matches(name, family)}

    # As many rounds as there are families reach every one there is to reach.
    for _ in layers["families"]:
        for family in list(reached):
            if family not in allows:
                return False
            named = allows[family] + [
                entry
                for crate, entries in layers.get("extras", {}).items()
                if _matches(crate, family)
                for entry in entries
            ]
            for entry in named:
                if _names_denied(entry, family, denied, layers.get("users", {})):
                    return False
                for other in layers["families"]:
                    if _matches(entry, other):
                        reached[other] = True
    return True

def check_layers(crate):
    name = crate["name"]
    settings = project_settings()
    project = project_of(crate["package"])
    deps = _workspace_deps(crate)
    for dep, dep_project in deps.items():
        if dep_project != project and dep_project not in settings["depends_on"]:
            fail(
                "{name}, in project {project}, depends on {dep}, in project {dep_project}, which {project} may not depend on: its project() names only {allowed} (projects/{project}/PACKAGE, projects/monorepo/guides/projects.md).".format(
                    name = name,
                    allowed = ", ".join(settings["depends_on"]) or "no other project",
                    dep = dep,
                    dep_project = dep_project,
                    project = project,
                ),
            )
    layers = settings["rust_layers"]
    if layers == None:
        return
    family = None
    for entry in layers["families"]:
        if _matches(name, entry):
            family = entry
    if family == None:
        fail(
            "{} is in no crate family; name it with one of {} ({}), or add its family to rust_layers in projects/{}/PACKAGE".format(
                name,
                ", ".join(layers["families"]),
                layers["why"],
                project,
            )
        )
    _check_spellings(crate, layers)
    if family not in layers["layers"] or any([name.endswith(suffix) for suffix in layers.get("exempt_suffixes", [])]):
        return
    allowed = layers["layers"][family] + layers.get("extras", {}).get(name, [])
    far = layers.get("deny_reaching", {}).get(name, [])
    denied = layers.get("deny", {}).get(name, []) + far
    for dep in deps.keys():
        users = layers.get("users", {}).get(dep)
        if users != None and not _any_matches(name, users):
            fail(
                "{} depends on {}, which only {} may ({}).".format(name, dep, ", ".join([entry + "-*" for entry in users]), layers["why"]),
            )
        if any([_matches(dep, entry) for entry in denied]) or not any([_matches(dep, entry) for entry in allowed]):
            fail(
                (
                    "{name} depends on {dep}, which its layer may not: a {family} crate may depend only on {allowed}{denied} "
                    + "(rust_layers in projects/{project}/PACKAGE, {why}). Move what {name} needs from {dep} into a crate it may use, "
                    + "move {name} into a family that may use {dep} by renaming it, or make {dep} a dev-dependency if only tests need it."
                ).format(
                    name = name,
                    allowed = ", ".join([entry + "-*" for entry in allowed]) or "nothing first-party",
                    denied = "".join([", and not on " + entry + "-*" for entry in denied]),
                    dep = dep,
                    family = family,
                    project = project,
                    why = layers["why"],
                ),
            )
        if far and not _reaches_none(dep, far, layers):
            fail(
                "{name} depends on {dep}, through which it may come to depend on what it is denied: {denied} (rust_layers in projects/{project}/PACKAGE, {why}). Deny {dep} reaching as much in `deny_reaching`, or have {name} do without it.".format(
                    name = name,
                    denied = ", ".join([entry + "-*" for entry in far]),
                    dep = dep,
                    project = project,
                    why = layers["why"],
                ),
            )
