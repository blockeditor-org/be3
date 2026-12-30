use super::*;

#[test]
fn on_a_phone_an_editor_stacks_over_the_files_with_its_panes_gathered_below_its_stage() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Pan and Zoom");
    host.wait("#pan_zoom.card.0");
    host.gone("#editor.loading");
    host.become_a_phone("390x844");
    host.run(&["settle"]);
    host.wait("#dock.back");
    host.wait("#dock.compact");
    host.wait("#pan_zoom.focus.0");
    let stage = host.place("#pan_zoom.stage");
    let gathered = host.place("#dock.compact");
    assert!(
        stage.1 + stage.3 <= gathered.1 + 1.0 && gathered.2 > 380.0,
        "the editor's cards are gathered below its stage across the phone, {stage:?} {gathered:?}"
    );
    let world = pan_zoom_world(&mut host);
    assert!(
        world.0 >= stage.0 - 1.0 && world.0 + world.2 <= stage.0 + stage.2 + 1.0,
        "the editor keeps its cards fitted into its stage, {world:?} in {stage:?}"
    );
    let said = host.place("#workspace.lost");
    let clear = said.1 + said.3;
    let over = world.1 - clear;
    let under = stage.1 + stage.3 - (world.1 + world.3);
    assert!(
        stage.1 == 0.0 && clear > 0.0 && (over - under).abs() < 12.0,
        "in the middle of what the line over it leaves clear, {world:?} in {stage:?} under {said:?}"
    );
    host.snapshot(
        "on_a_phone_an_editor_stacks_over_the_files_with_its_panes_gathered_below_its_stage",
    );
    let mut before = world;
    for at in ["4,30", "195,3"] {
        host.run(&["scroll", at, "50"]);
        host.run(&["settle"]);
        let moved = pan_zoom_world(&mut host);
        assert!(
            (moved.1 - before.1).abs() > 10.0,
            "beside the bar and above it is the camera's too, at {at}, {before:?} {moved:?}"
        );
        before = moved;
    }
    host.close();
}
