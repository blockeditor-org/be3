//! The glass among the layers of a window: what is made once to draw it, and drawing it over what
//! lies under it.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::{Arc, OnceLock};

use be_lib_glass::{Glass, GlassPane, GlassSlab, Laid, Picture, REACH, SPILL, disjoint, pixels};
use be_lib_layers::Layer;
use be_lib_texture_quad::{Bound, Pipelines, Quad, Quads};
use be_lib_window_system::app::Waker;
use beui::native::{DrawAt, Region};
use beui::{Rect, pos2};

use super::{Shown, slabs};

/// Draws glass: makes what does so for each device the first time it is needed there, apart from
/// the frames, which show plain fills in its place until then.
#[derive(Default)]
pub(crate) struct Glazier {
    waker: RefCell<Option<Waker>>,
    made: RefCell<Vec<(wgpu::Device, Arc<OnceLock<Arc<Glass>>>)>>,
    /// How many of `made` are ready and were heard of.
    heard: Cell<usize>,
    pool: RefCell<Weak<Pool>>,
}

/// What frames with glass are drawn into. A frame holds one from when it is prepared until it is
/// painted, so one serves all windows, and there is none while no window shows glass.
#[derive(Default)]
struct Pool(RefCell<Vec<Picture>>);

impl Glazier {
    /// Wakes the window with `waker` once what draws glass is made.
    pub(crate) fn wakes(&self, waker: Waker) {
        self.waker.replace(Some(waker));
    }

    /// What draws glass on `device`, once it is made.
    pub(super) fn glass(
        &self,
        device: &wgpu::Device,
        display: &be_wasm_host::Display,
    ) -> Option<Arc<Glass>> {
        let mut made = self.made.borrow_mut();
        if let Some((_, glass)) = made.iter().find(|(on, _)| on == device) {
            return glass.get().cloned();
        }
        let glass = Arc::new(OnceLock::new());
        made.push((device.clone(), Arc::clone(&glass)));
        let (device, display) = (device.clone(), display.clone());
        let waker = self.waker.borrow().clone();
        std::thread::spawn(move || {
            let drawn = display.making(|cache| Glass::new(&device, cache));
            if glass.set(Arc::new(drawn)).is_ok()
                && let Some(waker) = waker
            {
                waker.wake();
            }
        });
        None
    }

    /// Whether more of it is made than when this was last asked.
    pub(crate) fn newly_ready(&self) -> bool {
        let made = self.made.borrow();
        let ready = made.iter().filter(|(_, glass)| glass.get().is_some());
        let ready = ready.count();
        self.heard.replace(ready) < ready
    }

    fn pool(&self) -> Rc<Pool> {
        let mut held = self.pool.borrow_mut();
        held.upgrade().unwrap_or_else(|| {
            let pool = Rc::default();
            *held = Rc::downgrade(&pool);
            pool
        })
    }

    /// How many bytes the pictures it draws into take.
    #[cfg(target_os = "linux")]
    pub(super) fn bytes(&self) -> u64 {
        let pool = self.pool.borrow().upgrade();
        pool.map_or(0, |pool| pool.0.borrow().iter().map(Picture::bytes).sum())
    }
}

/// What a window's drawing keeps while there is glass among its layers.
#[derive(Default)]
pub(crate) struct Glazed {
    pool: Option<Rc<Pool>>,
    /// The picture the frame prepared last is drawn into, until it is painted.
    picture: Option<Picture>,
    /// The slabs, laid for a window of these pixels at this scale, until one changes.
    laid: Option<(Laid, (u32, u32), f32)>,
    /// The quads between one slab and the next.
    runs: Vec<Quads>,
}

/// Something a window draws, bottom first.
pub(super) enum Step {
    Quad(Bound, Quad),
    /// The next slab of glass.
    Glass,
}

/// Where a step is drawn, in whole pixels, no part over another, and of glass how far around that
/// it shows what is behind it.
struct Area {
    drawn: Vec<Rect>,
    seen: Vec<Rect>,
}

fn sides(rect: Rect) -> [f32; 4] {
    [rect.min.x, rect.min.y, rect.max.x, rect.max.y]
}

/// Where each step of `steps`, whose glass is laid as `laid`, is drawn for `damage`, in whole pixels,
/// to show rightly in the window `whole`. A slab shows what is under it within `reach` of itself, so all
/// under it is drawn anew that far around where the slab is.
fn areas(steps: &[Step], laid: &Laid, damage: Region, whole: Rect, reach: f32) -> Vec<Area> {
    let mut drawn = damage;
    let mut slab = steps
        .iter()
        .filter(|step| matches!(step, Step::Glass))
        .count();
    let areas = steps.iter().rev().map(|step| {
        let within = disjoint(drawn.rects());
        let mut seen = Region::NOTHING;
        if let Step::Glass = step {
            slab -= 1;
            for part in laid.sees(slab) {
                for shown in within.iter().map(|drawn| drawn.intersect(*part)) {
                    if shown.is_positive() {
                        seen.add(pixels(shown.expand(reach), 1.0).intersect(whole));
                    }
                }
            }
        }
        drawn = drawn.union(seen);
        Area {
            drawn: within,
            seen: disjoint(seen.rects()),
        }
    });
    let mut areas: Vec<Area> = areas.collect();
    areas.reverse();
    areas
}

impl Glazed {
    /// Its slabs are no longer as they were laid.
    pub(super) fn moved(&mut self) {
        self.laid = None;
    }

