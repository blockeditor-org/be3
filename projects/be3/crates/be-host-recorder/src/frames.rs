//! What each window of the host's showed, frame by frame, as the root's recording holds it beside
//! the root's steps: what differs from the same window's frame before, so a window at rest writes
//! nothing. Kept there, it goes where the root's recording goes, and as it does.

use std::{collections::BTreeMap, rc::Rc, time::Duration};

use be_host_root::keeper::{Placed, WindowFrame};
use be_lib_geometry::{Pos2, Rect, pos2};
use be_lib_layers::{Affine, LayerId, Surface};

use crate::log::{Entry, Reader, Unread, bytes, number, time};

/// What a window showed from `at` on, until its next or until it closed.
#[derive(Clone, Debug)]
pub struct Frame {
    /// The root's id for the window, none for the host's own.
    pub window: Option<u64>,
    /// When it was made, when it was due on the display, and when that showed it, where anyone
    /// knows: since the root began.
    pub at: Duration,
    pub due: Option<Duration>,
    pub shown: Option<Duration>,
    /// When the window closed, if it still showed this then.
    pub closed: Option<Duration>,
    /// How many steps the root had done in its recording.
    pub steps: u64,
    /// The window's width and height in points, and the pixels a point of it was drawn at.
    pub size: [f32; 2],
    pub pixels_per_point: f32,
    /// As sRGB red, green, blue and alpha.
    pub background: [u8; 4],
    /// Bottom first. One that is as in the frame before is the same one.
    pub layers: Vec<Rc<Placed>>,
}

/// When a frame was made and due, since the root began.
pub(crate) type Times = (Duration, Option<Duration>);

/// Each window's last frame, as the recorder wrote it.
pub(crate) type Windows = BTreeMap<Option<u64>, (Times, WindowFrame)>;

const WINDOW: u8 = 1;
const LAYERS: u8 = 2;
/// It closed: nothing follows.
const CLOSED: u8 = 4;

/// What of a layer changed. The first seven fit in a byte: what moves, or draws, is among them.
const ORIGIN: u64 = 1;
const PRESENT: u64 = 1 << 1;
const CLIP: u64 = 1 << 2;
const HELD: u64 = 1 << 3;
const AXES: u64 = 1 << 4;
const OPACITY: u64 = 1 << 5;
const SIZE: u64 = 1 << 6;
const SURFACE: u64 = 1 << 7;
const RADII: u64 = 1 << 8;
const FILL: u64 = 1 << 9;
const EFFECT: u64 = 1 << 10;

/// A layer before anything is said of it.
fn blank(id: LayerId) -> Placed {
    Placed {
        id,
        surface: Surface::Fill,
        present: None,
        size: (0, 0),
        transform: Affine::IDENTITY,
        clip: Rect::from_min_max(Pos2::ZERO, Pos2::ZERO),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        held: false,
    }
}

fn floats(into: &mut Vec<u8>, floats: &[f32]) {
    for float in floats {
        into.extend_from_slice(&float.to_le_bytes());
    }
}

fn encoded<T: be_wasm_schema::Encode>(into: &mut Vec<u8>, value: &T) {
    bytes(into, &be_wasm_ops::encode(value));
}

fn head(window: Option<u64>, at: Duration) -> Vec<u8> {
    let mut into = Vec::new();
    number(&mut into, window.map_or(0, |id| id.wrapping_add(1)));
    time(&mut into, at);
    into
}

/// That `window` closed `at`.
pub(crate) fn closed(window: Option<u64>, at: Duration) -> Vec<u8> {
    let mut into = head(window, at);
    into.push(CLOSED);
    into
}

