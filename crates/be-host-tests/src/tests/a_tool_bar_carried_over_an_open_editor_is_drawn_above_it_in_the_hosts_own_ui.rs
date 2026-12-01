use super::a_tool_bar_carried_over_an_open_editor_is_drawn_above_it::carry_a_tool_bar_over_the_text;

/// As under the root: be-host's own compositor keeps a live tab's editor under the workspace's
/// pixels, so the bar the workspace draws after it lies over it.
#[test]
fn a_tool_bar_carried_over_an_open_editor_is_drawn_above_it_in_the_hosts_own_ui() {
    carry_a_tool_bar_over_the_text(
        true,
        "a_tool_bar_carried_over_an_open_editor_is_drawn_above_it_in_the_hosts_own_ui",
    );
}
