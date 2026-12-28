use std::cell::Cell;
use std::rc::Rc;

use crate::reactive::{
    Get, IntoPropValue, Memo, Prop, Set, Signal, create_effect, create_memo, create_signal,
    on_cleanup, tree_local, untrack,
};
use crate::types::{Color, Color32, ColorDefinitions, ColorScheme};

#[derive(Clone, Copy, PartialEq)]
struct Registry {
    defined: Signal<Vec<(u64, ColorDefinitions)>>,
    merged: Memo<ColorDefinitions>,
    scheme: Signal<ColorScheme>,
}

thread_local! {
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// The colours of the document whose tree asks: others on the thread have their own.
fn registry() -> Registry {
    untrack(|| {
        tree_local(|| {
            let defined = create_signal(Vec::<(u64, ColorDefinitions)>::new());
            let merged = create_memo(move || {
                defined.with(|defined| {
                    let mut merged = ColorDefinitions::default();
                    for (_, definitions) in defined {
                        merged.extend(definitions.iter().map(|(var, colors)| (*var, *colors)));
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

pub fn define_colors<M1>(definitions: impl IntoPropValue<Prop<ColorDefinitions>, M1>) {
    let definitions = definitions.into_prop_value();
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
        registry.defined.update(|defined| {
            match defined.iter_mut().find(|(held, _)| *held == key) {
                Some((_, held)) => *held = definitions,
                None => defined.push((key, definitions)),
            }
        });
    });
    on_cleanup(move || {
        if let Some(registry) = held.get()
            && registry.defined.is_alive()
        {
            registry
                .defined
                .update(|defined| defined.retain(|(held, _)| *held != key));
        }
    });
}

/// What `color` is in the document whose tree asks, tracked. It panics where no document is current,
/// unless `color` is a literal.
pub fn resolve_color(color: Color) -> Color32 {
    if let Some(color) = color.as_literal() {
        return color;
    }
    let registry = registry();
    let scheme = registry.scheme.get();
    registry
        .merged
        .with(|definitions| color.resolve_in(definitions, scheme))
}
