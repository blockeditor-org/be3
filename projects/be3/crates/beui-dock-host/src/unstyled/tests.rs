use super::*;

mod a_hidden_window_places_no_tab_hands_the_focus_on_and_comes_back_when_shown;
mod a_panes_page_lies_along_the_edges_of_its_window_that_nothing_is_between;
mod a_snapped_window_fills_its_part_of_the_area_and_goes_back_where_it_was;
mod a_tab_a_joined_dock_stands_in_for_is_reported_where_its_window_is;
mod a_window_asked_to_a_place_goes_there_and_is_reported_there;
mod a_window_belongs_to_the_area_it_overlaps_most_and_moves_to_the_next_keeping_its_place;
mod only_the_focused_pane_of_several_has_the_accent_line;
mod showing_the_desktop_hides_every_window_and_a_second_press_brings_them_back;
mod the_window_actions_act_on_the_focused_window_until_the_shell_disables_them;

/// Displays numbered from 0, of these screens.
fn displays<const N: usize>(screens: [Rect; N]) -> Vec<DockDisplay> {
    let screens = (0..).zip(screens);
    let displays = screens.map(|(display, screen)| DockDisplay {
        display,
        name: format!("display {display}"),
        screen,
    });
    displays.collect()
}

fn is_hidden(layout: &DockHostLayout, tab: TabId) -> bool {
    layout.state().with(|state| {
        let place = state.find(tab).expect("the tab is in the dock");
        state.is_hidden(place.surface)
    })
}
