use super::*;

use crate::{DisplaySettings, SettingsProfileContent};

struct Read {
    settings: (Uuid, SettingsContent),
    profile: Option<(Uuid, SettingsProfileContent)>,
}

impl SettingsGraph for Read {
    fn roots(&self) -> Option<Vec<(Uuid, Uuid, Uuid)>> {
        Some(vec![(self.settings.0, Settings::CONTENT_TYPE, Uuid::nil())])
    }

    fn account(&self) -> Uuid {
        Uuid::nil()
    }

    fn settings(&self, block: Uuid) -> Option<Settings> {
        (block == self.settings.0).then(|| self.settings.1.root().clone())
    }

    fn unopened(&self, _: Uuid) -> Option<Unopened> {
        None
    }

    fn gone(&self, _: Uuid) -> bool {
        false
    }

    fn report(&self, message: &'static str) {
        panic!("nothing is gone: {message}");
    }

    fn settings_profile(&self, block: Uuid) -> Option<SettingsProfile> {
        let (profile, content) = self.profile.as_ref()?;
        (block == *profile).then(|| content.root().clone())
    }

    fn create(
        &self,
        _: Uuid,
        _: Uuid,
        _: be_lib_parts::WrittenContent,
        _: BlockParent,
        _: bool,
    ) -> Uuid {
        unreachable!("reading makes nothing")
    }

    fn edit_settings(&self, _: Uuid, _: Edit) {}

    fn edit_settings_profile(&self, _: Uuid, _: Edit) {}
}

/// The account's settings name the device's profile, which names its display settings: with both
/// read, whoever opens an editor on the device can say all three at once.
#[test]
fn the_blocks_settings_are_read_from_are_named_as_far_as_they_were_read() {
    let (here, elsewhere) = (Uuid::new_v4(), Uuid::new_v4());
    let (settings, profile, other, display) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    let mut held = SettingsContent::default();
    held.apply(&Settings::add_profile(here, profile));
    held.apply(&Settings::add_profile(elsewhere, other));
    let mut own = SettingsProfileContent::default();
    own.apply(&SettingsProfile::set_kind(
        DisplaySettings::CONTENT_TYPE,
        display,
    ));
    let mut graph = Read {
        settings: (settings, held),
        profile: None,
    };
    let known = vec![
        (settings, Settings::CONTENT_TYPE),
        (profile, SettingsProfile::CONTENT_TYPE),
    ];
    assert_eq!(
        read_from(&graph, here),
        known,
        "a profile not read yet names nothing"
    );

    graph.profile = Some((profile, own));
    let mut all = known;
    all.push((display, DisplaySettings::CONTENT_TYPE));
    assert_eq!(read_from(&graph, here), all, "and no other device's");
}
