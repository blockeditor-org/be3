use be_block::display_settings::Rotation;

use super::*;

#[test]
fn an_edit_sent_again_keeps_a_rotation_written_over_it() {
    let fast = showing(FAST);
    let mut outbox = Outbox::default();
    outbox.queue(slow_mode(&fast));
    // The block is read, which the writes are sent over.
    outbox.overlay(4, Document::new(&fast));
    outbox.send(4);

    let mut turned = Document::new(&fast);
    turned.apply(&fast.set_rotation(MONITOR, Some(Rotation::Clockwise180)));
    let (overlaid, resent) = outbox.overlay(5, turned.clone());
    let read = overlaid.root();
    assert_eq!(
        read.mode(MONITOR),
        Some(SLOW),
        "the kept mode is read on top"
    );
    assert_eq!(
        read.rotation(MONITOR),
        Rotation::Clockwise180,
        "the rotation written to the same screen after the mode was sent is read"
    );

    for edit in &resent {
        turned.apply(edit);
    }
    assert_eq!(
        turned.root(),
        read,
        "sending the mode again leaves the rotation in the block"
    );
    assert_eq!(
        outbox.overlay(6, turned),
        (overlaid, Vec::new()),
        "once the block holds both, it is read as it is"
    );
}
