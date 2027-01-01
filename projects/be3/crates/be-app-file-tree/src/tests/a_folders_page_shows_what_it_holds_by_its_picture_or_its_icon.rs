use super::*;

#[test]
fn a_folders_page_shows_what_it_holds_by_its_picture_or_its_icon() {
    for (width, named) in [(1360.0, "wide"), (560.0, "upright"), (390.0, "phone")] {
        for (theme, lit) in [
            (ThemeKind::Dark, "dark"),
            (ThemeKind::Light, "light"),
            (ThemeKind::EPaper, "on_e_paper"),
        ] {
            let mut fixture = shown_at(Vec2::new(width, 700.0));
            fixture.test.set_preferences(Preferences {
                theme,
                ..Preferences::default()
            });
            fixture.settle();
            for (size, shown) in [("comfortable", "rows"), ("large", "cards")] {
                fixture.show_as(size);
                fixture.test.step(vec![Input::PointerLeft]);
                // No picture comes.
                fixture.test.advance(LOADING_GRACE);
                fixture.settle();
                let named = format!("a_folders_page_{named}_as_{shown}_{lit}");
                fixture.test.snapshot(&named);
            }
        }
    }
}
