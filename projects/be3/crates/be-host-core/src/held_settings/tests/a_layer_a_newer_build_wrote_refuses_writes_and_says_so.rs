use std::{cell::RefCell, rc::Rc};

use super::*;

/// A document whose root holds nothing but field 100, which holds nothing and must be understood.
const NEWER: [u8; 5] = [0x18, 3, 0x00, 0x91, 0x03];

/// A layer's block as an older build reads it: loaded once `content` is there, raised to a new
/// revision by whatever is sent to it.
#[derive(Clone, Default)]
struct Locked {
    content: Rc<RefCell<Option<be_host_stack::Content>>>,
    sent: Rc<RefCell<usize>>,
}

impl LayerBlocks for Locked {
    fn hold(&mut self, _: Uuid, _: Uuid) {}

    fn content(&self, _: Uuid) -> Option<be_host_stack::Content> {
        self.content.borrow().clone()
    }

    fn operate(&mut self, _: Uuid, _: Vec<u8>) {
        *self.sent.borrow_mut() += 1;
        if let Some(content) = &mut *self.content.borrow_mut() {
            content.revision += 1;
        }
    }
}

/// Settings a newer build changed in a way this one can't read take no write: none is sent, now or
/// again, the settings show as they were, and the person is told at each try, though not of what the
/// host itself keeps.
#[test]
fn a_layer_a_newer_build_wrote_refuses_writes_and_says_so() {
    let (block, blocks) = (Uuid::new_v4(), Locked::default());
    let mut held = HeldSettings::<DisplaySettings>::over(blocks.clone());
    held.set_layers(Layers {
        every_device: Some(block),
        this_device: None,
    });
    let changed = be_host_stack::Changes {
        blocks: [block].into_iter().collect(),
        ..be_host_stack::Changes::default()
    };
    let told = || {
        let told: Vec<_> = be_host_base::notices::shown()
            .into_iter()
            .filter(|notice| notice.message.contains("newer version"))
            .collect();
        for notice in &told {
            be_host_base::notices::dismiss(notice.id);
        }
        told.len()
    };
    let write = |held: &mut HeldSettings<DisplaySettings>| {
        held.write(SettingsLayer::EveryDevice, |own| {
            own.set_mode(MONITOR, Some(SLOW))
        });
    };

    // Written before the block is read.
    write(&mut held);
    held.sync();
    assert_eq!(told(), 0);
    *blocks.content.borrow_mut() = Some(be_host_stack::Content::new(
        DisplaySettings::CONTENT_TYPE,
        NEWER.to_vec(),
    ));
    let tries = |held: &mut HeldSettings<DisplaySettings>| {
        for _ in 0..3 {
            held.heard(&changed);
            held.sync();
        }
        assert_eq!(told(), 1);
        assert_eq!(
            held.read().map(LayerContents::layered),
            Some(DisplaySettings::default())
        );
    };
    tries(&mut held);

    write(&mut held);
    tries(&mut held);
    held.keep(SettingsLayer::EveryDevice, |own| {
        own.set_mode(MONITOR, Some(SLOW))
    });
    assert_eq!(told(), 0);
    assert_eq!(*blocks.sent.borrow(), 0);
}
