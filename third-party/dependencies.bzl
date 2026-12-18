# The one way a BUCK file downloads something third-party. What is downloaded
# is declared in third-party/dependencies.json (the direct dependencies, by
# hand) and pinned in third-party/dependencies.lock.json (each file's URL,
# SHA-256 and size, written by ./scripts/deps); crates, the sysroots' Ubuntu
# packages and PDFium's repositories are pinned in lists of their own, which
# their generators write. Every file we may redistribute is served from our CDN
# by its SHA-256, which `./scripts/deps` uploads it to; the rest from upstream
# (projects/monorepo/guides/dependencies.md).

load("@root//projects/monorepo/buck/tools:defs.bzl", "configured_once")
load(":dependencies.json", _manifest = "value")
load(":dependencies.lock.json", _lock = "value")

# Where a hosted file is served from, as CDN + its SHA-256.
CDN = "https://be-deps.b-cdn.net/"

_ARCHIVE_TYPES = [
    (".tar.gz", "tar.gz"),
    (".tgz", "tar.gz"),
    (".crate", "tar.gz"),
    (".tar.xz", "tar.xz"),
    (".tar.zst", "tar.zst"),
    (".tar.bz2", "tar.bz2"),
    (".zip", "zip"),
    (".tar", "tar"),
]

def mirrored(sha256):
    """The CDN's URL for a hosted file."""
    return CDN + sha256

def archive_type(url):
    """http_archive's type for a file upstream serves at `url`, which the CDN's URL, a bare hash, cannot tell it."""
    for suffix, kind in _ARCHIVE_TYPES:
        if url.endswith(suffix):
            return kind
    fail("{} names no archive type http_archive knows; pass type".format(url))

def dependency(name, file = ""):
    """A file of a dependency: its version, sha256, size_bytes, url (where buck2 downloads it) and upstream."""
    if name not in _manifest:
        fail("third-party/dependencies.json declares no {}".format(name))
    declared = _manifest[name]
    files = _lock.get(name, {}).get("files", {})
    if file not in files:
        fail("third-party/dependencies.lock.json pins no {} of {}: run ./scripts/deps lock".format(repr(file), name))
    pinned = files[file]
    return struct(
        version = declared.get("version", ""),
        sha256 = pinned["sha256"],
        size_bytes = pinned["size"],
        url = mirrored(pinned["sha256"]) if declared.get("hosted", True) else pinned["url"],
        upstream = pinned["url"],
    )

def dependency_version(name):
    return _manifest[name].get("version", "")

def dependency_files(name):
    """The files a dependency declares, by the keys `dependency` takes."""
    return _manifest[name].get("files", [""])

def _download(rule, name, once, **kwargs):
    if once:
        configured_once(rule, name, **kwargs)
    else:
        rule(name = name, **kwargs)

def dependency_archive(name, dependency_name, file = "", once = False, **kwargs):
    """An http_archive of a file of a dependency; with `once`, configured once (projects/monorepo/buck/tools/defs.bzl)."""
    pinned = dependency(dependency_name, file)
    if "type" not in kwargs:
        kwargs["type"] = archive_type(pinned.upstream or "")
    _download(native.http_archive, name, once, sha256 = pinned.sha256, size_bytes = pinned.size_bytes, urls = [pinned.url], **kwargs)

def dependency_file(name, dependency_name, file = "", once = False, **kwargs):
    """An http_file of a file of a dependency; with `once`, configured once (projects/monorepo/buck/tools/defs.bzl)."""
    pinned = dependency(dependency_name, file)
    _download(native.http_file, name, once, sha256 = pinned.sha256, size_bytes = pinned.size_bytes, urls = [pinned.url], **kwargs)
