//! The organizations each saved account last listed (the refs database's cache), which the
//! block stack's state shows while no stack runs and opens offline, kept in the refs database.
//! Each server lists its own again, so a list that does not read goes, with a word in the log; the
//! stack says of the database itself that it does not open.

use std::collections::HashMap;

use be_block_protocol::Organization;
use be_host_stack::accounts::SavedAccount;
use uuid::Uuid;

/// The organizations each saved account last listed, by server address and account.
pub type Listed = HashMap<(String, Uuid), Vec<Organization>>;

/// The organizations each saved account last listed, for the screens shown while no stack runs
/// and for opening one offline.
pub struct WorkspaceCache {
    listed: Listed,
    /// The refs database that keeps them, if one is open.
    refs: Option<be_block_client::RefsDb>,
}

impl Default for WorkspaceCache {
    fn default() -> Self {
        Self {
            listed: Listed::new(),
            refs: None,
        }
    }
}

/// What `refs` lists for each of `accounts`.
pub fn read(refs: &be_block_client::RefsDb, accounts: &[SavedAccount]) -> Listed {
    accounts
        .iter()
        .map(|account| {
            let url = account.server.url();
            let listed = refs.workspaces(&url, account.id).unwrap_or_else(|error| {
                eprintln!("{url}'s kept list of organizations does not read: {error}");
                Vec::new()
            });
            ((url, account.id), listed)
        })
        .collect()
}

impl WorkspaceCache {
    /// Reads the refs database in `data_dir`.
    pub fn open(data_dir: &std::path::Path, accounts: &[SavedAccount]) -> Self {
        let refs = be_host_stack::refs_in(data_dir)
            .inspect_err(|error| eprintln!("no kept list of organizations reads: {error}"))
            .ok();
        Self {
            listed: refs
                .as_ref()
                .map(|refs| read(refs, accounts))
                .unwrap_or_default(),
            refs,
        }
    }

    pub fn workspaces(&self, url: &str, account: Uuid) -> Vec<Organization> {
        self.listed
            .get(&(url.to_owned(), account))
            .cloned()
            .unwrap_or_default()
    }

    pub fn set(&mut self, url: &str, account: Uuid, organizations: Vec<Organization>) {
        if let Some(refs) = &self.refs {
            if let Err(error) = refs.set_workspaces(url, account, &organizations) {
                eprintln!("{url}'s list of organizations was not kept: {error}");
            }
        }
        self.listed.insert((url.to_owned(), account), organizations);
    }
}
