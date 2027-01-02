use super::*;

/// How many of the files are here shows while they are had, and what keeps them from it: no
/// connection, a failure, or files that can’t be had, each by its name: where the server lost them,
/// it goes on without.
#[test]
fn how_far_a_detach_is_shows_until_it_is_done() {
    let fetched = Fetched {
        files: 96,
        of: 254,
        bytes: 31_000_000,
    };
    let lacking = |name: Option<&str>, why| LackingRow {
        name: name.map(str::to_owned),
        why,
    };
    let rows = vec![
        lacking(Some("Scan 2019"), NotCarried::Damaged),
        lacking(Some("Drawing"), NotCarried::Newer),
        lacking(None, NotCarried::SetAside),
    ];
    for (name, detaching) in [
        ("looking", Detaching::Looking),
        ("offline", Detaching::Offline),
        ("fetching", Detaching::Fetching(fetched)),
        ("finishing", Detaching::Finishing),
        (
            "failed",
            Detaching::Failed("The server stopped answering.".to_owned()),
        ),
        ("lacking", Detaching::Lacking(rows)),
        (
            "lost",
            Detaching::Lacking(vec![lacking(Some("Scan 2019"), NotCarried::Lost)]),
        ),
    ] {
        let name = format!("how_far_a_detach_is_shows_until_it_is_done_{name}");
        painted_page(&name, detach_page(detaching, 1_000_000_000));
    }
}