/// What `frame` differs in from `before`, the same window's last, or None if in nothing.
pub(crate) fn written(
    (at, due): Times,
    frame: &WindowFrame,
    before: Option<&WindowFrame>,
) -> Option<Vec<u8>> {
    if before == Some(frame) {
        return None;
    }
    let window = |of: &WindowFrame| (of.size, of.pixels_per_point, of.background);
    let resized = before.map(window) != Some(window(frame));
    let held = before.map_or(&[][..], |before| &before.layers);
    let same = held.iter().map(|layer| layer.id);
    let same = before.is_some() && same.eq(frame.layers.iter().map(|layer| layer.id));

    let mut into = head(frame.window, at);
    into.push((WINDOW * u8::from(resized)) | (LAYERS * u8::from(!same)));
    // How far it is from `at`, whichever comes first.
    let due = due.map(|due| due.as_micros() as i64 - at.as_micros() as i64);
    number(
        &mut into,
        due.map_or(0, |off| ((off << 1) ^ (off >> 63)) as u64 + 1),
    );
    if resized {
        floats(&mut into, &frame.size);
        floats(&mut into, &[frame.pixels_per_point]);
        into.extend_from_slice(&frame.background);
    }
    let was = |at: usize, layer: &Placed| match same {
        true => Some(at),
        false => held.iter().position(|held| held.id == layer.id),
    };
    if !same {
        number(&mut into, frame.layers.len() as u64);
        for (at, layer) in frame.layers.iter().enumerate() {
            match was(at, layer) {
                Some(was) => number(&mut into, was as u64 + 1),
                None => {
                    number(&mut into, 0);
                    into.extend_from_slice(&layer.id.0.to_le_bytes());
                }
            }
        }
    }
    let changed = frame.layers.iter().enumerate();
    let changed = changed.filter_map(|(at, layer)| {
        let changed = match was(at, layer) {
            Some(was) => layer_written(layer, &held[was]),
            None => layer_written(layer, &blank(layer.id)),
        };
        Some((at, changed?))
    });
    let changed: Vec<(usize, Vec<u8>)> = changed.collect();
    number(&mut into, changed.len() as u64);
    for (at, changed) in changed {
        number(&mut into, at as u64);
        into.extend(changed);
    }
    Some(into)
}

/// What `layer` differs in from `was`, or None if in nothing.
fn layer_written(layer: &Placed, was: &Placed) -> Option<Vec<u8>> {
    if layer == was {
        return None;
    }
    let (now, before) = (layer.transform, was.transform);
    let axes = |of: Affine| [of.xx, of.xy, of.yx, of.yy];
    let fields = [
        (ORIGIN, (now.x, now.y) != (before.x, before.y)),
        (PRESENT, layer.present != was.present),
        (CLIP, layer.clip != was.clip),
        (HELD, layer.held != was.held),
        (AXES, axes(now) != axes(before)),
        (OPACITY, layer.opacity != was.opacity),
        (SIZE, layer.size != was.size),
        (SURFACE, layer.surface != was.surface),
        (RADII, layer.corner_radii != was.corner_radii),
        (FILL, layer.fill != was.fill),
        (EFFECT, layer.effect != was.effect),
    ];
    let mut into = Vec::new();
    let changed = fields.iter().filter(|(_, changed)| *changed);
    number(&mut into, changed.clone().map(|(field, _)| field).sum());
    for (field, _) in changed {
        match *field {
            ORIGIN => floats(&mut into, &[now.x, now.y]),
            PRESENT => number(&mut into, layer.present.map_or(0, |present| present + 1)),
            CLIP => {
                let Rect { min, max } = layer.clip;
                floats(&mut into, &[min.x, min.y, max.x, max.y]);
            }
            HELD => into.push(u8::from(layer.held)),
            AXES => floats(&mut into, &axes(now)),
            OPACITY => floats(&mut into, &[layer.opacity]),
            SIZE => {
                number(&mut into, layer.size.0.into());
                number(&mut into, layer.size.1.into());
            }
            SURFACE => encoded(&mut into, &layer.surface),
            RADII => floats(&mut into, &layer.corner_radii),
            FILL => encoded(&mut into, &layer.fill),
            _ => encoded(&mut into, &layer.effect),
        }
    }
    Some(into)
}

/// Every frame `recording`, the root's, has of its host's windows, in the order they were made.
/// Where the recording begins with a copy of the root's memory, the first of each window is what
/// it showed then, made earlier.
pub fn frames(recording: &[u8]) -> Result<Vec<Frame>, String> {
    let (mut reader, _) = Reader::new(recording)?;
    let mut frames: Vec<Frame> = Vec::new();
    let mut steps = 0;
    while let Some(entry) = reader.next()? {
        match entry {
            Entry::Began { .. } => steps += 1,
            Entry::Framed(written) => {
                let read = read(&mut Reader::within(&written), steps, &mut frames);
                read.map_err(|why| match why {
                    Unread::Cut => "a frame of a window ends within it".to_owned(),
                    Unread::Broken(why) => why,
                })?;
            }
            Entry::Shown { of, at } => {
                let mut before = frames.iter_mut().rev();
                let shown = before.find(|frame| frame.window.is_none() && frame.at <= of);
                if let Some(frame) = shown {
                    frame.shown.get_or_insert(at);
                }
            }
            _ => {}
        }
    }
    Ok(frames)
}

