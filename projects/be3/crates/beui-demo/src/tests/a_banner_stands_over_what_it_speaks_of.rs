use super::*;

#[test]
fn a_banner_stands_over_what_it_speaks_of() {
    let themes = [
        (beui::ThemeKind::Dark, "dark"),
        (beui::ThemeKind::Light, "light"),
        (beui::ThemeKind::EPaper, "on_e_paper"),
    ];
    for (theme, named) in themes {
        let mut test = alone_in(WIDE, Page::Overlays, theme);
        reveal(&mut test, "demo.banner.warning");
        test.snapshot(&format!("banners_{named}"));
        test.click("demo.banner.restore");
        test.frame(Vec::new());
        assert!(!test.shown("demo.banner"));
        assert!(test.shown("demo.banner.warning"));
    }
}
