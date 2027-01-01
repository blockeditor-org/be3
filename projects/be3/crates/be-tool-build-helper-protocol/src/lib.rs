//! The build helper's wire (projects/be3/guides/build_helper.md): the status it answers for the
//! build of a commit, and the manifest it publishes of one that succeeded. be-tool-build-helper
//! writes these, and be-tool-launcher and be-tool-replay read them.

use serde::{Deserialize, Serialize};

/// Whether `text` is a full lowercase commit SHA, the only way the helper takes a commit.
pub fn is_commit(text: &str) -> bool {
    text.len() == 40 && is_hex(text)
}

/// Whether `text` holds only the digits git writes a commit's SHA in.
pub fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Queued,
    Running,
    Succeeded,
    Failed,
}

/// What `/builds/COMMIT` answers with 200 of a build the helper knows. `POST` asks for the build
/// and answers at once. `GET ?from=N`, N being the `length` last answered, waits until there is
/// more of the log, the build has ended or half a minute is over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub state: State,
    /// How many builds are ahead of a queued one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<usize>,
    /// What a succeeded build published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<Manifest>,
    /// Why a build failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The log from byte N on, in whole lines while the build runs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub log: String,
    /// How long the log is, up to the end of `log`.
    #[serde(default)]
    pub length: u64,
}

/// What the helper answers in place of a [`Status`]: with 404 when it knows no such build, and
/// with 422 when it will not build the commit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A published build: be-host's APK, stored by content hash at [`file_url`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub sha256: String,
    pub size: u64,
}

/// The CDN the builds are published on.
pub const PUBLIC: &str = "https://be3-ci.b-cdn.net";

/// Where a storage zone, or the CDN in front of it, at `root` holds the manifest of the build of
/// `commit`.
pub fn manifest_url(root: &str, commit: &str) -> String {
    format!("{root}/builds/{commit}.json")
}

/// Where the zone or the CDN at `root` holds the file whose content hashes to `sha256`.
pub fn file_url(root: &str, sha256: &str) -> String {
    format!("{root}/files/{sha256}")
}

#[cfg(test)]
mod tests;
