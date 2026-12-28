use be_block::DisplaySettings;
use be_block::display_settings::DisplayMode;

use be_block_content::Root;

use super::*;

mod a_damaged_setting_put_back_to_its_default_is_written;
mod a_layer_a_newer_build_wrote_refuses_writes_and_says_so;
mod a_layer_block_a_notice_names_is_read_again;
mod a_layer_block_that_does_not_decode_is_said_once_and_read_again;
mod a_local_setting_edited_across_a_stack_restart_is_written;
mod a_written_mode_keeps_the_rotation_of_the_layer_under_it;
mod an_edit_sent_again_keeps_a_rotation_written_over_it;
mod edits_written_to_the_block_cover_its_content_until_it_holds_them;

const MONITOR: &str = "DEL|U2723QE|1234";
const SLOW: DisplayMode = DisplayMode {
    width: 2560,
    height: 1440,
    refresh_millihertz: 59_951,
};
const FAST: DisplayMode = DisplayMode {
    width: 2560,
    height: 1440,
    refresh_millihertz: 143_998,
};

fn showing(mode: DisplayMode) -> DisplaySettings {
    let mut document = Document::new(&DisplaySettings::default());
    document.apply(&DisplaySettings::default().set_mode(MONITOR, Some(mode)));
    document.root()
}

/// Writes the slow mode over `base`, as the host writes a mode to a layer holding `base`.
fn slow_mode(base: &DisplaySettings) -> LayerWrite<DisplaySettings> {
    LayerWrite::editing(base, base.set_mode(MONITOR, Some(SLOW)), true)
}
