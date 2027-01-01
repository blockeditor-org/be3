//! Where each layer of each frame was, and which to look at first: one off its place for a few frames,
//! or moved while nobody asked that.

use std::{rc::Rc, time::Duration};

use be_host_recorder::{Archive, Frame, Placed, Recorded, frames};
use be_lib_geometry::{Pos2, Rect, vec2};
use be_lib_layers::{LayerId, Surface};

use crate::window::root_of;

/// A frame as it is listed.
pub struct Seen {
    /// The frame and where each of its layers was, a line each.
    pub said: String,
    /// Those of its layers that are marked, a line each.
    pub marked: Vec<String>,
}

/// How many frames a layer is off for at most that is off for a moment, and how long.
const OFF: usize = 3;
const MOMENT: Duration = Duration::from_millis(250);
/// How far apart places are, in points, that are not the same.
const APART: f32 = 0.05;

/// Every frame the last root of `guests` showed.
pub fn places(archive: &mut Archive, guests: &[Recorded]) -> Result<Vec<Seen>, String> {
    let (root, apps) = root_of(guests)?;
    let all = frames(&archive.recording(root)?.recording)?;
    let named = |instance: u64| {
        let app = apps.iter().find(|app| app.path == [instance]);
        app.map_or("an app that is not in the report", |app| &app.guest)
    };
    Ok(seen(&all, named))
}

/// `all` as they are listed, each app as `named` names it by its instance.
pub(crate) fn seen<'a>(all: &[Frame], named: impl Fn(u64) -> &'a str) -> Vec<Seen> {
    let listed = all.iter().enumerate().map(|(at, frame)| {
        let mut window = all[..at].iter().rev();
        let before = window.find(|before| before.window == frame.window);
        let later = all[at + 1..].iter();
        let later = later.filter(|later| later.window == frame.window);
        let later = later.take_while(|later| later.at <= frame.at + MOMENT);
        let later: Vec<&Frame> = later.take(OFF).collect();

        let number = at + 1;
        let said = told(number, frame);
        let mut seen = Seen {
            said: said.clone(),
            marked: Vec::new(),
        };
        for layer in &frame.layers {
            let mut line = of_layer(layer, &named);
            let before = before.map(|before| (before, in_frame(before, layer.id)));
            if let Some(why) = before.and_then(|before| off(frame, before, layer, &later)) {
                line.push_str(&format!("  <- {why}"));
                seen.marked.push(format!("{said}\n{line}"));
            }
            seen.said.push_str(&format!("\n{line}"));
        }
        // And those that are gone for a moment.
        for layer in before.iter().flat_map(|before| &before.layers) {
            let back =
                |later: &&Frame| in_frame(later, layer.id).is_some_and(|later| alike(layer, later));
            if in_frame(frame, layer.id).is_none()
                && let Some(frames) = later.iter().position(back)
            {
                let gone = of_layer(layer, &named);
                let line = format!("{gone}  <- gone, and back {} later", counted(frames + 1));
                seen.marked.push(format!("{said}\n{line}"));
                seen.said.push_str(&format!("\n{line}"));
            }
        }
        seen
    });
    listed.collect()
}

fn counted(frames: usize) -> String {
    match frames {
        1 => "1 frame".to_owned(),
        frames => format!("{frames} frames"),
    }
}

fn in_frame(frame: &Frame, id: LayerId) -> Option<&Rc<Placed>> {
    frame.layers.iter().find(|layer| layer.id == id)
}

/// Why `layer` of `frame`, which was so in the frame `before`, is marked, if it is: `later` are the
/// window's next frames.
fn off(
    frame: &Frame,
    (before, was): (&Frame, Option<&Rc<Placed>>),
    layer: &Rc<Placed>,
    later: &[&Frame],
) -> Option<String> {
    let Some(was) = was else {
        // There for a moment.
        let gone = |later: &&Frame| in_frame(later, layer.id).is_none();
        let frames = later.iter().position(gone)?;
        return Some(format!("there for {}", counted(frames + 1)));
    };
    if alike(was, layer) {
        return None;
    }
    let back = |later: &&Frame| in_frame(later, layer.id).is_some_and(|later| alike(was, later));
    if let Some(frames) = later.iter().position(back) {
        return Some(format!("jumps, and is back {} later", counted(frames + 1)));
    }
    let said = frame.steps != before.steps || layer.present != was.present;
    let same = (frame.size, frame.pixels_per_point) == (before.size, before.pixels_per_point);
    (!said && same).then(|| "moved, though neither the root nor its app said so".to_owned())
}

/// Whether two layers are at one place.
fn alike(one: &Placed, other: &Placed) -> bool {
    let near = |one: f32, other: f32| (one - other).abs() <= APART;
    let (here, there) = (bounds(one), bounds(other));
    near(here.min.x, there.min.x)
        && near(here.min.y, there.min.y)
        && near(here.max.x, there.max.x)
        && near(here.max.y, there.max.y)
}

/// Where `layer` shows in its window, in points.
fn bounds(layer: &Placed) -> Rect {
    let surface = vec2(layer.size.0 as f32, layer.size.1 as f32);
    let shown = match layer.fill.is_some() || layer.effect.is_some() {
        true => layer.clip,
        false => layer
            .clip
            .intersect(Rect::from_min_size(Pos2::ZERO, surface)),
    };
    layer.transform.bounds(shown)
}

/// Its number, when it was made, due and shown, when its window closed if it was the last, and after which of the root's steps.
fn told(number: usize, frame: &Frame) -> String {
    let after = |at: Option<Duration>, what: &str| {
        let after = at.map(|at| (at.as_secs_f64() - frame.at.as_secs_f64()) * 1000.0);
        after.map_or(String::new(), |after| format!(", {what} {after:+.1} ms"))
    };
    format!(
        "{:9.3} s  frame {number}{}{}{}{}, after the root's step {}",
        frame.at.as_secs_f64(),
        frame
            .window
            .map_or(String::new(), |id| format!(" of its window {id}")),
        after(frame.due, "due"),
        after(frame.shown, "shown"),
        after(frame.closed, "its window closed"),
        frame.steps,
    )
}

fn of_layer<'a>(layer: &Placed, named: impl Fn(u64) -> &'a str) -> String {
    let of = match layer.surface {
        Surface::Root(surface) => format!("the root's {surface}"),
        Surface::Screen { instance, surface } => format!("{} {surface}", named(instance)),
        Surface::Anchored { instance, surface } => {
            format!("{} {surface}, over it", named(instance))
        }
        Surface::Host(window) => format!("a program's window {window}"),
        Surface::Fill if layer.effect.is_some() => "glass".to_owned(),
        Surface::Fill => "a fill".to_owned(),
    };
    let shown = bounds(layer);
    let mut said = format!(
        "    {of} #{:016x} at {:.1},{:.1} {:.1}x{:.1}",
        layer.id.0,
        shown.min.x,
        shown.min.y,
        shown.width(),
        shown.height()
    );
    if let Some(present) = layer.present {
        said.push_str(&format!(", present {present}"));
    }
    if layer.opacity < 1.0 {
        said.push_str(&format!(", opacity {:.2}", layer.opacity));
    }
    if layer.held {
        said.push_str(", held");
    }
    said
}
