use std::cell::Cell;
use std::rc::Rc;

use crate::reactive::{
    Get, IntoPropValue, Memo, Prop, Set, Signal, create_effect, create_memo, create_signal,
    on_cleanup, tree_local, untrack,
};
use crate::types::{Color, Color32, ColorDefinitions, ColorScheme, ColorSheet, Palette};

#[derive(PartialEq)]
struct Defined {
    key: u64,
    palette: Option<Palette>,
    definitions: ColorDefinitions,
}

#[derive(Clone, Copy, PartialEq)]
struct Registry {
    defined: Signal<Vec<Defined>>,
    merged: Memo<ColorSheet>,
    scheme: Signal<ColorScheme>,
}

thread_local! {
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// The colours of the document whose tree asks: others on the thread have their own.
fn registry() -> Registry {
    untrack(|| {
        tree_local(|| {
            let defined = create_signal(Vec::<Defined>::new());
            let merged = create_memo(move || {
                defined.with(|defined| {
                    let mut merged = ColorSheet::default();
                    for each in defined {
                        merged.define(each.palette, &each.definitions);
                    }
                    merged
                })
            });
            let scheme = create_signal(ColorScheme::default());
            crate::core::colors::apply(merged, scheme);
            Registry {
                defined,
                merged,
                scheme,
            }
        })
    })
}

/// What colour variables are in the document, for as long as what calls it is there.
pub fn define_colors<M1>(definitions: impl IntoPropValue<Prop<ColorDefinitions>, M1>) {
    define(None, definitions.into_prop_value());
}

/// What colour variables are on a frame that has `palette`, where that differs.
pub fn define_palette<M1>(
    palette: Palette,
    definitions: impl IntoPropValue<Prop<ColorDefinitions>, M1>,
) {
    define(Some(palette), definitions.into_prop_value());
}

fn define(palette: Option<Palette>, definitions: Prop<ColorDefinitions>) {
    let key = NEXT.with(|next| next.replace(next.get() + 1));
    let held = Rc::new(Cell::new(None::<Registry>));
    let defined = held.clone();
    create_effect(move || {
        let definitions = definitions.get();
        let registry = match defined.get() {
            Some(registry) => registry,
            None => {
                let registry = registry();
                defined.set(Some(registry));
                registry
            }
        };
        registry.defined.update(
            |defined| match defined.iter_mut().find(|held| held.key == key) {
                Some(held) => held.definitions = definitions,
                None => defined.push(Defined {
                    key,
                    palette,
                    definitions,
                }),
            },
        );
    });
    on_cleanup(move || {
        if let Some(registry) = held.get()
            && registry.defined.is_alive()
        {
            registry
                .defined
                .update(|defined| defined.retain(|held| held.key != key));
        }
    });
}

/// What `color` is in the document whose tree asks, in no palette, tracked. It panics where no document is current,
/// unless `color` is a literal.
pub fn resolve_color(color: Color) -> Color32 {
    if let Some(color) = color.as_literal() {
        return color;
    }
    let registry = registry();
    let scheme = registry.scheme.get();
    registry
        .merged
        .with(|colors| colors.resolve(color, None, scheme))
}
