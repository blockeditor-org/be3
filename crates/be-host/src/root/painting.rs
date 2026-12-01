//! What the window paints of a root's frame for drive's `paint`, natively and on the web: the
//! root's surfaces' paintings, as it answers `be3:root`'s `paintings`, placed where its layer
//! list shows them.

use std::{borrow::Cow, collections::BTreeMap};

use be_lib_layers::{Layer, Surface};
use beui::native::painting::{Painting, Placement, ScreenPaintings};

/// What the root's surfaces painted, by key (`key`), as `be3:root`'s `paintings` answers it:
/// none for an answer that cannot be read, which is for the tests, not the user.
pub(super) fn decode(app: &str, painted: &[u8]) -> BTreeMap<u64, Painting> {
    let painted = match painted.is_empty() {
        true => ScreenPaintings::default(),
        false => ScreenPaintings::decode(painted).unwrap_or_else(|why| {
            eprintln!("be-host: the root {app}'s paintings cannot be read: {why}");
            ScreenPaintings::default()
        }),
    };
    painted.screens.into_iter().collect()
}

/// The key the root's paintings name the surface a layer shows by: its own surfaces by their
/// ids, its apps' screens and anchored views by their layers' ids. None for a program window,
/// whose picture is the host's.
pub(super) fn key(layer: &Layer) -> Option<u64> {
    match layer.surface {
        Surface::Root(surface) => Some(u64::from(surface)),
        Surface::Screen { .. } | Surface::Anchored { .. } => Some(layer.id.0),
        Surface::Host(_) => None,
    }
}

/// Each of `painted` placed where its layer shows it in the window, bottom first, as one
/// painting in the window's points.
pub(super) fn compose(painted: &[(Layer, Cow<'_, Painting>)]) -> Painting {
    let mut primitives = Vec::new();
    let mut textures = BTreeMap::new();
    for (layer, painting) in painted {
        // The painting's own pixels, which are its surface's: a screen asked to fit its content
        // paints the room it used, at the top left of its surface.
        let (width, height) = (painting.frame.size[0] as f32, painting.frame.size[1] as f32);
        let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)].map(|(x, y)| {
            let at = layer.transform.apply(beui::pos2(x, y));
            [at.x, at.y]
        });
        // What of it shows: its layer's clip.
        let shown = layer.transform.bounds(layer.clip);
        let clip = [shown.min.x, shown.min.y, shown.max.x, shown.max.y];
        primitives.extend(painting.placed(Placement {
            source: [0.0, 0.0, 1.0, 1.0],
            corners,
            clip,
            corner_radius: layer.corner_radius,
        }));
        for (key, pixels) in &painting.textures {
            textures.entry(*key).or_insert_with(|| pixels.clone());
        }
    }
    Painting {
        frame: beui::native::painting::Frame {
            size: [1, 1],
            pixels_per_point: 1.0,
            background: [0; 4],
            primitives,
        },
        textures,
    }
}
