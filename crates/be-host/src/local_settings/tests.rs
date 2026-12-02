use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};

use be_block::DisplaySettings;
use be_block::display_settings::DisplayMode;

use super::*;
use crate::display::{self, Screen};

mod a_committed_mode_keeps_the_rotation_of_the_layer_under_it;
mod a_display_mode_is_saved_only_once_it_is_kept;
mod a_layer_block_a_notice_names_is_read_again;
mod a_local_setting_edited_across_a_stack_restart_is_written;
mod a_mode_reverted_with_nothing_read_leaves_no_entry;
mod a_reverted_display_mode_is_never_saved;
mod a_theme_cycled_back_with_nothing_read_is_unset_again;
mod an_edit_sent_again_keeps_a_rotation_written_over_it;
mod the_hosts_writes_reach_the_layers_blocks;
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

/// Layer blocks a test keeps: each block's content and revision, the operations sent to it
/// applied as the stack would, so a test sees what the host's writes did to its blocks.
#[derive(Clone, Default)]
struct Blocks(Rc<RefCell<HashMap<Uuid, (u64, DisplaySettings)>>>);

impl Blocks {
    fn with(blocks: impl IntoIterator<Item = (Uuid, DisplaySettings)>) -> Self {
        let held = blocks
            .into_iter()
            .map(|(block, content)| (block, (1, content)))
            .collect();
        Self(Rc::new(RefCell::new(held)))
    }

    /// What `block` holds.
    fn held(&self, block: Uuid) -> DisplaySettings {
        self.0.borrow()[&block].1.clone()
    }

    /// Its revision, which each operation sent to it moves on.
    fn revision(&self, block: Uuid) -> u64 {
        self.0.borrow()[&block].0
    }

    /// Applies `edit` to `block` as another device's write reaches it.
    fn edit(&self, block: Uuid, edit: &be_block_content::be_block_model::Edit) {
        let mut blocks = self.0.borrow_mut();
        let (revision, content) = blocks.get_mut(&block).expect("the block is kept");
        let mut document = Document::new(&*content);
        document.apply(edit);
        *content = document.root();
        *revision += 1;
    }
}

impl LayerBlocks for Blocks {
    fn hold(&mut self, _: Uuid, _: Uuid) {}

    fn content(&self, block: Uuid) -> Option<be_host_stack::Content> {
        let (revision, content) = self.0.borrow().get(&block)?.clone();
        let mut read = be_host_stack::Content::new(
            DisplaySettings::CONTENT_TYPE,
            Document::new(&content).encode(),
        );
        read.revision = revision;
        Some(read)
    }

    fn operate(&mut self, block: Uuid, operation: Vec<u8>) {
        let edit = Document::<DisplaySettings>::decode_operation(&operation)
            .expect("an operation of the block's type");
        self.edit(block, &edit);
    }
}
