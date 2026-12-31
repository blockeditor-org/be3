load("@root//projects/monorepo/buck/rust:defs.bzl", "package_crate")
load("@root//projects/monorepo/buck/rust:members.bzl", "members")

# Every app's package, which is every workspace crate named be-app-*: what
# the host stages as its apps.
def app_packages():
    return sorted([package for package in members if package_crate(package).startswith("be-app-")])

# Every game's package, which is every workspace crate named tabletop-rules-*:
# what the games app stages as its data.
def game_packages():
    return sorted([package for package in members if package_crate(package).startswith("tabletop-rules-")])
