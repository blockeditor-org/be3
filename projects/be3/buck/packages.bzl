load("@root//projects/monorepo/buck/rust:defs.bzl", "package_crate")
load("@root//projects/monorepo/buck/rust:members.bzl", "members")

def _apps():
    return sorted([package for package in members if package_crate(package).startswith("be-app-")])

# Every app's package, which is every workspace crate named be-app-* but the
# tests' own: what the host stages as its apps.
def app_packages():
    return [package for package in _apps() if not package.endswith("-testing")]

# The apps no host ships, be-app-*-testing, which be-host-tests stages for the
# tests that name them.
def testing_app_packages():
    return [package for package in _apps() if package.endswith("-testing")]

# Every game's package, which is every workspace crate named tabletop-rules-*:
# what the games app stages as its data.
def game_packages():
    return sorted([package for package in members if package_crate(package).startswith("tabletop-rules-")])