fn float(reader: &mut Reader<'_>) -> Result<f32, Unread> {
    reader.array().map(f32::from_le_bytes)
}

fn four(reader: &mut Reader<'_>) -> Result<[f32; 4], Unread> {
    Ok([
        float(reader)?,
        float(reader)?,
        float(reader)?,
        float(reader)?,
    ])
}

fn decoded<T: for<'any> be_wasm_schema::Decode<'any>>(
    reader: &mut Reader<'_>,
) -> Result<T, Unread> {
    let read = be_wasm_ops::decode(reader.bytes()?);
    read.ok_or_else(|| "a layer's surface or look cannot be read".into())
}

/// Reads the next of `frames`, or that the last of its window ended.
fn read(reader: &mut Reader<'_>, steps: u64, frames: &mut Vec<Frame>) -> Result<(), Unread> {
    let window = match reader.number()? {
        0 => None,
        id => Some(id.wrapping_sub(1)),
    };
    let at = reader.time()?;
    let mut before = frames.iter_mut().rev();
    let before = before.find(|frame| frame.window == window && frame.closed.is_none());
    let [flags] = reader.array()?;
    if flags & CLOSED != 0 {
        if let Some(before) = before {
            before.closed = Some(at);
        }
        return Ok(());
    }
    let before = before.map(|before| &*before);
    let due = reader.number()?.checked_sub(1).map(|off| {
        let off = (off >> 1) as i64 ^ -((off & 1) as i64);
        Duration::from_micros((at.as_micros() as i64 + off).max(0) as u64)
    });
    let (size, pixels_per_point, background) = match (flags & WINDOW != 0, before) {
        (true, _) => (
            [float(reader)?, float(reader)?],
            float(reader)?,
            reader.array()?,
        ),
        (false, Some(before)) => (before.size, before.pixels_per_point, before.background),
        (false, None) => return Err("a window's first frame lacks its size".into()),
    };
    let again = before.is_some_and(|before| before.at == at);
    let mut layers = before.map_or_else(Vec::new, |before| before.layers.clone());
    if flags & LAYERS != 0 {
        let held = std::mem::take(&mut layers);
        for _ in 0..reader.number()? {
            layers.push(match reader.number()? {
                0 => Rc::new(blank(LayerId(u64::from_le_bytes(reader.array()?)))),
                was => Rc::clone(held.get(was as usize - 1).ok_or(UNKNOWN)?),
            });
        }
    }
    for _ in 0..reader.number()? {
        let at = reader.number()? as usize;
        let layer = layers.get_mut(at).ok_or(UNKNOWN)?;
        let mut changed = Placed::clone(layer);
        layer_read(reader, &mut changed)?;
        *layer = Rc::new(changed);
    }
    // Each copy of the root's memory has every window's last frame after it again.
    if again {
        return Ok(());
    }
    frames.push(Frame {
        window,
        at,
        due,
        shown: None,
        closed: None,
        steps,
        size,
        pixels_per_point,
        background,
        layers,
    });
    Ok(())
}

const UNKNOWN: &str = "a frame of a window names a layer it has not";

fn layer_read(reader: &mut Reader<'_>, layer: &mut Placed) -> Result<(), Unread> {
    let changed = reader.number()?;
    for field in (0..64).map(|bit| 1 << bit) {
        match changed & field {
            0 => {}
            ORIGIN => (layer.transform.x, layer.transform.y) = (float(reader)?, float(reader)?),
            PRESENT => layer.present = reader.number()?.checked_sub(1),
            CLIP => {
                let [left, top, right, bottom] = four(reader)?;
                layer.clip = Rect::from_min_max(pos2(left, top), pos2(right, bottom));
            }
            HELD => layer.held = reader.array()? != [0],
            AXES => {
                let [xx, xy, yx, yy] = four(reader)?;
                layer.transform = Affine {
                    xx,
                    xy,
                    yx,
                    yy,
                    ..layer.transform
                };
            }
            OPACITY => layer.opacity = float(reader)?,
            SIZE => layer.size = (reader.number()? as u32, reader.number()? as u32),
            SURFACE => layer.surface = decoded(reader)?,
            RADII => layer.corner_radii = four(reader)?,
            FILL => layer.fill = decoded(reader)?,
            EFFECT => layer.effect = decoded(reader)?,
            _ => return Err("a layer changed in something no layer has".into()),
        }
    }
    Ok(())
}
