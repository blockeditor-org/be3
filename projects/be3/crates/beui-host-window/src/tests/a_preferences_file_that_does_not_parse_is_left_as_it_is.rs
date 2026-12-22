use super::*;

/// What is chosen is saved to a file that reads, and to one there is none of yet, but a file that
/// does not parse is whoever wrote it's to mend: it stays as it is, and the choice holds for the
/// run.
#[test]
fn a_preferences_file_that_does_not_parse_is_left_as_it_is() {
    let folder = std::env::temp_dir().join(format!("beui-preferences-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder of its own");
    let path = folder.join("preferences.json");
    let shown = || {
        let context = Context::new(beui_host::native::SkrifaFonts::default());
        SavedPreferences::new(Chooses(Motion::Instant), path.clone()).update(
            &context,
            Rect::from_min_max(beui::Pos2::ZERO, beui::Pos2::ZERO),
        );
        context
            .preferences()
            .layers()
            .layer(PreferenceSource::Program)
            .motion
    };

    assert_eq!(shown(), Some(Motion::Instant));
    let saved = std::fs::read_to_string(&path).expect("what is chosen is saved");
    assert!(saved.contains("motion"), "{saved}");

    let torn = &saved[..saved.len() / 2];
    std::fs::write(&path, torn).expect("the file is written");
    assert_eq!(shown(), Some(Motion::Instant), "the choice holds");
    let left = std::fs::read_to_string(&path).expect("the file is there");
    assert_eq!(left, torn);

    std::fs::remove_dir_all(&folder).expect("the folder goes");
}
