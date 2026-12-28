use super::*;

/// The on-screen keyboard takes the bottom of the screen, and the bar beside a text floats over the
/// text right above it, with the line typed at clear of the bar.
#[test]
fn on_a_phone_the_format_bar_floats_above_the_keyboard() {
    let mut host = HostTest::start(Options {
        epaper: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.become_a_phone("390x844");
    host.wait("Pane \"Text\"");
    host.pause(600);
    host.run(&["tap", "#text.surface"]);
    host.wait("#keyboard.close");
    let lines: Vec<String> = (1..=30).map(|line| format!("Line {line}")).collect();
    host.type_text(&lines.join("\n"));
    host.run(&["settle"]);
    let keyboard = host.place("#keyboard.close");
    let bold = host.place("#text.format.bold");
    let text = host.place("#text.surface");
    assert!(
        text.1 + text.3 <= bold.1 && bold.1 + bold.3 <= keyboard.1,
        "{bold:?} is between where the text rests, {text:?}, and {keyboard:?}"
    );
    host.snapshot("on_a_phone_the_format_bar_floats_above_the_keyboard");
    host.close();
}
