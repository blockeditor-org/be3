#[cfg(test)]
mod s2026_12_30;
#[cfg(test)]
mod s2026_12_31;

/// What opens one zipped server snapshot: the tokens, recovery phrases, link and invite codes and
/// keys the `freeze` example wrote into `sNAME.rs`. A new snapshot is listed in `SNAPSHOTS`.
#[derive(Debug)]
pub struct Snapshot {
    pub name: &'static str,
    pub organization: &'static str,
    pub personal: &'static str,
    pub owner_token: &'static str,
    pub owner_phrase: &'static str,
    pub editor_phrase: &'static str,
    pub friend_token: &'static str,
    pub friend_phrase: &'static str,
    pub agent_token: &'static str,
    pub agent_phrase: &'static str,
    pub link_code: &'static str,
    pub invite_code: &'static str,
    pub backup_key: &'static str,
    pub my_files: &'static str,
    pub team: &'static str,
    pub notes: &'static str,
    pub shopping: &'static str,
    pub program: &'static str,
    pub archive: &'static str,
    pub long: &'static str,
    pub picture: &'static str,
    pub file: &'static str,
    pub plan: &'static str,
    /// What prefixes the blocks in the editor's workspace may have, which the owner opened to all
    /// who see one of them.
    pub prefixes: &'static str,
    /// The address a device's refs database (`device/`) holds its rows of the server under.
    pub device_url: &'static str,
    /// The note the device changed where it had no connection, and the one it made there.
    pub away: &'static str,
    pub away_new: &'static str,
    /// The local account of `local/`, what makes its identity, and its workspace, folder and note.
    pub local_account: &'static str,
    pub local_organization: &'static str,
    pub local_phrase: &'static str,
    pub local_workspace: &'static str,
    pub local_folder: &'static str,
    pub local_note: &'static str,
    pub personal_files: &'static str,
    pub holiday: &'static str,
    pub holiday_note: &'static str,
    pub recipes: &'static str,
    /// The owner's note that the friend opened by a link and then took over.
    pub party: &'static str,
    /// The code of a link that shares `recipes` with every member.
    pub share_code: &'static str,
    /// None in a snapshot older than tables were frozen.
    pub tables: Option<Tables>,
    pub usage: Usage,
}

/// The tables (`tables.rs`), and what they name.
#[derive(Debug)]
pub struct Tables {
    pub folder: &'static str,
    pub people: &'static str,
    pub tasks: &'static str,
    pub page: &'static str,
    /// Those of `tables::VIEWS`, in that order.
    pub views: [&'static str; 4],
}

/// The storage accounting a snapshot holds, as the server counted it when the snapshot was taken.
#[derive(Debug)]
pub struct Usage {
    /// An invite code that made one account, its only one.
    pub used_invite: &'static str,
    /// An invite code that may still make one account.
    pub unused_invite: &'static str,
    pub agent_note: &'static str,
    /// What the friend made in the owner's shared Holiday folder, charged to the owner.
    pub friend_note: &'static str,
    /// What the friend pays for: its account's own block, not the note, in the owner's tree.
    pub friend_held: u64,
    pub owner_held: u64,
    pub owner_pending: u64,
    pub my_files_tree_size: u64,
    pub team_size: u64,
    pub team_tree_size: u64,
}

/// Each kept snapshot, with its zip.
#[cfg(test)]
pub const SNAPSHOTS: &[(&Snapshot, &[u8])] = &[
    (&s2026_12_30::SNAPSHOT, s2026_12_30::FILES),
    (&s2026_12_31::SNAPSHOT, s2026_12_31::FILES),
];
