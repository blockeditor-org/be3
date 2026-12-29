use super::*;
use beui_types::{Palette, SchemeColors};

beui_types::color_var!(INK, GROUND, EDGE);
beui_types::color_palette!(DARKENED, TINTED);

#[test]
fn a_palettes_colours_are_those_of_what_its_frame_holds_and_no_layers() {
    let grey = |light: u8| SchemeColors::both(Color32::from_gray(light));
    let mut sheet = ColorSheet::default();
    let document = [(INK, grey(1)), (GROUND, grey(2)), (EDGE, grey(3))];
    sheet.define(None, &document.into_iter().collect());
    let plain = stylesheet(&sheet);
    let rule = |css: &str, selector: &str| -> Vec<String> {
        let start = format!("\n.beui-root[data-scheme=light]{selector} {{");
        let rule = css.split(&start).nth(1).map(|rest| rest.split('}').next());
        let rule = rule.flatten().unwrap_or_default();
        rule.split(';').map(|part| part.trim().to_owned()).collect()
    };
    let says = |rule: &[String], var: ColorVar, grey: &str| {
        rule.contains(&format!("--{}: {grey}", var.css_name()))
    };
    assert!(says(&rule(&plain, ""), INK, "#010101"), "{plain}");
    assert!(!plain.contains("dialog"), "{plain}");

    let ink = |light: u8| -> ColorDefinitions { [(INK, grey(light))].into_iter().collect() };
    sheet.define(Some(DARKENED), &ink(4));
    sheet.define(Some(DARKENED), &[(GROUND, grey(5))].into_iter().collect());
    sheet.define(Some(TINTED), &ink(6));
    let css = stylesheet(&sheet);
    let held =
        |palette: Palette| rule(&css, &format!(" [data-palette={}] > *", palette.css_name()));
    let (darkened, tinted, layer) = (held(DARKENED), held(TINTED), rule(&css, " dialog"));
    assert!(says(&darkened, INK, "#040404") && says(&darkened, GROUND, "#050505"));
    assert!(
        says(&tinted, INK, "#060606") && says(&tinted, GROUND, "#020202"),
        "what a palette leaves out is the document's, in another palette's frame too: {css}"
    );
    assert!(says(&layer, INK, "#010101") && says(&layer, GROUND, "#020202"));
    assert!(
        !css.contains(&format!("> * {{ --{}", EDGE.css_name()))
            && !darkened.join(";").contains(&EDGE.css_name()),
        "only what some palette changes is said again: {css}"
    );
}
