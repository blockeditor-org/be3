# A project's settings for the build's rules (projects/monorepo/guides/projects.md): what
# projects/PROJECT/PACKAGE says once with project(), which every package below it reads through
# project_settings(). A package value holds only data, so each setting is data too: labels as
# strings, and rules as dicts and lists the build's macros interpret.

_KEY = "monorepo.project"

# Declares the project the PACKAGE file's directory holds:
#
# - depends_on: the other projects whose crates its crates may depend on
#   (projects/monorepo/buck/rust/layers.bzl).
# - rust_fixer: the fixer (projects/monorepo/buck/dev/verify.bzl) of its Rust files, before
#   rustfmt; by default projects/monorepo/buck/rust:fix-rust, and a project with rules of its own
#   builds one on projects/monorepo/crates/be-tool-fix-rust's library.
# - rust_crate_files: files beside a crate's Cargo.toml its build reads at CARGO_MANIFEST_DIR
#   when the crate has them, which its fixer may rewrite too (rust/defs.bzl).
# - snapshot_compare: the binary that compares what a test that makes snapshots made with the
#   accepted ones (projects/monorepo/buck/dev/test.bzl); the accepted ones are in the
#   package's snapshots/.
# - rust_layers: which crate families may depend on which (layers.bzl's check_layers).
# - rust_manifest_sources: files a crate that depends on one of `deps` reads at its
#   CARGO_MANIFEST_DIR, a target to its path from the root, as
#   [{"deps": [LABEL, ...], "sources": {TARGET: PATH}}] (rust/defs.bzl).
def project(depends_on = [], rust_fixer = None, rust_crate_files = [], snapshot_compare = None, rust_layers = None, rust_manifest_sources = []):
    name = native.package_name().removeprefix("projects/")
    if "/" in name or not native.package_name().startswith("projects/"):
        fail("project() belongs in a project's own PACKAGE, projects/NAME/PACKAGE, not in {}".format(native.package_name()))
    native.write_package_value(
        _KEY,
        {
            "depends_on": depends_on,
            "name": name,
            "rust_crate_files": rust_crate_files,
            "rust_fixer": rust_fixer,
            "rust_layers": rust_layers,
            "rust_manifest_sources": rust_manifest_sources,
            "snapshot_compare": snapshot_compare,
        },
    )

# The settings of the project the current package is in, or the defaults outside any project
# (the root package, third-party/).
def project_settings():
    return native.read_package_value(_KEY) or {
        "depends_on": [],
        "name": None,
        "rust_crate_files": [],
        "rust_fixer": None,
        "rust_layers": None,
        "rust_manifest_sources": [],
        "snapshot_compare": None,
    }

# The project a package or a target's label is in: NAME of projects/NAME/..., or None.
def project_of(path):
    parts = path.removeprefix("root").removeprefix("//").split(":")[0].split("/")
    return parts[1] if len(parts) > 1 and parts[0] == "projects" else None
