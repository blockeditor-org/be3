use be_block_model::{BlockRef, Document, Map, Model};
use be_wasm_schema::Schema;

use super::*;
use crate::{DeviceClass, SettingsProfile, SettingsProfileContent};

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerClass {
    #[default]
    Desktop,
    Phone,
    Tablet,
    EpaperTablet,
    Watch,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerProfile {
    kinds: Map<Uuid, BlockRef>,
    class: Option<NewerClass>,
}

#[test]
fn a_kind_of_device_only_a_newer_build_knows_leaves_the_profile_open() {
    let newer = Document::new(&NewerProfile {
        class: Some(NewerClass::Watch),
        ..NewerProfile::default()
    });
    let mut profile =
        SettingsProfileContent::from_bytes(&newer.to_bytes()).expect("the bytes decode");
    assert_eq!(profile.misread(), None);
    let class = profile.root().class;
    assert!(matches!(class, Some(DeviceClass::Other(_))), "{class:?}");

    // Its other settings are still set here, beside the kind it keeps.
    let (kind, block) = (Uuid::from_u128(1), Uuid::from_u128(2));
    profile.apply(&SettingsProfile::set_kind(kind, block));
    let newer = Document::<NewerProfile>::from_bytes(&profile.to_bytes()).expect("it decodes");
    assert_eq!(newer.root().class, Some(NewerClass::Watch));
    assert_eq!(newer.root().kinds.get(&kind), Some(&BlockRef(block)));
}
