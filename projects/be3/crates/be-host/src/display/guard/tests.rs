use super::*;
use be_lib_ui_types::{DisplayUse, Rotation};

mod a_change_no_one_answers_expires_once_the_time_to_answer_is_up;
mod a_change_to_a_monitor_that_is_not_connected_is_not_asked_about;
mod a_changed_mode_waits_to_be_kept;
mod a_kept_default_is_not_asked_about_again;
mod a_mode_kept_here_is_not_asked_about_on_the_next_start;
mod a_mode_no_one_answers_falls_back_on_this_device_alone;
mod a_monitor_whose_default_is_its_preferred_mode_is_not_asked_about;
mod a_synced_mode_is_asked_about_the_first_time_this_device_shows_it;
mod a_turned_screen_is_not_asked_about;
mod an_untried_fastest_default_falls_back_to_the_preferred_mode;
mod another_change_while_asking_asks_again_with_the_full_time;
mod changing_the_main_display_waits_to_be_kept;
mod reverting_a_change_leaves_monitors_that_are_not_connected_alone;
mod reverting_a_change_restores_the_mode_before_it;
mod reverting_a_display_turned_off_turns_it_back_on;
mod reverting_a_mode_set_elsewhere_says_it_fell_back;

const MONITOR: &str = "DEL|U2723QE|1234";

fn mode(width: u32, height: u32, refresh_millihertz: u32) -> DisplayMode {
    DisplayMode {
        width,
        height,
        refresh_millihertz,
    }
}

fn slow() -> DisplayMode {
    mode(2560, 1440, 59_951)
}

fn fast() -> DisplayMode {
    mode(2560, 1440, 143_998)
}

fn small() -> DisplayMode {
    mode(1920, 1080, 60_000)
}

fn gaming_monitor() -> Screen {
    Screen {
        id: MONITOR.to_owned(),
        modes: vec![fast(), slow(), small()],
        default: fast(),
        preferred: slow(),
    }
}

fn office_monitor() -> Screen {
    Screen {
        id: MONITOR.to_owned(),
        modes: vec![slow(), small()],
        default: slow(),
        preferred: slow(),
    }
}

fn saved(mode: Option<DisplayMode>) -> DisplayConfig {
    with(DisplayConfig::default(), MONITOR, |display| {
        display.mode = mode;
    })
}

/// `config` with the display `id` changed.
fn with(
    mut config: DisplayConfig,
    id: &str,
    change: impl FnOnce(&mut be_lib_ui_types::DisplaySetup),
) -> DisplayConfig {
    config.change(id, change);
    config
}

/// The change from `from` to `to`, none of its modes fallen back to.
fn change(from: &DisplayConfig, to: &DisplayConfig) -> Option<DisplayChange> {
    Some(DisplayChange {
        from: from.clone(),
        to: to.clone(),
        fallen_back: Vec::new(),
    })
}

fn showing(screen: Screen, config: DisplayConfig) -> Guard {
    let mut guard = Guard::default();
    guard.take(config);
    guard.set_screens(vec![screen]);
    guard
}
