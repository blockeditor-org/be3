//! The glass among the layers of a window: what is made once to draw it, and drawing it over what
//! lies under it.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::{Arc, OnceLock};

use be_lib_glass::{
    Eye, Glass, GlassLook, GlassPane, GlassSlab, Laid, Picture, REACH, SPILL, disjoint, pixels,
};
use be_lib_layers::Layer;
use be_lib_texture_quad::{Bound, Pipelines, Quad, Quads};
use be_lib_ui_types::effect::EffectSlab;
use be_lib_window_system::app::Waker;
use beui::native::{DrawAt, Region};
use beui::{Rect, pos2};

use super::Shown;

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
struct Pool {
    free: RefCell<Vec<Picture>>,
    /// The pixels of each window that draws into them.
    windows: RefCell<Vec<Weak<Cell<(u32, u32)>>>>,
}

impl Pool {
    /// A picture of `glass`'s device for a frame of `size` pixels, the smallest one free if any
    /// holds that, letting go of those that no window needs any more.
    fn take(&self, glass: &Glass, size: (u32, u32)) -> Picture {
        let mut windows = self.windows.borrow_mut();
        windows.retain(|window| window.strong_count() > 0);
        let windows = windows.iter().filter_map(Weak::upgrade);
        let needed: Vec<(u32, u32)> = windows.map(|of| glass.rounded(of.get())).collect();
        let mut free = self.free.borrow_mut();
        free.retain(|free| glass.made(free) && needed.contains(&free.size()));
        let holding = free.iter().enumerate().filter(|(_, free)| free.holds(size));
        if let Some((at, _)) = holding.min_by_key(|(_, free)| free.bytes()) {
            return free.swap_remove(at);
        }
        let made = glass.picture(size);
        // It serves for those too.
        free.retain(|free| !made.holds(free.size()));
        made
    }
}

impl Glazier {
    /// Wakes the window with `waker` once what draws glass is made. Of the device a window had
    /// before, if one was lost, nothing is kept.
    pub(crate) fn wakes(&self, waker: Waker) {
        self.waker.replace(Some(waker));
        self.made.take();
        self.heard.take();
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
    pub(crate) fn bytes(&self) -> u64 {
        let pool = self.pool.borrow().upgrade();
        pool.map_or(0, |pool| {
            pool.free.borrow().iter().map(Picture::bytes).sum()
        })
    }
}

/// What a window's drawing keeps while there is glass among its layers.
#[derive(Default)]
pub(crate) struct Glazed {
    pool: Option<Rc<Pool>>,
    /// The window's pixels in the frame prepared last, which its pool goes by.
    size: Rc<Cell<(u32, u32)>>,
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

/// Where each step of `steps`, whose glass is laid as `laid`, is drawn for `damage`, in whole
/// pixels, to show rightly in the window `whole`. A slab shows what is under it within `reach` of
/// itself, so all under it is drawn anew that far around where the slab is.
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

