use be_block::display_settings::ThemeKind;
use be_block_content::be_block_model::Change;

use super::*;

/// A damaged setting reads as its default, so to put it there changes nothing that is read: it is
/// sent nonetheless, once, and the block is whole.
#[test]
fn a_damaged_setting_put_back_to_its_default_is_written() {
    let scale = |value| DisplaySettings::SCALE_PERCENT.set(ObjectId::ROOT, &value);
    let theme = DisplaySettings::THEME.set(ObjectId::ROOT, &Some(ThemeKind::default()));
    let (Change::Set { object, field, .. }, Change::Set { value, .. }) = (scale(None), theme)
    else {
        panic!("a setting is set");
    };
    let mut damaged = Document::new(&DisplaySettings::default());
    damaged.apply(
        &Change::Set {
            object,
            field,
            value,
        }
        .into(),
    );
    assert!(damaged.misread().is_some());

    let default = DisplaySettings::default();
    let mut outbox = Outbox::default();
    outbox.overlay(4, damaged.clone());
    outbox.queue(LayerWrite::editing(&default, scale(None).into(), true));
    let sent = outbox.send(4);
    assert_eq!(sent, [Edit::from(scale(None))]);
    let mut written = damaged.clone();
    written.apply(&sent[0]);
    assert_eq!(written, Document::new(&default));
    let (_, again) = outbox.overlay(5, damaged);
    assert_eq!(again, sent, "a later revision without it is sent it again");
    assert_eq!(outbox.overlay(6, written.clone()), (written, Vec::new()));
}
