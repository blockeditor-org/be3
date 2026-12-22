use std::collections::HashMap;

use be_block_content::BlockContent;

use super::*;

mod the_remapper_block_the_input_settings_name_is_read_and_read_again_as_it_changes;

/// Blocks a test holds: each one's content, if it is loaded.
#[derive(Default)]
struct Blocks(HashMap<Uuid, be_host_stack::Content>);

impl Blocks {
    /// Puts a remapper that runs `module` of `app` in `block`.
    fn remapper(&mut self, block: Uuid, app: &str, module: &str, config: &[u8]) {
        let mut document = Document::new(&InputRemapper::default());
        document.apply(&InputRemapper::set(app, module, Some(config.to_vec())));
        self.0.insert(
            block,
            be_host_stack::Content::new(InputRemapper::CONTENT_TYPE, document.encode()),
        );
    }
}

impl LayerBlocks for Blocks {
    fn hold(&mut self, _: Uuid, _: Uuid) {}

    fn content(&self, block: Uuid) -> Option<be_host_stack::Content> {
        self.0.get(&block).cloned()
    }

    fn operate(&mut self, _: Uuid, _: Vec<u8>) {}
}

/// What changed: `block`'s content.
fn changed(block: Uuid) -> be_host_stack::Changes {
    be_host_stack::Changes {
        blocks: [block].into_iter().collect(),
        ..Default::default()
    }
}

fn run(app: &str, module: &str, config: &[u8]) -> InputRemap {
    InputRemap {
        app: app.to_owned(),
        module: module.to_owned(),
        config: config.to_vec(),
    }
}
