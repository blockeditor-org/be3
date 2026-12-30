use super::*;

/// People keep links, and be3 doesn't: these words never change.
#[test]
fn a_link_made_before_still_reads() {
    let server = "https://notes.example.com";
    let code = "Z3SB99E3EK6AQ30A5XG11DEM9X6MTBD217MJDDQR";
    let parsed = InviteCode::parse(code).unwrap();
    for (word, made, read) in [
        (
            "invite",
            link(server, &parsed),
            InviteLink::parse as fn(&str) -> Option<InviteLink>,
        ),
        (
            "contact",
            contact_link(server, &parsed),
            InviteLink::parse_contact,
        ),
        (
            "share",
            share_link(server, &parsed),
            InviteLink::parse_share,
        ),
    ] {
        let kept = format!("{server}/#{word}/{code}");
        assert_eq!(made, kept);
        let read = read(&kept).expect("the link reads");
        assert_eq!(
            (read.server.as_deref(), read.code),
            (Some(server), parsed.clone())
        );
    }
}
