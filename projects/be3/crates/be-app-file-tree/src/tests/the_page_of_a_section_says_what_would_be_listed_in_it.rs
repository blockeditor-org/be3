use be_sdk_beui::Preferences;
use be_sdk_beui::beui::styled::ThemeKind;

use super::*;

#[test]
fn the_page_of_a_section_says_what_would_be_listed_in_it() {
    for (section, named, says) in [
        (FilesSection::Unfiled, "unfiled", "Nothing unfiled"),
        (
            FilesSection::Shared,
            "shared",
            "Nothing has been shared with you",
        ),
        (FilesSection::Deleted, "deleted", "Nothing deleted"),
    ] {
        for (phone, theme, place) in [
            (false, ThemeKind::Dark, "wide"),
            (true, ThemeKind::Light, "on_a_light_phone"),
            (true, ThemeKind::EPaper, "on_e_paper"),
        ] {
            let mut page = section_page(section, Vec::new(), phone);
            page.test.set_preferences(Preferences {
                theme,
                ..Preferences::default()
            });
            page.settle();
            assert!(page.test.shown("file-tree.empty"));
            assert!(page.says(says));
            page.test.snapshot(&format!("nothing_{named}_{place}"));
            page.show_as("large-icons");
            assert!(page.test.shown("file-tree.empty"), "as icons too");
        }
    }
}
