//! The whole window: the root and every app it ran, each played to one moment, their paintings
//! put together where the root's layers showed them.

use std::{borrow::Cow, collections::BTreeMap, time::Duration};

use be_host_recorder::{Archive, Header, Recorded};
use be_lib_layers::{Layer, LayerList, Surface};
use be_sdk_api::accessibility::Description;
use be_sdk_app_host::accessibility::{Graft, Placing};
use be_wasm_ops::decode;
use be_wasm_root_api::frames::WindowSize;
use beui_core::program::accessibility_dump::AccessibilityDump;
use beui_paint_format::{Content, Fade, Frame, Painting, Placement, Primitive, RoundedRect, Turn};

use crate::{Modules, painting, play};

/// What the window of a report showed.
pub struct Window {
    pub painting: Painting,
    /// Its accessibility tree as drive writes it.
    pub tree: String,
    /// The apps it showed that could not be replayed, each an empty box in the painting, and why.
    pub missing: Vec<String>,
}

/// The window `guests` showed `to` after the root began, or as their recordings end.
pub fn window(
    archive: &mut Archive,
    guests: &[Recorded],
    modules: &Modules,
    to: Option<Duration>,
) -> Result<Window, String> {
    // A root started again is another guest.
    let last = guests.iter().rposition(|guest| guest.path.is_empty());
    let last = last.ok_or("the root is not in the report")?;
    let (root, apps) = (&guests[last], &guests[last + 1..]);
    let recording = archive.recording(root)?.recording;
    let at = to.map(|to| Ok::<_, String>(Header::read(&recording)?.at + to));
    let at = at.transpose()?;
    let mut root = play(recording, None, modules, to, |_| ())?;

    let mut failed = BTreeMap::new();
    let painted = painting::painted(&mut root, |instance| {
        let app = apps.iter().find(|app| app.path == [instance])?;
        let painted = archive.recording(app).and_then(|recorded| {
            let recording = recorded.recording;
            let began = Header::read(&recording)?.at;
            let to = at.map(|at| at.saturating_sub(began));
            painting::painted(&mut play(recording, None, modules, to, |_| ())?, |_| None)
        });
        painted
            .map_err(|why| failed.insert(instance, format!("{}: {why}", app.guest)))
            .ok()
    })?;
    let shown = painting::window(&mut root)?;

    let painted: BTreeMap<u64, Painting> = painted.screens.into_iter().collect();
    let windows = LayerList::decode(&shown.layers)?.windows.into_iter();
    let layers = windows
        .filter(|window| window.window.is_none())
        .flat_map(|window| window.layers);
    let placed: Vec<(Layer, Option<Cow<'_, Painting>>)> = layers
        .filter(|layer| layer.shown)
        .filter_map(|layer| {
            let painting = match layer.surface {
                Surface::Screen { instance, .. } if failed.contains_key(&instance) => {
                    Some(Cow::Owned(empty(layer.size)))
                }
                _ => {
                    let key = beui_root_painting::key(&layer);
                    key.and_then(|key| painted.get(&key)).map(Cow::Borrowed)
                }
            };
            (painting.is_some() || layer.fill.is_some()).then_some((layer, painting))
        })
        .collect();
    // The pictures the host kept are in no recording.
    let points = beui_root_painting::compose(&placed, |_| None);
    Ok(Window {
        painting: in_pixels(points, shown.size, shown.background),
        tree: tree(&shown.accessibility, shown.size)?,
        missing: failed.into_values().collect(),
    })
}

/// The tree the root `described` of its window, of `size`, as drive writes it.
fn tree(described: &[u8], size: WindowSize) -> Result<String, String> {
    let described: Description =
        decode(described).ok_or("what the root described cannot be read")?;
    let mut graft = Graft::new(1);
    let taken = graft.update(described.tree.into(), &described.kept);
    taken.map_err(|why| format!("what the root described is no tree: {why}"))?;
    let placing = Placing {
        title: None,
        area: beui_types::Rect::from_min_size(
            beui_types::Pos2::ZERO,
            beui_types::vec2(size.width, size.height),
        ),
        transform: be_sdk_api::accesskit::Affine::IDENTITY,
    };
    let grafted = graft.grafted(placing, true, true);
    let mut dump = AccessibilityDump::new();
    dump.update(be_sdk_api::accesskit::TreeUpdate {
        nodes: grafted.nodes,
        tree: Some(be_sdk_api::accesskit::Tree::new(grafted.root)),
        tree_id: be_sdk_api::accesskit::TreeId::ROOT,
        focus: grafted.focus.unwrap_or(grafted.root),
    });
    Ok(dump.rendered().text().to_owned())
}

/// `points`, a painting in the points of a window of `size`, as the window draws it over
/// `background`.
fn in_pixels(mut points: Painting, size: WindowSize, background: [u8; 4]) -> Painting {
    points.frame.size = [size.width, size.height].map(|side| side.ceil() as u32);
    let scale = size.pixels_per_point;
    let [right, bottom] = points.frame.size.map(|side| side as f32 * scale);
    let [width, height] = [size.width, size.height].map(|side| (side * scale).round());
    let primitives = points.placed(Placement {
        source: [0.0, 0.0, 1.0, 1.0],
        corners: [[0.0, 0.0], [right, 0.0], [right, bottom], [0.0, bottom]],
        clip: [0.0, 0.0, width, height],
        corner_radii: [0.0; 4],
    });
    Painting {
        frame: Frame {
            size: [width as u32, height as u32],
            pixels_per_point: 1.0,
            background,
            primitives,
        },
        textures: points.textures,
    }
}

/// The outline of what is not known, `width` by `height`.
fn empty((width, height): (u32, u32)) -> Painting {
    let rect = [0.0, 0.0, width as f32, height as f32];
    Painting {
        frame: Frame {
            size: [width, height],
            pixels_per_point: 1.0,
            background: [0; 4],
            primitives: vec![Primitive {
                clip: rect,
                fade: Fade::NONE,
                rounds: Vec::new(),
                content: Content::RoundedRect(RoundedRect {
                    rect: [1.0, 1.0, rect[2] - 1.0, rect[3] - 1.0],
                    corner_radius: 0.0,
                    stroke_width: 2.0,
                    color: [255, 0, 255, 255],
                    turn: Turn {
                        pivot: [0.0, 0.0],
                        angle: 0.0,
                    },
                }),
            }],
        },
        textures: BTreeMap::new(),
    }
}
