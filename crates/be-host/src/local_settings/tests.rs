use std::path::PathBuf;

use be_block::DisplaySettings;
use be_block::display_settings::DisplayMode;

use super::*;
use crate::display::{self, Screen};

mod a_committed_mode_keeps_the_rotation_of_the_layer_under_it;
mod a_display_mode_is_saved_only_once_it_is_kept;
mod a_layer_block_a_notice_names_is_read_again;
mod a_local_setting_edited_across_a_stack_restart_is_written;
mod a_reverted_display_mode_is_never_saved;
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

struct Store {
    path: PathBuf,
    store: HostStateStore,
}

impl Store {
    fn open() -> Self {
        let path =
            std::env::temp_dir().join(format!("be-host-settings-{}.sqlite3", Uuid::new_v4()));
        let store = HostStateStore::open(&path).expect("the host state opens");
        Self { path, store }
    }

    fn saved(&self) -> Option<DisplaySettings> {
        let content = self.store.display_settings().expect("the store reads")?;
        Some(
            Document::<DisplaySettings>::decode(&content)
                .expect("the saved settings decode")
                .root(),
        )
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn connect_monitor() {
    display::set_screens(vec![Screen {
        id: MONITOR.to_owned(),
        modes: vec![FAST, SLOW],
        default: FAST,
        preferred: SLOW,
    }]);
}

fn showing(mode: DisplayMode) -> DisplaySettings {
    let mut document = Document::new(&DisplaySettings::default());
    document.apply(&DisplaySettings::default().set_mode(MONITOR, Some(mode)));
    document.root()
}

/// Writes the slow mode over `base`, as the host writes a mode to a layer holding `base`.
fn slow_mode(base: &DisplaySettings) -> LayerWrite<DisplaySettings> {
    LayerWrite::editing(base, &base.set_mode(MONITOR, Some(SLOW)))
}
