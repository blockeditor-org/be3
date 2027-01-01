use super::*;

/// On a phone a page fills the screen: what scrolled past the bar is seen on beneath the status bar,
/// faded so that the clock is read over it, and what lies at the bottom beneath the gesture bar.
#[test]
fn on_a_phone_a_page_runs_on_to_the_screens_edges() {
    // Only what is drawn is kept as a picture.
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    // First, as its picture is one that a painting cannot hold.
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    let lines: Vec<String> = (1..=90)
        .map(|line| format!("Line {line} of a text that is as wide as the phone and more"))
        .collect();
    host.run(&["type", &lines.join("\n")]);
    for _ in 0..14 {
        add_to_my_files(&mut host, "Checklist");
    }
    add_to_my_files(&mut host, "Canvas");
    let (x, y, width, height) = host.place("#infinite-canvas.canvas");
    let at = |across: f32, down: f32| format!("{:.0},{:.0}", x + width * across, y + height * down);
    for (tool, from, to) in [
        ("Ellipse", (0.1, 0.2), (0.6, 0.7)),
        ("Diamond", (0.4, 0.3), (0.9, 0.8)),
    ] {
        host.click(&format!("#infinite-canvas.dock.tool.{tool}"));
        host.run(&["drag", &at(from.0, from.1), &at(to.0, to.1)]);
    }
    host.double_click(
        "#file-tree.files > TreeItem \"Line 1 of a text that is as wide as the phone and more\"",
    );
    host.wait("#text.surface");
    host.run(&["settle"]);
    host.restart_on_a_phone("#text.surface");
    host.run(&["settle"]);
    host.run(&["scroll", "#text.surface", "-1000"]);
    host.run(&["settle"]);
    host.snapshot("on_a_phone_a_text_runs_on_to_the_screens_edges");
    host.click("#dock.back");
    host.pause(600);
    goes_into(&mut host, "My files");
    host.run(&["settle"]);
    host.run(&["scroll", "200,500", "540"]);
    host.run(&["settle"]);
    host.snapshot("on_a_phone_the_files_run_on_to_the_screens_edges");
    let canvas = file_row(&mut host, "Canvas");
    host.click(&canvas);
    host.wait("Pane \"Canvas\"");
    host.pause(600);
    let (x, y, width, height) = host.place("#infinite-canvas.canvas");
    assert_eq!(
        (x, y, width, height),
        (0.0, 0.0, 390.0, 844.0),
        "all of the screen"
    );
    host.run(&["scroll", "#infinite-canvas.canvas", "240"]);
    host.run(&["settle"]);
    host.snapshot("on_a_phone_a_canvas_runs_on_to_the_screens_edges");
    host.close();
}
