use crate::reactive::{Get, Memo, Set, Signal, create_effect};
use crate::types::{ColorScheme, ColorSheet};
use beui_core::current::with_document;

pub(crate) fn apply(colors: Memo<ColorSheet>, scheme: Signal<ColorScheme>) {
    create_effect(move || {
        let colors = colors.get();
        with_document(|document| document.set_colors(colors));
    });
    create_effect(move || {
        let theme = with_document(|document| document.preferences().watch_theme());
        scheme.set(theme.get().into());
    });
}
