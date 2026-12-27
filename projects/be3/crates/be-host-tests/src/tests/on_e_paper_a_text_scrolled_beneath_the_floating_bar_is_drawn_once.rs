use super::*;

/// The bar is opaque, so a page scrolled beneath it changes nothing the panel shows there, and the
/// rest of the page is drawn once, as it lands.
#[test]
fn on_e_paper_a_text_scrolled_beneath_the_floating_bar_is_drawn_once() {
    let mut host = epaper(None);
    add_to_my_files(&mut host, "Text");
    host.run(&["resize", "390x800"]);
    host.wait("#dock.stack");
    host.run(&["tap", "#text.surface"]);
    let lines: Vec<String> = (1..=60).map(|line| format!("Line {line}")).collect();
    host.run(&["type", &lines.join("\n")]);
    host.run(&["settle"]);
    host.run(&["clock", "stop"]);
    for by in ["-300", "200"] {
        host.settles_at_once("the text scrolled", |host| {
            host.run(&["scroll", "#text.surface", by])
        });
    }
    host.close();
}
