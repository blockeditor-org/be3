use super::*;

/// What keeps the files from being added is told, with a way on or back: another account that has
/// some, too little room, edits refused before, no connection, a comparison that failed. Nothing left to add is one line.
#[test]
fn what_stops_an_attach_is_told() {
    let done = |rows: Vec<AttachedRow>, lacks| {
        let apart = Vec::new();
        Comparing::Done(Compared { rows, apart, lacks })
    };
    let another = vec![
        AttachedRow {
            there: Some(There::Of("Robin".to_owned())),
            ..row("Budget", Arrives::Another, 1, 0)
        },
        row("Garden", Arrives::Workspace, 214, 96_000_000),
    ];
    let garden = vec![row("Garden", Arrives::Workspace, 214, 96_000_000)];
    for (name, comparing) in [
        ("another_account", done(another, 0)),
        ("no_room", done(garden, 41_000_000)),
        ("nothing_left", done(Vec::new(), 0)),
        ("offline", Comparing::Offline),
        ("under_way", Comparing::UnderWay),
        (
            "failed",
            Comparing::Failed("The server stopped answering.".to_owned()),
        ),
    ] {
        let name = format!("what_stops_an_attach_is_told_{name}");
        let refused = usize::from(name.ends_with("offline"));
        painted_page(&name, attach_page(from_laptop(comparing), refused));
    }
}
