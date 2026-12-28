use crate::reactive::{Get, Memo, Set, Signal, create_effect};
use crate::types::{ColorScheme, ColorSheet};

pub(crate) fn apply(colors: Memo<ColorSheet>, scheme: Signal<ColorScheme>) {
    create_effect(move || beui_core_html::colors::set(colors.get()));
    create_effect(move || scheme.set(beui_core_html::page::color_scheme()));
}
