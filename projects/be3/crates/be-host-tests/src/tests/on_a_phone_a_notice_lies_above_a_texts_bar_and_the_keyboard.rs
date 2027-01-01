use super::*;

const NOTICE: &str = "#toast.9223372036854775808";

/// The notice lies just above the text's bar, which lies above what holds the bottom edge.
#[track_caller]
fn lies_above_the_bar(host: &mut HostTest) -> f32 {
    let (x, y, width, height) = host.place(NOTICE);
    let bold = host.place("#text.format.bold");
    assert!((x + width / 2.0 - 195.0).abs() < 1.0, "it is in the middle");
    let gap = bold.1 - (y + height);
    assert!(
        (0.0..40.0).contains(&gap),
        "it is {gap} above the bar's buttons"
    );
    y
}

/// The bar floats over the text's foot, and rises with the on-screen keyboard once the text is
/// tapped: the notice goes with it.
#[test]
fn on_a_phone_a_notice_lies_above_a_texts_bar_and_the_keyboard() {
    let mut host = HostTest::start(Options {
        epaper: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.run(&["click", "TreeItem \"Text\"", "right"]);
    host.click("MenuItem \"Rename\"");
    host.wait("TextInput \"Name\" value=\"Text\" focused");
    host.type_text("Bread");
    host.key("Enter");
    host.wait(NOTICE);
    host.become_a_phone("390x844");
    goes_into(&mut host, "My files");
    host.click("TreeItem \"Bread\"");
    host.wait("Pane \"Text\"");
    host.pause(600);
    host.run(&["settle"]);
    let low = lies_above_the_bar(&mut host);
    host.snapshot("on_a_phone_a_notice_lies_above_a_texts_bar");
    host.run(&["tap", "#text.surface"]);
    host.wait("#keyboard.close");
    host.pause(600);
    host.run(&["settle"]);
    let high = lies_above_the_bar(&mut host);
    assert!(high < low, "the keyboard lifts it from {low} to {high}");
    host.snapshot("on_a_phone_a_notice_lies_above_a_texts_bar_and_the_keyboard");
    host.close();
}
