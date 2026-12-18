use std::path::PathBuf;

use uuid::Uuid;

use be_block::DisplaySettings;
use be_block::display_settings::DisplayMode;

use super::*;
use crate::display::{self, Screen};

mod a_display_mode_is_saved_only_once_it_is_kept;
mod a_mode_reverted_with_nothing_read_leaves_no_entry;
mod a_reverted_display_mode_is_never_saved;
mod a_theme_cycled_back_with_nothing_read_is_unset_again;
mod held_settings_apply_this_devices_layer_over_every_devices;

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
