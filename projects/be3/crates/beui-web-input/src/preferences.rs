use be_lib_ui_types::{MainPointer, Motion, PreferenceLayer, TextScale, ThemeKind};

/// The text size a browser shows a page at that asks for none, in pixels.
const USUAL_TEXT: f32 = 16.0;

/// What the browser says the person prefers: `media` tells how each of them changes.
pub fn preferences(window: &web_sys::Window) -> PreferenceLayer {
    let matches = |media: &str| {
        let list = window.match_media(media).ok().flatten();
        list.is_some_and(|list| list.matches())
    };
    PreferenceLayer {
        theme: match (matches(DARK), matches(LIGHT)) {
            (true, _) => Some(ThemeKind::Dark),
            (false, true) => Some(ThemeKind::Light),
            (false, false) => None,
        },
        motion: matches(REDUCED_MOTION).then_some(Motion::Instant),
        system_text: root_text_size(window).map(|size| TextScale::new(size / USUAL_TEXT)),
        pointer: matches(COARSE).then_some(MainPointer::Coarse),
        ..PreferenceLayer::EMPTY
    }
}

/// The media queries `preferences` reads.
pub const MEDIA: [&str; 4] = [DARK, LIGHT, REDUCED_MOTION, COARSE];

const DARK: &str = "(prefers-color-scheme: dark)";
const LIGHT: &str = "(prefers-color-scheme: light)";
const REDUCED_MOTION: &str = "(prefers-reduced-motion: reduce)";
const COARSE: &str = "(pointer: coarse)";

/// The root element's font size, which is the text size the person chose in the browser.
fn root_text_size(window: &web_sys::Window) -> Option<f32> {
    let root = window.document()?.document_element()?;
    let style = window.get_computed_style(&root).ok()??;
    let size = style.get_property_value("font-size").ok()?;
    size.strip_suffix("px")?.parse().ok()
}
