use super::*;
use crate::reactive::*;
use crate::styled::use_theme;
use crate::{PreferenceLayer, PreferenceSource, ThemeKind};

/// Two documents on one thread, as the root's surfaces are, each in a theme of its own.
#[test]
fn a_documents_colours_are_its_own_whichever_document_was_built_or_closed_last() {
    let _root = crate::reactive::RootScope::new();
    let shown = |kind: ThemeKind| {
        let seen = Rc::new(std::cell::Cell::new(None));
        let sees = Rc::clone(&seen);
        let document = build_node(move || {
            let theme = use_theme();
            let text = create_memo(move || resolve_color(theme.text.get()));
            create_effect(move || sees.set(Some(text.get())));
            view! {
                <Frame />
            }
        });
        let mut harness = Harness::new(document);
        wears(&mut harness, kind);
        harness.settle();
        (harness, seen)
    };
    let text = |kind| Some(Theme::of(kind).text);
    let (mut first, seen) = shown(ThemeKind::Dark);
    let (second, light) = shown(ThemeKind::Light);
    assert_eq!(
        (seen.get(), light.get()),
        (text(ThemeKind::Dark), text(ThemeKind::Light))
    );
    drop(second);
    wears(&mut first, ThemeKind::OledDark);
    first.settle();
    assert_eq!(seen.get(), text(ThemeKind::OledDark));
}

fn wears(harness: &mut Harness, kind: ThemeKind) {
    let layer = PreferenceLayer {
        theme: Some(kind),
        ..PreferenceLayer::EMPTY
    };
    let preferences = harness.context().preferences();
    preferences.set_layer(PreferenceSource::System, layer);
}
