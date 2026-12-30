use be_block_protocol::{MembershipChange, SessionState};

use super::*;

fn seats(state: &SessionState) -> Vec<(u64, u32)> {
    let participants = state.participants.iter();
    participants
        .map(|participant| (participant.client, participant.seat))
        .collect()
}

/// The numbers of the first three are as far apart as there are colours, so none could be told by
/// theirs.
#[test]
fn everyone_in_a_session_has_a_seat_of_their_own_until_they_leave() {
    let mut server = SessionState::default();
    let mut entries = Vec::new();
    let mut write = |client, change| {
        entries.extend(server.write(0, client, change));
        server.clone()
    };
    for client in [9, 1, 17] {
        write(client, joined(true, TAG));
    }
    let three = write(1, MembershipChange::Claimed);
    assert_eq!(seats(&three), [(9, 0), (1, 1), (17, 2)]);
    let left = write(9, MembershipChange::Left);
    assert_eq!(seats(&left), [(1, 1), (17, 2)], "the others keep theirs");
    write(17, joined(false, TAG));
    let four = write(25, joined(true, TAG));
    assert_eq!(seats(&four), [(1, 1), (17, 2), (25, 0)]);

    // Another hears them with the last first, and takes each only after the one before it.
    let mut other = SessionState::default();
    while other.index < four.index {
        for entry in entries.iter().rev() {
            other.apply(entry);
        }
    }
    assert_eq!(other, four);
    // One that came last was given the list, and hears again what led to it.
    let mut newcomer = four.clone();
    for entry in &entries {
        newcomer.apply(entry);
    }
    assert_eq!(newcomer, four);
}
