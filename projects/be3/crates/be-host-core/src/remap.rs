//! The input remaps the device runs (be-lib-ui-types' `InputRemap`): the remapper block
//! the input settings name (be-block-input's `InputRemapper`), read as it changes, and what it
//! runs.

use be_block_content::be_block_model::Document;
use be_block_content::{BlockContent, Root};
use be_block_input::InputRemapper;
use be_lib_ui_types::InputRemap;
use uuid::Uuid;

use crate::held_settings::LayerBlocks;

#[derive(Default)]
pub struct Remap {
    /// The block the input settings named at the last step, none while they name none.
    block: Option<Uuid>,
    /// Whether the block is read again at the next step.
    due: bool,
    /// Whether the input settings, and the block they name, were read since they last changed.
    read: bool,
    run: Option<InputRemap>,
}

impl Remap {
    /// Whether the input settings and the block they name were read, so `run` is what to run.
    pub fn read(&self) -> bool {
        self.read
    }

    /// What the remapper block runs: none while the settings name none, or it names nothing.
    pub fn run(&self) -> Option<&InputRemap> {
        self.run.as_ref()
    }

    /// Takes in `chosen`, the remapper block the input settings name (none until they are read),
    /// and reads it from `blocks` where it changed (`changes`). Answers whether what it runs may
    /// have changed, or whether it was read has.
    pub fn step(
        &mut self,
        chosen: Option<Option<Uuid>>,
        changes: &be_host_stack::Changes,
        blocks: &mut dyn LayerBlocks,
    ) -> bool {
        let Some(chosen) = chosen else {
            return false;
        };
        let was_read = self.read;
        if chosen != self.block {
            // Another block: unread until it is, so the device keeps what it runs meanwhile.
            self.block = chosen;
            self.read = false;
            self.due = true;
        }
        let Some(block) = chosen else {
            self.read = true;
            return self.run.take().is_some() || !was_read;
        };
        if !std::mem::take(&mut self.due) && !changes.block(block) {
            return false;
        }
        blocks.hold(block, InputRemapper::CONTENT_TYPE);
        // One not loaded yet is read once it arrives, which the stack tells of.
        let Some(content) = blocks
            .content(block)
            .filter(|content| content.content_type == InputRemapper::CONTENT_TYPE)
        else {
            self.due = true;
            return was_read != self.read;
        };
        self.read = true;
        let run = Document::<InputRemapper>::decode(content.bytes())
            .ok()
            .and_then(|document| {
                let remapper = document.root();
                let (app, module, config) = remapper.runs()?;
                Some(InputRemap {
                    app: app.to_owned(),
                    module: module.to_owned(),
                    config: config.to_vec(),
                })
            });
        if let Some(run) = &run
            && !offers_remapper(&run.app)
        {
            be_host_base::notices::report(format!(
                "The input remaps name {}, which is not an app that remaps input here.",
                run.app
            ));
            self.run = None;
            return true;
        }
        self.run = run;
        true
    }
}

/// Whether `app` is staged here and edits remapper blocks: no other app's module is handed what
/// the person types.
fn offers_remapper(app: &str) -> bool {
    let remapper = *InputRemapper::CONTENT_TYPE.as_bytes();
    be_host_staged::discovery::manifests()
        .iter()
        .any(|manifest| {
            manifest.identity.id == app
                && manifest
                    .editors
                    .iter()
                    .any(|editor| editor.edits == be_sdk_api::Edits::Type(remapper))
        })
}

#[cfg(test)]
mod tests;