    /// Draws `steps`, which show `layers`, bottom first into a picture, since glass is drawn over
    /// what is drawn so far. The quad of it that shows that is right within `at.damage`.
    pub(super) fn draw(
        &mut self,
        (glazier, glass): (&Glazier, &Glass),
        (pipelines, queue): (&Pipelines, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        steps: &[Step],
        layers: &[(Layer, Shown)],
        at: DrawAt,
    ) -> Step {
        let size = (at.screen.x as u32, at.screen.y as u32);
        let scale = at.pixels_per_point;
        let pool = self.pool.get_or_insert_with(|| glazier.pool());
        let held = self.picture.take().or_else(|| pool.0.borrow_mut().pop());
        let fits = held.filter(|picture| picture.holds(size) && glass.made(picture));
        let picture = self
            .picture
            .insert(fits.unwrap_or_else(|| glass.picture(size)));
        if self
            .laid
            .as_ref()
            .is_none_or(|(_, laid, at)| (*laid, *at) != (size, scale))
        {
            let slabs: Vec<GlassSlab> =
                slabs(layers).filter_map(|(layer, _)| slab(layer)).collect();
            self.laid = Some((glass.lay(&slabs, size, scale), size, scale));
        }
        let (laid, ..) = self.laid.as_ref().expect("the slabs are laid");
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32));
        let [left, top, right, bottom] = at.clip;
        let clip = Rect::from_min_max(pos2(left, top), pos2(right, bottom)).intersect(whole);
        let mut damage = Region::NOTHING;
        for part in at.damage.rects() {
            let part = pixels(part.intersect(clip), 1.0);
            if part.is_positive() {
                damage.add(part);
            }
        }
        let areas = areas(steps, laid, damage, whole, REACH * scale);
        if let Some(lowest) = areas.first() {
            glass.clear(encoder, picture, &lowest.drawn);
        }
        let mut areas = areas.iter();
        for (slab, run) in steps
            .split_inclusive(|step| matches!(step, Step::Glass))
            .enumerate()
        {
            let quads: Vec<(&Bound, Quad)> = run
                .iter()
                .filter_map(|step| match step {
                    Step::Quad(bound, quad) => Some((bound, quad)),
                    Step::Glass => None,
                })
                .zip(&mut areas)
                .flat_map(|((bound, quad), area)| {
                    let parts = area.drawn.iter().map(|part| sides(*part));
                    parts.map(move |clip| (bound, Quad { clip, ..*quad }))
                })
                .collect();
            if self.runs.len() == slab {
                self.runs.push(Quads::default());
            }
            let pixels = [picture.size().0 as f32, picture.size().1 as f32];
            self.runs[slab].prepare(pipelines, queue, be_lib_glass::FORMAT, pixels, quads);
            self.runs[slab].paint(&mut picture.pass(encoder));
            if let Some(Step::Glass) = run.last()
                && let Some(area) = areas.next()
            {
                glass.draw(encoder, picture, laid, slab, &area.drawn, &area.seen);
            }
        }
        let (width, height) = picture.size();
        let shown = Quad {
            rect: sides(whole),
            uv: [
                0.0,
                0.0,
                whole.max.x / width as f32,
                whole.max.y / height as f32,
            ],
            srgb_encoded: true,
            ..Quad::default()
        };
        Step::Quad(pipelines.bind(picture.texture()), shown)
    }

    /// The frame prepared last is painted, so its picture may serve another.
    pub(super) fn shown(&mut self) {
        if let (Some(pool), Some(picture)) = (&self.pool, self.picture.take()) {
            pool.0.borrow_mut().push(picture);
        }
    }
}

/// The glass that is `layer`, in the window's points, if it is glass and lies upright: turned, it
/// shows what fills its panes instead.
pub(super) fn slab(layer: &Layer) -> Option<GlassSlab> {
    let effect = layer.effect.as_ref()?;
    let (across, down) = (layer.transform.across(), layer.transform.down());
    let upright = across.y == 0.0 && down.x == 0.0 && across.x > 0.0 && down.y > 0.0;
    (effect.effect == be_lib_glass::NAME && upright).then(|| GlassSlab {
        panes: be_lib_glass::panes(layer.panes(be_lib_glass::NAME)).collect(),
        clip: layer.bounds(),
        opacity: layer.opacity.clamp(0.0, 1.0),
    })
}

/// `damage` under `layer`, and where it shows through it if it is glass, in the window's points.
pub(super) fn through_glass(damage: Region, layer: &Layer, pixels_per_point: f32) -> Region {
    let Some(slab) = slab(layer).filter(|_| !damage.is_empty()) else {
        return damage;
    };
    let mut shows = damage;
    for part in slab.sees(pixels_per_point) {
        let part = part.scaled(pixels_per_point.recip());
        for changed in damage.rects() {
            shows.add(part.intersect(changed.expand(REACH)));
        }
    }
    shows
}

/// Where the glass `layer`, which was `was`, looks different, in the window's points: around the
/// panes only one of them has. None if all of it may.
pub(super) fn changed_glass(was: &Layer, layer: &Layer) -> Option<Vec<Rect>> {
    let (old, new) = (slab(was)?, slab(layer)?);
    if (was.transform, old.opacity) != (layer.transform, new.opacity) {
        return None;
    }
    let only = |here: &[GlassPane], there: &[GlassPane], clip: Rect| -> Vec<Rect> {
        let changed = here.iter().filter(|pane| !there.contains(pane));
        let changed = changed.map(|pane| pane.rect.expand(SPILL).intersect(clip));
        changed.collect()
    };
    let clip = old.clip.union(new.clip);
    let mut parts = only(&old.panes, &new.panes, clip);
    parts.extend(only(&new.panes, &old.panes, clip));
    parts.extend(old.clip.subtract(&[new.clip]));
    parts.extend(new.clip.subtract(&[old.clip]));
    Some(parts)
}
