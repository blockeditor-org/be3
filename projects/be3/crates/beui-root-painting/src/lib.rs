//! What a window paints of a root's frame for drive's `paint`, under every host (be-host natively
//! and on the web, the test host): the root's surfaces' paintings, as it answers `be3:root`'s
//! `paintings`, placed where its layer list shows them (projects/be3/guides/test_host.md,
//! Paintings).

use std::{borrow::Cow, collections::BTreeMap};

use be_lib_glass_look::GlassLook;
use be_lib_layers::{Layer, Surface};
use beui_paint_format::{
    Content, Fade, Frame, Group, Painting, Pixels, Placement, Primitive, Round, RoundedRect,
    ScreenPaintings, Turn, preview_key, previewed,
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
        Surface::Host(_) | Surface::Fill => None,
    }
}

/// What a layer's fill (`Layer::fill`) paints over its clip, under its surface, in the window's
/// points: the clip turned and scaled as the layer's transform places it.
fn fill(layer: &Layer) -> Option<Primitive> {
    let [red, green, blue, alpha] = layer.fill?;
    if alpha == 0 || !layer.clip.is_positive() {
        return None;
    }
    let premultiplied = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
    let transform = layer.transform;
    let center = transform.apply(layer.clip.center());
    let (across, down) = (
        transform.xx.hypot(transform.xy) * layer.clip.width(),
        transform.yx.hypot(transform.yy) * layer.clip.height(),
    );
    let rect = [
        center.x - across / 2.0,
        center.y - down / 2.0,
        center.x + across / 2.0,
        center.y + down / 2.0,
    ];
    let shown = transform.bounds(layer.clip);
    Some(Primitive {
        clip: [shown.min.x, shown.min.y, shown.max.x, shown.max.y],
        fade: Fade::NONE,
        rounds: Vec::new(),
        content: Content::RoundedRect(RoundedRect {
            rect,
            corner_radius: 0.0,
            stroke_width: 0.0,
            color: [
                premultiplied(red),
                premultiplied(green),
                premultiplied(blue),
                alpha,
            ],
            turn: Turn {
                pivot: [center.x, center.y],
                angle: transform.xy.atan2(transform.xx),
            },
        }),
    })
}

/// The panes of a layer of glass in the window's points, as plain rounded rects: where they lie,
/// and the colour of those nothing shows through. What glass looks like is be-lib-glass's to test.
fn glass(layer: &Layer) -> impl Iterator<Item = Primitive> {
    layer.panes(be_lib_glass_look::NAME).map(|pane| {
        let rect = [
            pane.rect.min.x,
            pane.rect.min.y,
            pane.rect.max.x,
            pane.rect.max.y,
        ];
        let color = match GlassLook::of(&pane.params) {
            Some(GlassLook {
                plate: Some([red, green, blue]),
                ..
            }) => [red, green, blue, 255],
            _ => [24, 32, 40, 48],
        };
        // A rounded rect has one radius: corners that differ are cut by a clip.
        let least = pane.radii.into_iter().fold(f32::INFINITY, f32::min);
        let rounds = match pane.radii == [least; 4] {
            true => Vec::new(),
            false => vec![Round {
                rect,
                radii: pane.radii,
                turn: Turn::NONE,
            }],
        };
        Primitive {
            clip: rect,
            fade: Fade::NONE,
            rounds,
            content: Content::RoundedRect(RoundedRect {
                rect,
                corner_radius: least,
                stroke_width: 0.0,
                color,
                turn: Turn {
                    pivot: [pane.rect.center().x, pane.rect.center().y],
                    angle: 0.0,
                },
            }),
        }
    })
}

/// Each of `painted`'s layers placed where it shows in the window, bottom first, as one
/// painting in the window's points: its fill over its clip, then the painting of its surface,
/// if there is one, within the surface's size. A kept thumbnail's picture is the host's alone:
/// `kept` answers its pixels, by image, which go with the painting.
pub fn compose(
    painted: &[(Layer, Option<Cow<'_, Painting>>)],
    kept: impl Fn(u64) -> Option<Pixels>,
) -> Painting {
    let mut primitives = Vec::new();
    let mut textures = BTreeMap::new();
    for (layer, painting) in painted {
        primitives.extend(glass(layer));
        let filled = fill(layer);
        let Some(painting) = painting else {
            match layer.opacity < 1.0 {
                true => primitives.extend(
                    filled
                        .and_then(|filled| Group::primitive(layer.opacity.max(0.0), vec![filled])),
                ),
                false => primitives.extend(filled),
            }
            continue;
        };
        // The painting's own pixels, which are its surface's: a screen asked to fit its content
        // paints the room it used, at the top left of its surface.
        let (width, height) = (painting.frame.size[0] as f32, painting.frame.size[1] as f32);
        let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)].map(|(x, y)| {
            let at = layer.transform.apply(be_lib_geometry::pos2(x, y));
            [at.x, at.y]
        });
        // What of it shows: its layer's clip, within the surface's size, which the fill alone
        // may reach past.
        let surface = be_lib_geometry::Rect::from_min_max(
            be_lib_geometry::Pos2::ZERO,
            be_lib_geometry::pos2(layer.size.0 as f32, layer.size.1 as f32),
        );
        let shown = layer.transform.bounds(layer.clip.intersect(surface));
        let clip = [shown.min.x, shown.min.y, shown.max.x, shown.max.y];
        let placed = painting.placed(Placement {
            source: [0.0, 0.0, 1.0, 1.0],
            corners,
            clip,
            corner_radii: layer.corner_radii,
        });
        let placed: Vec<Primitive> = filled.into_iter().chain(placed).collect();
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
