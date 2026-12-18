//! What a window paints of a root's frame for drive's `paint`, under every host (be-host natively
//! and on the web, the test host): the root's surfaces' paintings, as it answers `be3:root`'s
//! `paintings`, placed where its layer list shows them (projects/be3/guides/test_host.md,
//! Paintings).

use std::{borrow::Cow, collections::BTreeMap};

use be_lib_layers::{Layer, Surface};
use beui_paint_format::{
    Content, Frame, Group, Painting, Pixels, Placement, Primitive, ScreenPaintings, preview_key,
    previewed,
};

/// The kept thumbnails `primitives` draw, by image.
fn kept_drawn(primitives: &[Primitive], drawn: &mut Vec<u64>) {
    for primitive in primitives {
        match &primitive.content {
            Content::Mesh(triangles) => {
                drawn.extend(
                    triangles
                        .iter()
                        .filter_map(|triangle| previewed(triangle.texture)),
                );
            }
            Content::Group(group) => kept_drawn(&group.primitives, drawn),
            _ => {}
        }
    }
}

/// What the root's surfaces painted, by key (`key`), as `be3:root`'s `paintings` answers it:
/// none for an answer that cannot be read, which is for the tests, not the user, and which the
/// root `app` is named in.
pub fn decode(app: &str, painted: &[u8]) -> BTreeMap<u64, Painting> {
    let painted = match painted.is_empty() {
        true => ScreenPaintings::default(),
        false => ScreenPaintings::decode(painted).unwrap_or_else(|why| {
            eprintln!("the root {app}'s paintings cannot be read: {why}");
            ScreenPaintings::default()
        }),
    };
    painted.screens.into_iter().collect()
}

/// The key the root's paintings name the surface a layer shows by: its own surfaces by their
/// ids, its apps' screens and anchored views by their layers' ids. None for a program window,
/// whose picture is the host's.
pub fn key(layer: &Layer) -> Option<u64> {
    match layer.surface {
        Surface::Root(surface) => Some(u64::from(surface)),
        Surface::Screen { .. } | Surface::Anchored { .. } => Some(layer.id.0),
        Surface::Host(_) => None,
    }
}

/// Each of `painted` placed where its layer shows it in the window, bottom first, as one
/// painting in the window's points. A kept thumbnail's picture is the host's alone: `kept`
/// answers its pixels, by image, which go with the painting.
pub fn compose(
    painted: &[(Layer, Cow<'_, Painting>)],
    kept: impl Fn(u64) -> Option<Pixels>,
) -> Painting {
    let mut primitives = Vec::new();
    let mut textures = BTreeMap::new();
    for (layer, painting) in painted {
        // The painting's own pixels, which are its surface's: a screen asked to fit its content
        // paints the room it used, at the top left of its surface.
        let (width, height) = (painting.frame.size[0] as f32, painting.frame.size[1] as f32);
        let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)].map(|(x, y)| {
            let at = layer.transform.apply(be_lib_geometry::pos2(x, y));
            [at.x, at.y]
        });
        // What of it shows: its layer's clip.
        let shown = layer.transform.bounds(layer.clip);
        let clip = [shown.min.x, shown.min.y, shown.max.x, shown.max.y];
        let placed = painting.placed(Placement {
            source: [0.0, 0.0, 1.0, 1.0],
            corners,
            clip,
            corner_radius: layer.corner_radius,
        });
        // At its layer's opacity, as one group, as the window composites the surface.
        match layer.opacity < 1.0 {
            true => primitives.extend(Group::primitive(layer.opacity.max(0.0), placed)),
            false => primitives.extend(placed),
        }
        for (key, pixels) in &painting.textures {
            textures.entry(*key).or_insert_with(|| pixels.clone());
        }
    }
    let mut drawn = Vec::new();
    kept_drawn(&primitives, &mut drawn);
    for image in drawn {
        if let Some(pixels) = kept(image) {
            textures.entry(preview_key(image)).or_insert(pixels);
        }
    }
    Painting {
        frame: Frame {
            size: [1, 1],
            pixels_per_point: 1.0,
            background: [0; 4],
            primitives,
        },
        textures,
    }
}

#[cfg(test)]
mod tests;
