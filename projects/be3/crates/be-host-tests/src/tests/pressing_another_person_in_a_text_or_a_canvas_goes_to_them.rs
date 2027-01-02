use super::*;

const PERSON: &str = "Button \"Go to the person in ";
const SHAPE: &str = "GenericContainer #infinite-canvas.entity.";

/// Someone in a text and a canvas, out of view of another there, who presses them on a phone.
#[test]
fn pressing_another_person_in_a_text_or_a_canvas_goes_to_them() {
    let server = server();
    let dev = server.account("Dev");
    let mut one = HostTest::device(&dev);
    let mut other = one.another_device();

    other.become_a_phone("390x800");

    add_to_my_files(&mut one, "Text");
    one.click("#text.surface");
    let lines: Vec<String> = (1..=80).map(|line| format!("Line {line}")).collect();
    one.type_text(&lines.join("\n"));
    one.key("ctrl+End");
    one.synced();
    other.synced();
    goes_into(&mut other, "My files");
    other.click("TreeItem \"Line 1\"");
    // The page slides in with its bar.
    other.wait("#dock.back");
    other.wait_still("#dock.back");
    other.pause(600);
    other.wait("Label value=\"Line 1\"");
    other.gone("Label value=\"Line 80\"");
    other.wait(PERSON);
    other.click(PERSON);
    other.wait("Label value=\"Line 80\"");
    other.gone("Label value=\"Line 2\"");
    other.run(&["settle"]);
    other.pause(600);
    other.snapshot("pressing_another_person_on_a_phone_goes_to_them_in_a_text");
    other.click("#dock.back");
    other.wait("#file-tree.search");
    other.wait_still("#file-tree.search");

    add_to_my_files(&mut one, "Canvas");
    one.wait("#infinite-canvas.canvas");
    let stage = one.place("#infinite-canvas.canvas");
    let at = |x: f32, y: f32| format!("{:.0},{:.0}", stage.0 + stage.2 * x, stage.1 + stage.3 * y);
    one.click("#infinite-canvas.dock.tool.Rectangle");
    one.run(&["drag", &at(0.3, 0.3), &at(0.45, 0.45)]);
    one.synced();
    other.synced();
    other.click("TreeItem \"Canvas\"");
    // The page slides in with its bar.
    other.wait("#dock.back");
    other.wait_still("#dock.back");
    other.pause(600);
    other.wait(SHAPE);
    let there = other.place("#infinite-canvas.canvas");
    let middle = format!(
        "{:.0},{:.0}",
        there.0 + there.2 / 2.0,
        there.1 + there.3 / 2.0
    );
    other.run(&["wheel", &middle, "60"]);
    other.gone(SHAPE);
    other.wait(PERSON);
    other.click(PERSON);
    other.wait(SHAPE);
    other.run(&["settle"]);
    other.snapshot("pressing_another_person_on_a_phone_goes_to_them_in_a_canvas");
    other.close();
    one.close();
}
