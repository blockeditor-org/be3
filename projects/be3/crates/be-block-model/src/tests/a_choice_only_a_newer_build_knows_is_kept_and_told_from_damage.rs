use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Theme {
    #[default]
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerTheme {
    #[default]
    Light,
    Dim,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Look {
    theme: Option<Theme>,
    scale: u32,
    #[schema(unknown)]
    misread: Option<Misread>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerLook {
    theme: Option<NewerTheme>,
    scale: u32,
}

#[test]
fn a_choice_only_a_newer_build_knows_is_kept_and_told_from_damage() {
    let newer = Document::new(&NewerLook {
        theme: Some(NewerTheme::Dim),
        scale: 2,
    });
    let mut older = Document::<Look>::from_bytes(&newer.to_bytes()).expect("the bytes decode");
    assert_eq!(older.root().theme, None);
    assert_eq!(older.root().scale, 2);
    assert_eq!(older.misread(), Some(Misread::Newer));
    assert_eq!(older.root().misread, Some(Misread::Newer));

    // What it cannot read stays through its edits.
    older.apply(&Look::SCALE.set(ObjectId::ROOT, &3).into());
    assert_eq!(older.to_bytes(), newer.to_bytes());
}
