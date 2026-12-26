use super::*;

const CARD: &str = "GenericContainer #infinite-canvas.entity.";

/// The instances of the root's running the checklist's editors, one entry an editor, as
/// `drive running` lists them.
fn checklists(host: &mut HostTest) -> Vec<String> {
    host.run(&["running"])
        .lines()
        .filter(|line| line.starts_with("be3.checklist "))
        .filter_map(|line| {
            line.rsplit_once(" in ")
                .map(|(_, instance)| instance.to_owned())
        })
        .collect()
}

/// Selects the card at `card` by its title bar, which is the canvas's, and deletes it.
fn delete_card(host: &mut HostTest, card: (f32, f32, f32, f32)) {
    let title = format!("{:.0},{:.0}", card.0 + card.2 / 2.0, card.1 + 25.0);
    host.run(&["click", &title]);
    host.run(&["settle"]);
    host.key("Delete");
    host.run(&["settle"]);
}

#[test]
fn be_root_keeps_an_apps_instance_while_any_of_its_places_shows_it() {
    // A checklist on a canvas, its card duplicated: the block is placed twice, and each place
    // runs an editor of its own in the one instance of the checklist's app the root's pool
    // holds. Deleting one card closes its editor and leaves the other running there; deleting
    // the last closes it, and the app with it.
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "1700x900"]);
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Checklist");
    host.wait("#checklist.add");
    let canvas = host.place("#infinite-canvas.canvas");
    let empty = format!("{:.0},{:.0}", canvas.0 + 20.0, canvas.1 + canvas.3 - 20.0);
    let card = host.place(CARD);
    host.click(&empty);
    host.key("ctrl+a");
    host.key("ctrl+d");
    host.run(&["settle"]);
    let title = (card.0 + card.2 / 2.0 + 24.0, card.1 + 24.0 + 25.0);
    let from = format!("{:.0},{:.0}", title.0, title.1);
    let to = format!("{:.0},{:.0}", title.0 + 470.0, title.1 + 40.0);
    host.run(&["drag", &from, &to]);
    host.run(&["settle"]);
    assert_eq!(host.count(CARD), 2, "the canvas holds two cards");
    let both = checklists(&mut host);
    assert_eq!(both.len(), 2, "each place runs an editor: {both:?}");
    assert_eq!(both[0], both[1], "in the one instance of the app: {both:?}");

    let second = cards(&mut host)
        .into_iter()
        .map(|(_, place)| place)
        .max_by(|left, right| left[0].total_cmp(&right[0]))
        .expect("the canvas holds the duplicate");
    delete_card(&mut host, (second[0], second[1], second[2], second[3]));
    assert_eq!(host.count(CARD), 1, "one card is left");
    let one = checklists(&mut host);
    assert_eq!(
        one,
        vec![both[0].clone()],
        "the place left keeps its editor, in the instance it ran in"
    );

    let card = host.place(CARD);
    delete_card(&mut host, card);
    host.gone(CARD);
    host.run(&["settle"]);
    assert!(
        checklists(&mut host).is_empty(),
        "with no place left, the editor closes, and the app with it"
    );
    host.close();
}
