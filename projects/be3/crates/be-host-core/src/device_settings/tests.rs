use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use be_block_content::be_block_model::{Document, Edit};
use be_block_content::{BlockContent, Layered, Layers, LiveEdit, Root};
use uuid::Uuid;

use super::*;
use crate::held_settings::LayerBlocks;

mod a_change_to_the_displays_is_written_to_the_layers_it_is_kept_in;
mod a_fallback_waits_for_a_layer_of_the_devices_own;
mod each_display_is_configured_at_the_scale_chosen_for_it;
mod no_settings_are_the_sessions_defaults;
mod the_arrangement_main_display_and_uses_reach_the_platform;

const LAPTOP: &str = "BOE|NE135A1M-NY1|0";
const MONITOR: &str = "DEL|U2723QE|1234";
const PROJECTOR: &str = "HDMI-A-1";

/// Blocks a test holds, which keep what is written to them.
#[derive(Clone, Default)]
struct Blocks(Rc<RefCell<HashMap<Uuid, DisplaySettings>>>);

impl LayerBlocks for Blocks {
    fn hold(&mut self, _: Uuid, _: Uuid) {}

    fn content(&self, block: Uuid) -> Option<be_host_stack::Content> {
        let settings = self.0.borrow().get(&block)?.clone();
        Some(be_host_stack::Content::new(
            DisplaySettings::CONTENT_TYPE,
            Document::new(&settings).encode(),
        ))
    }

    fn operate(&mut self, block: Uuid, operation: Vec<u8>) {
        let mut blocks = self.0.borrow_mut();
        let mut document = Document::new(&blocks[&block]);
        document.apply(
            &Document::<DisplaySettings>::decode_operation(&operation).expect("an operation"),
        );
        blocks.insert(block, document.root());
    }
}

/// `settings` with the edit `edit` makes of them.
fn edited(
    settings: DisplaySettings,
    edit: impl FnOnce(&DisplaySettings) -> Edit,
) -> DisplaySettings {
    let mut document = Document::new(&settings);
    document.apply(&edit(&settings));
    document.root()
}
