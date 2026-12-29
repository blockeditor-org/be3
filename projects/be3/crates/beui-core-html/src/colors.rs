use beui_reactive::{Get, ReadSignal, Set, Signal};
use beui_types::{Color, Color32, ColorDefinitions, ColorScheme, ColorSheet, ColorVar};

use crate::css::literal_color;

thread_local! {
    static DEFINED: Signal<ColorSheet> = crate::global_signal(ColorSheet::default());
}

fn defined() -> Signal<ColorSheet> {
    DEFINED.with(|defined| *defined)
}

pub fn set(colors: ColorSheet) {
    defined().set(colors);
}

pub fn sheet() -> ReadSignal<ColorSheet> {
    defined().read_only()
}

pub fn resolve(color: Color) -> Color32 {
    if let Some(color) = color.as_literal() {
        return color;
    }
    let scheme = crate::page::color_scheme();
    defined().with(|colors| colors.resolve(color, None, scheme))
}

/// The attribute that names the palette of what a frame holds.
pub const PALETTE: &str = "data-palette";

/// What the colour variables are: on the page, in what a frame that names a palette holds, and in
/// a layer, which is a page of its own wherever it is opened from.
pub fn stylesheet(colors: &ColorSheet) -> String {
    let document = colors.document();
    let mut palettes: Vec<_> = colors.palettes().collect();
    palettes.sort_by_key(|(palette, _)| palette.css_name());
    let mut differing: Vec<ColorVar> = palettes
        .iter()
        .flat_map(|(_, definitions)| definitions.keys().copied())
        .collect();
    differing.sort_by_key(|var| var.css_name());
    differing.dedup();
    let within = |definitions: &ColorDefinitions| -> ColorDefinitions {
        differing
            .iter()
            .filter_map(|var| {
                let colors = definitions.get(var).or_else(|| document.get(var))?;
                Some((*var, *colors))
            })
            .collect()
    };
    let mut out = rules("", document);
    if !palettes.is_empty() {
        out.push_str(&rules(" dialog", &within(document)));
    }
    for (palette, definitions) in palettes {
        let held = format!(" [{PALETTE}={}] > *", palette.css_name());
        out.push_str(&rules(&held, &within(definitions)));
    }
    out
}

fn rules(held: &str, definitions: &ColorDefinitions) -> String {
    let mut sorted: Vec<_> = definitions.iter().collect();
    sorted.sort_by_key(|(var, _)| var.css_name());
    debug_assert!(
        sorted
            .windows(2)
            .all(|pair| pair[0].0.css_name() != pair[1].0.css_name()),
        "two colour variables hash to the same CSS name"
    );
    let block = |selector: &str, scheme: ColorScheme| {
        let mut out = format!("{selector}{held} {{");
        for (var, colors) in &sorted {
            out.push_str(&format!(
                " --{}: {};",
                var.css_name(),
                literal_color(colors.get(scheme))
            ));
        }
        out.push_str(" }");
        out
    };
    format!(
        "{}\n@media (prefers-color-scheme: dark) {{ {} }}\n{}\n{}\n",
        block(".beui-root", ColorScheme::Light),
        block(".beui-root:not([data-scheme=light])", ColorScheme::Dark),
        block(".beui-root[data-scheme=light]", ColorScheme::Light),
        block(".beui-root[data-scheme=dark]", ColorScheme::Dark),
    )
}

#[cfg(test)]
mod tests;
