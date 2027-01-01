//! The whole window: the root and every app it ran, each played to one moment, their paintings
//! put together where the root's layers showed them.

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
    time::Duration,
};

use be_host_recorder::{Archive, Header, Recorded};
use be_lib_layers::{Layer, LayerId, LayerList, Surface};
use be_sdk_api::accessibility::Description;
use be_sdk_app_host::accessibility::{Graft, Placing};
use be_wasm_ops::decode;
use be_wasm_root_api::{frames::WindowSize, paintings::WholeWindow};
use beui_core::program::accessibility_dump::AccessibilityDump;
use beui_paint_format::{
    Content, Fade, Frame, Painting, Placement, Primitive, RoundedRect, ScreenPaintings, Turn,
};

use crate::{Modules, painting, play};

/// What the window of a report showed.
pub struct Window {
    pub painting: Painting,
    /// Its accessibility tree as drive writes it.
    pub tree: String,
    /// The apps it showed that could not be replayed, each an empty box in the painting, and why.
    pub missing: Vec<String>,
}

/// The last root of `guests`, and the apps it ran: one started again is another guest.
pub(crate) fn root_of(guests: &[Recorded]) -> Result<(&Recorded, &[Recorded]), String> {
    let last = guests.iter().rposition(|guest| guest.path.is_empty());
    let last = last.ok_or("the root is not in the report")?;
    Ok((&guests[last], &guests[last + 1..]))
}

/// The window `guests` showed `to` after the root began, or as their recordings end.
pub fn window(
    archive: &mut Archive,
    guests: &[Recorded],
    modules: &Modules,
    to: Option<Duration>,
) -> Result<Window, String> {
    let (root, apps) = root_of(guests)?;
    let recording = archive.recording(root)?.recording;
    let at = to.map(|to| Ok::<_, String>(Header::read(&recording)?.at + to));
    let at = at.transpose()?;
    let (mut root, _) = play(recording, None, modules, to, |_| ())?;

    let shown = painting::window(&mut root)?;

    let windows = LayerList::decode(&shown.layers)?.windows.into_iter();
    let layers = windows
        .filter(|window| window.window.is_none())
        .flat_map(|window| window.layers)
        .filter(|layer| layer.shown);
    let layers: Vec<Layer> = layers.collect();
    let pictures = shown.pictures.iter().map(|picture| picture.instance);
    let shows = layers.iter().filter_map(|layer| layer.surface.instance());
    let shows: BTreeSet<u64> = shows.chain(pictures).collect();

    let (mut painted, mut missing) = (BTreeMap::new(), Vec::new());
    for instance in shows {
        let Some(app) = apps.iter().find(|app| app.path == [instance]) else {
            missing.push("an app: it is not in the report".to_owned());
            continue;
        };
        let paints = archive.recording(app).and_then(|recorded| {
            let recording = recorded.recording;
            let began = Header::read(&recording)?.at;
            let to = at.map(|at| at.saturating_sub(began));
            painting::painted(&mut play(recording, None, modules, to, |_| ())?.0)
        });
        match paints {
            Ok(paints) => drop(painted.insert(instance, Rc::new(paints))),
            Err(why) => missing.push(format!("{}: {why}", app.guest)),
        }
    }
    let painting = put_together(&shown, layers, (shown.size, shown.background), |of| {
        painted.get(&of.instance()).map(Rc::clone)
    })?;
    Ok(Window {
        painting,
        tree: tree(&shown.accessibility, shown.size)?,
        missing,
    })
}

/// What an app paints, by its screens.
pub(crate) type Painted = Rc<ScreenPaintings>;

/// Whose painting a window shows: an app's, by its instance.
#[derive(Clone, Copy)]
pub(crate) enum Of {
    Layer(u64, LayerId),
    /// What the pictures of it show, which no layer does.
    Pictures(u64),
}

impl Of {
    pub(crate) fn instance(self) -> u64 {
        match self {
            Self::Layer(instance, _) | Self::Pictures(instance) => instance,
        }
    }
}

/// The window of `size` over `background` that shows `layers`, from back to front, of the root as
/// it is in `root` and the apps as `app` has each: an empty box where it has none.
pub(crate) fn put_together(
    root: &WholeWindow,
    layers: Vec<Layer>,
    (size, background): (WindowSize, [u8; 4]),
    mut app: impl FnMut(Of) -> Option<Painted>,
) -> Result<Painting, String> {
    let screen = |painted: &Painted, screen: u64| {
        let mut screens = painted.screens.iter();
        let found = screens.find(|(id, _)| *id == screen);
        found.map(|(_, painting)| painting.clone())
    };
    let mut pictured = HashMap::new();
    for picture in &root.pictures {
        let painted = app(Of::Pictures(picture.instance));
        let painting = painted.and_then(|painted| screen(&painted, picture.screen));
        pictured.extend(painting.map(|painting| (picture.by, painting)));
    }
    let own = ScreenPaintings::decode(&root.painted)?;
    let own: BTreeMap<u64, Painting> = own.screens.into_iter().collect();
    let placed = layers.into_iter().filter_map(|layer| {
        let painting = match layer.surface {
            Surface::Root(surface) => own.get(&u64::from(surface)).cloned(),
            Surface::Screen { instance, .. } | Surface::Anchored { instance, .. } => {
                match app(Of::Layer(instance, layer.id)) {
                    Some(painted) => {
                        let shown = root.screens.iter().find(|shown| shown.by == layer.id.0);
                        shown.and_then(|shown| screen(&painted, shown.screen))
                    }
                    None => Some(empty(layer.size)),
                }
            }
            Surface::Host(_) | Surface::Fill => None,
        };
        let painting = painting.map(|painting| Cow::Owned(painting.with_pictures(&pictured)));
        (painting.is_some() || layer.fill.is_some()).then_some((layer, painting))
    });
    let placed: Vec<(Layer, Option<Cow<'_, Painting>>)> = placed.collect();
    // The pictures the host kept are in no recording.
    let points = beui_root_painting::compose(&placed, |_| None);
    Ok(in_pixels(points, size, background))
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