    /// Takes a picture for a frame of `size` pixels, until it is `shown`.
    pub(crate) fn take(&mut self, glazier: &Glazier, glass: &Glass, size: (u32, u32)) {
        self.shown();
        let pool = self.pool.get_or_insert_with(|| {
            let pool = glazier.pool();
            pool.windows.borrow_mut().push(Rc::downgrade(&self.size));
            pool
        });
        self.size.set(size);
        self.picture = Some(pool.take(glass, size));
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
        self.take(glazier, glass, size);
        if self
            .laid
            .as_ref()
            .is_none_or(|(laid, of, at)| (*of, *at) != (size, scale) || !glass.laid(laid))
        {
            let eye = Eye {
                size: at.screen / scale,
                pixels_per_point: scale,
            };
            let slabs: Vec<GlassSlab> = layers
                .iter()
                .filter_map(|(layer, shown)| Some(shown.glass()?.of(layer, eye).slab.clone()))
                .collect();
            self.laid = Some((glass.lay(&slabs, size, scale), size, scale));
        }
        let (laid, ..) = self.laid.as_ref().expect("the slabs are laid");
        let picture = self.picture.as_ref().expect("a picture is taken");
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
    pub(crate) fn shown(&mut self) {
        if let (Some(pool), Some(picture)) = (&self.pool, self.picture.take()) {
            pool.free.borrow_mut().push(picture);
        }
    }
}

/// Whether `layer` is glass and lies upright. Turned, or with a pane whose parameters are no look, it
/// shows what fills its panes instead.
pub(crate) fn is_glass(layer: &Layer) -> bool {
    let (across, down) = (layer.transform.across(), layer.transform.down());
    let upright = across.y == 0.0 && down.x == 0.0 && across.x > 0.0 && down.y > 0.0;
    let glass = layer
        .effect
        .as_ref()
        .filter(|slab| slab.effect == be_lib_glass::NAME);
    let looks = |slab: &EffectSlab| {
        let mut panes = slab.panes.iter();
        panes.all(|pane| GlassLook::of(&pane.params).is_some())
    };
    upright && glass.is_some_and(looks)
}

/// `clip`, which shows panes within `bounds`, with room for the sides of those it doesn't cut off.
fn with_sides(clip: Rect, bounds: Rect, eye: Eye) -> Rect {
    let seen = eye.sees(bounds);
    let low = |clip: f32, pane: f32, seen: f32| if clip <= pane { clip.min(seen) } else { clip };
    let high = |clip: f32, pane: f32, seen: f32| if clip >= pane { clip.max(seen) } else { clip };
    Rect::from_min_max(
        pos2(
            low(clip.min.x, bounds.min.x, seen.min.x),
            low(clip.min.y, bounds.min.y, seen.min.y),
        ),
        pos2(
            high(clip.max.x, bounds.max.x, seen.max.x),
            high(clip.max.y, bounds.max.y, seen.max.y),
        ),
    )
}

/// The glass of a layer that `is_glass`, read from its panes once, the first time it is asked for.
#[derive(Clone, Default)]
pub(crate) struct Cut(Rc<OnceCell<Slabbed>>);

/// A layer's glass, in the window's points.
struct Slabbed {
    slab: GlassSlab,
    /// Where what is under it shows through it to this eye.
    sees: Vec<Rect>,
    eye: Eye,
}

impl Cut {
    fn of(&self, layer: &Layer, eye: Eye) -> &Slabbed {
        self.0.get_or_init(|| {
            let panes = be_lib_glass::panes(layer.panes(be_lib_glass::NAME));
            let mut slab = GlassSlab {
                hang: be_lib_glass::hang(&panes),
                panes,
                clip: layer.bounds(),
                opacity: layer.opacity.clamp(0.0, 1.0),
            };
            slab.clip = with_sides(slab.clip, slab.bounds(), eye);
            let scale = eye.pixels_per_point.recip();
            Slabbed {
                sees: slab
                    .sees(eye)
                    .iter()
                    .map(|part| part.scaled(scale))
                    .collect(),
                slab,
                eye,
            }
        })
    }

    /// Whether it is as `eye` sees it, as far as it is of any yet.
    pub(super) fn fits(&self, eye: Eye) -> bool {
        self.0.get().is_none_or(|cut| cut.eye == eye)
    }

    /// All that shows of it, in the window's points.
    pub(super) fn bounds(&self, layer: &Layer, eye: Eye) -> Rect {
        self.of(layer, eye).slab.clip
    }
}

/// `damage` under the glass `layer`, and where it shows through it, in the window's points.
pub(super) fn through_glass(damage: Region, layer: &Layer, glass: &Cut, eye: Eye) -> Region {
    if damage.is_empty() {
        return damage;
    }
    let mut shows = damage;
    for part in &glass.of(layer, eye).sees {
        for changed in damage.rects() {
            shows.add(part.intersect(changed.expand(REACH)));
        }
    }
    shows
}

/// Where the glass `layer`, which was `was`, looks different, in the window's points: around the
/// panes only one of them has, and where glass over it sees it in place of what is further away,
/// which it does within all its panes' bounds. None if all of it may, as when it hangs higher or its
/// most frost changes: that is what all its frost is read at once for.
pub(super) fn changed_glass(
    (was, old): (&Layer, &Cut),
    (layer, new): (&Layer, &Cut),
    eye: Eye,
) -> Option<Vec<Rect>> {
    let (old, new) = (&old.of(was, eye).slab, &new.of(layer, eye).slab);
    let frost = |slab: &GlassSlab| {
        slab.panes
            .iter()
            .map(|pane| pane.look.frost)
            .fold(0.0, f32::max)
    };
    let whole = |layer: &Layer, slab: &GlassSlab| {
        let frost = frost(slab);
        (layer.transform, slab.opacity, slab.hang, frost)
    };
    if whole(was, old) != whole(layer, new) {
        return None;
    }
    let only = |here: &[GlassPane], there: &[GlassPane], clip: Rect| -> Vec<Rect> {
        let changed = here.iter().filter(|pane| !there.contains(pane));
        let changed = changed.map(|pane| eye.sees(pane.rect).expand(SPILL).intersect(clip));
        changed.collect()
    };
    let clip = old.clip.union(new.clip);
    let mut parts = only(&old.panes, &new.panes, clip);
    parts.extend(only(&new.panes, &old.panes, clip));
    parts.extend(old.clip.subtract(&[new.clip]));
    parts.extend(new.clip.subtract(&[old.clip]));
    parts.extend(old.bounds().subtract(&[new.bounds()]));
    parts.extend(new.bounds().subtract(&[old.bounds()]));
    Some(parts)
}
