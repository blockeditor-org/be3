use super::*;

/// A layer's block, of the right type, whose content does not decode.
struct Garbled;

impl LayerBlocks for Garbled {
    fn hold(&mut self, _: Uuid, _: Uuid) {}

    fn content(&self, _: Uuid) -> Option<be_host_stack::Content> {
        Some(be_host_stack::Content::new(
            DisplaySettings::CONTENT_TYPE,
            vec![1, 2, 3],
        ))
    }

    fn operate(&mut self, _: Uuid, _: Vec<u8>) {}
}

/// Settings whose layer block does not decode stay unread and are read again at the next
/// `sync`, and one notice says why, however often they are read.
#[test]
fn a_layer_block_that_does_not_decode_is_said_once_and_read_again() {
    let mut held = HeldSettings::<DisplaySettings>::over(Garbled);
    held.set_layers(Layers {
        every_device: None,
        this_device: Some(Uuid::new_v4()),
    });
    assert_eq!(held.sync(), None, "nothing is read");
    assert!(held.due, "the layers are read again at the next sync");
    assert_eq!(held.sync(), None);
    assert!(held.due);
    let said = be_host_base::notices::shown()
        .into_iter()
        .filter(|notice| notice.message.contains("stay unread"))
        .count();
    assert_eq!(said, 1, "one notice says why");
}
