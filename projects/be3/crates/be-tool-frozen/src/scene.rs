//! What the `freeze` example writes into a real server before it zips the data directory and a
//! backup into `src/snapshots/NAME.zip`: a company organization (My files with notes, a Team
//! workspace holding an image, a file and a note, shared with an agent, and a note the agent saved,
//! an administrator demoted so the escrow key rotated, a grant revoked so Team's scope key rotated,
//! a workspace of the editor's, whose settings of prefixes (empty, as they are not frozen) the owner,
//! as administrator, opened to everyone inside, a stranger banned from Team, an agent and a
//! person each made a member and removed, and a pending invitation), the personal organization (a
//! folder shared with a contact made by link, who added a note to it that is charged to the
//! folder's owner and that they shared with the editor by the folder's log, muted there and with a note in it offered to that contact, a note shared by a link, another
//! that the contact opened by a link and then took over, a
//! pending contact link, and that contact's change of recovery phrase), an object the owner uploaded that no block holds yet, and two
//! invite codes that each make one account, one already used, and the tables (`tables.rs`). Beside the server's is what a device of
//! the owner's keeps (its refs database and objects), which has work that waits to be sent: a note
//! made, one edited, named and moved, and entries in its log. Beside that is all a local account has,
//! which no server holds: a workspace with a folder in it, and there a note saved twice, named and
//! moved, with entries in its log. What is not in it is the endpoints of pushes, which a device registers
//! again, and what is there for a moment alone: codes and links of a sign-in, and the parts of a change of
//! recovery phrase.
//!
//! It holds only what is frozen (projects/be3/guides/frozen_formats.md): a block of another type may
//! change so that a snapshot's no longer reads, which would fail the test for what is allowed.
//!
//! Snapshots are taken, so these values are what old data looks like: changing one stops the
//! snapshots' test guarding that data. Add to the scene, with a `*_SINCE` snapshot name, rather
//! than edit it.

pub const ORGANIZATION: &str = "Frozen";

pub const AGENT_NOTE: &str = "Filed by the tracker agent.\n";
/// What the friend wrote into the owner's shared folder.
pub const FRIEND_NOTE: &str = "The train leaves at nine.\n";
/// What the owner uploaded and never published.
pub const PENDING_UPLOAD: &[u8] = b"an upload no block holds yet";
pub const REGISTERED_EMAIL: &str = "registered@example.com";
pub const REGISTERED_NAME: &str = "Registered";

pub const OWNER_EMAIL: &str = "owner@example.com";
pub const OWNER_NAME: &str = "Owner";

pub const EDITOR_EMAIL: &str = "editor@example.com";
pub const EDITOR_NAME: &str = "Editor";

pub const FRIEND_EMAIL: &str = "friend@example.com";
pub const FRIEND_NAME: &str = "Friend";

pub const INVITED_EMAIL: &str = "invited@example.com";

pub const AGENT_NAME: &str = "Tracker agent";
/// The agent the owner made and removed.
pub const LEFT_AGENT_NAME: &str = "Trial agent";

/// Whom the owner invited and then removed.
pub const FORMER_EMAIL: &str = "former@example.com";
pub const FORMER_NAME: &str = "Former";

pub const MY_FILES: &str = "My files";
pub const TEAM: &str = "Team";
pub const SHELF: &str = "Shelf";
pub const PREFIXES: &str = "Prefixes";
pub const PLAN: [&str; 2] = [
    "Plan, as the editor saw it\n",
    "Plan, after the editor left\n",
];
/// What the owner said in the shopping list's log, as `DEVICE_APP`.
pub const SHOPPING_LOG: &str = "Bought the eggs";
pub const HOLIDAY: &str = "Holiday";
pub const HOLIDAY_NOTE: &str = "Tickets are in the drawer.\n";
pub const PARTY: &str = "Bring a cake.\n";
pub const RECIPES: &str = "Pancakes: flour, eggs, milk.\n";

/// What the owner's device wrote into a note of Team, before and after it lost its connection.
pub const AWAY: [&str; 2] = ["Packed\n", "Packed\nand on the train\n"];
/// What it named that note, where it had no connection.
pub const AWAY_NAME: &str = "On the way";
/// What it said in that note's log there, in order.
pub const AWAY_LOG: [&str; 2] = ["Leaving", "Arrived"];
/// The app that said it.
pub const DEVICE_APP: &str = "test.app";
/// Where a device's refs database and objects are in what it keeps.
pub const DEVICE_REFS: &str = "refs.sqlite3";
pub const DEVICE_OBJECTS: &str = "objects";
/// What it named a note it made there while that was empty, and what it wrote in it then.
pub const AWAY_NEW_NAME: &str = "New";
pub const AWAY_NEW: &str = "Written on the train\n";

/// The local account's workspace and the folder in it.
pub const LOCAL: &str = "On this device";
pub const LOCAL_FOLDER: &str = "Garden";
/// The note in that, at each save, its name and what is in its log.
pub const LOCAL_NOTE: [&str; 2] = ["Beans\n", "Beans\nand peas\n"];
pub const LOCAL_NAME: &str = "Beds";
pub const LOCAL_LOG: [&str; 2] = ["Sown", "Watered"];

pub const NOTES: &str = "Notes";
pub const ARCHIVE: &str = "Archive";

pub const SHOPPING: [&str; 3] = [
    "Shopping\n\n- eggs\n",
    "Shopping\n\n- eggs\n- flour\n",
    "Shopping\n\n- eggs\n- flour\n- milk, the oat kind ✓\n",
];

pub const PROGRAM: &str = "fn main() {\n\tprintln!(\"héllo, 世界\");\n}\n";

pub const PICTURE: &str = "sunset.png";
/// What the image's header holds as its blurred preview, which nothing here reads.
pub const THUMBHASH: [u8; 6] = [1, 2, 3, 0xfd, 0xfe, 0xff];
pub const FILE: &str = "plans.zip";

/// The bytes of the image (`seed` 1) and the file (2): no picture and no archive, as nothing
/// decodes them, and enough to be cut into chunks.
pub fn payload(seed: u32) -> Vec<u8> {
    let mut state = seed;
    (0..40_000)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            state.to_be_bytes()[0]
        })
        .collect()
}

pub fn long_text() -> String {
    (1..=200)
        .map(|line| format!("line {line}: a text long enough to be split into many chunks\n"))
        .collect()
}
