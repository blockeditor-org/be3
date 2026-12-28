use super::*;
use be_sdk_beui::{Unreadable, Unwritten};

/// An account with two settings blocks, one of which opens and names no display settings. While the
/// other may open later it may name some, so none are made and the person is told; once it is gone
/// for good they are.
#[test]
fn a_setting_is_kept_beside_settings_gone_for_good_and_refused_beside_ones_that_may_open() {
    for (gone, kept) in [(false, false), (true, true)] {
        let listed = |id| BlockInfo::new(id, Settings::CONTENT_TYPE, BlockParent::Root);
        let settings = Uuid::new_v4();
        let mut lost = listed(Uuid::new_v4());
        match gone {
            true => lost.unreadable = Some(Unreadable::Gone),
            false => lost.out_of_reach = true,
        }
        let phone = Some(Vec2::new(390.0, 760.0));
        let empty = Canvas::with_entities(Vec::new());
        let mut editor = open_sized(&empty, false, &[lost, listed(settings)], phone);
        let store = editor.store();
        let profile = Uuid::new_v4();
        let mut names = SettingsContent::default();
        names.apply(&Settings::add_profile(editor.host().client_id(), profile));
        store.hold(Some(settings), names);
        store.hold(Some(profile), SettingsProfileContent::default());
        editor.run();

        let toggle = "infinite-canvas.dock.ignore-touch";
        editor.reveal(toggle);
        editor.click(toggle);
        editor.run();
        let root = editor
            .content::<SettingsProfileContent>(Some(profile))
            .root();
        let display = root.kind(DisplaySettings::CONTENT_TYPE);
        assert_eq!(display.is_some(), kept);
        let told = match kept {
            true => Vec::new(),
            false => vec![Unwritten::Unopened.to_string()],
        };
        assert_eq!(editor.take_reported_failures(), told);
        assert_eq!(
            editor.described_action("canvas.ignore-touch").checked,
            Some(kept),
            "it shows what is kept"
        );
    }
}
