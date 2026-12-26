use super::{a_text_scrolled_just_before_the_window_closes_reopens_where_it_was::top_line, *};

/// The app is ended with no frame and no word after it is told that it is in the background: by
/// then its apps sent what they hold back, and the block stack holds it on the device.
#[test]
fn a_text_scrolled_just_before_a_phone_ends_the_app_in_the_background_reopens_where_it_was() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    let text = (1..=200).map(|line| format!("Line {line}\n"));
    host.run(&["clipboard", &text.collect::<String>()]);
    host.key("ctrl+v");
    host.pause(6000);
    let pasted = top_line(&mut host);
    host.run(&["scroll", "#text.surface", "-1000"]);
    let left = top_line(&mut host);
    assert!(left < pasted, "it scrolled: {pasted}, {left}");

    host.type_leave_and_end("");
    host.click("TreeItem \"Line 1\"");
    host.wait("#text.surface");
    host.gone("#editor.loading");
    host.run(&["settle"]);
    assert_eq!(top_line(&mut host), left);
    host.close();
}
