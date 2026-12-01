use super::a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it::hold_a_tab_over_the_canvas;

/// As under the root: be-host's own compositor draws a live child placed with a frame of its own
/// (a workspace tab's editor) under the workspace, not over it as one taking the frame.
#[test]
fn a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it_in_the_hosts_own_ui() {
    hold_a_tab_over_the_canvas(
        true,
        "a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it_in_the_hosts_own_ui",
    );
}
