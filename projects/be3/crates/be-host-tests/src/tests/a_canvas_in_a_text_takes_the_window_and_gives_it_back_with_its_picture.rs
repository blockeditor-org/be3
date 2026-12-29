use super::*;

/// A finger on a canvas within a text has it take the whole window, over the text, and one beside it
/// gives that back. The canvas draws each new size late (`present late`): until then its old picture
/// stays at the old place, so in every frame the text's words show and the canvas looks as it did.
#[test]
fn a_canvas_in_a_text_takes_the_window_and_gives_it_back_with_its_picture() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    host.become_a_phone("411x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.pause(600);
    let text = kind_of_block(&mut host, "Text");
    tap(&mut host, &text);
    host.pause(600);
    host.wait("MultilineTextInput focused");
    tap(&mut host, "MultilineTextInput");
    host.type_text("above\n");
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    let canvas = kind_of_block(&mut host, "Canvas");
    tap(&mut host, &canvas);
    host.pause(600);
    host.wait("Pane \"Canvas\"");
    host.run(&["settle"]);
    let (left, top, _, _) = host.place("MultilineTextInput");
    let card = host.place("Pane \"Canvas\"");
    let (x, y, width, height) = card;
    let words = (left, top, width / 2.0, y - top);
    let inside = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    let below = format!("{:.0},{:.0}", x + width / 2.0, y + height + 200.0);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    let before = Shot::of(&mut host, 411.0);
    let drawn = [words, card].map(|place| before.ink(place));
    assert!(drawn.iter().all(|drawn| *drawn > 0), "both show");
    let frame = |host: &mut HostTest, step: &[&str]| {
        host.run(&[&["--no-settle"], step].concat());
        let shot = Shot::of(host, 411.0);
        let shown = [words, card].map(|place| shot.ink(place));
        let remains = shown.iter().zip(&drawn);
        assert!(
            remains.into_iter().all(|(shown, drawn)| shown * 2 > *drawn),
            "{step:?}: {shown:?} of {drawn:?} pixels of the words and the canvas are drawn on"
        );
    };
    for at in [&inside, &below] {
        frame(&mut host, &["touch", "down", &format!("0={at}")]);
        frame(&mut host, &["state"]);
        frame(&mut host, &["state"]);
        frame(&mut host, &["touch", "up"]);
        for _ in 0..6 {
            frame(&mut host, &["state"]);
        }
        host.pause(600);
    }
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.close();
}
