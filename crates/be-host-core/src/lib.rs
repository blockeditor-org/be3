//! The block stack as the person deals with it, apart from how a host shows it
//! (plans/host_as_platform_adapter.md, 5f): their accounts, organizations, keys and what they
//! share. It has no beui, wgpu or V8, so the block stack's instance links it as be-host does;
//! be-host's own UI and a root guest's `core-view` show it.

pub mod workspaces;

/// What a local account says when asked for contacts or a share link, which need a server.
pub const NO_SERVER: &str = "This account is kept on this device only, with no server, so it has no contacts and opens \
     no share links.";

/// An account to add, as the person filled in the form: on this device under a name, or at a
/// server, with the gateway token its address may need.
#[derive(Clone)]
pub struct AccountForm {
    pub remote: bool,
    pub remote_url: String,
    pub authorization: String,
    pub display_name: String,
}

/// Leaves out the authorization, so no log ever holds it.
impl std::fmt::Debug for AccountForm {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountForm")
            .field("remote", &self.remote)
            .field("remote_url", &self.remote_url)
            .field("authorization", &"..")
            .field("display_name", &self.display_name)
            .finish()
    }
}
