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

use super::{Changed, Shown};

/// Draws glass: makes what does so for each device the first time it is needed there, apart from
/// the frames, which show plain fills in its place until then.
#[derive(Default)]
pub(crate) struct Glazier {
    waker: RefCell<Option<Waker>>,
    made: RefCell<Vec<(wgpu::Device, Arc<OnceLock<Arc<Made>>>)>>,
    /// How many of `made` are ready and were heard of.
    heard: Cell<usize>,
    pool: RefCell<Weak<Pool>>,
}

/// What draws glass on one device, whole, so that the first frame that shows some makes nothing.
pub(super) struct Made {
    pub(super) glass: Glass,
    /// Draws what lies under and on the glass into its picture.
    pub(super) quads: wgpu::RenderPipeline,
}

/// What frames with glass are drawn into. A frame holds one from when it is prepared until it is
/// painted, so one serves all windows, and there is none while no window shows glass.
#[derive(Default)]
struct Pool {
    /// Each with the window that drew into it last.
    free: RefCell<Vec<(Picture, Weak<Cell<(u32, u32)>>)>>,
    /// The pixels of each window that draws into them.
    windows: RefCell<Vec<Weak<Cell<(u32, u32)>>>>,
}

impl Pool {
    /// A picture of `glass`'s device for a frame of `size` pixels of `window`, letting go of those
    /// that no window needs any more: the one that window drew into last, which it says, if no other
    /// has since, or the smallest one free if any holds that.
    fn take(
        &self,
        glass: &Glass,
        size: (u32, u32),
        window: &Rc<Cell<(u32, u32)>>,
    ) -> (Picture, bool) {
        let mut windows = self.windows.borrow_mut();
        windows.retain(|window| window.strong_count() > 0);
        let windows = windows.iter().filter_map(Weak::upgrade);
        let needed: Vec<(u32, u32)> = windows.map(|of| glass.rounded(of.get())).collect();
        let mut free = self.free.borrow_mut();
        free.retain(|(free, _)| glass.made(free) && needed.contains(&free.size()));
        let own = |last: &Weak<_>| last.as_ptr() == Rc::as_ptr(window);
        let holding = free.iter().enumerate();
        let holding = holding.filter(|(_, (free, _))| free.holds(size));
        if let Some((at, _)) = holding.min_by_key(|(_, (free, last))| (!own(last), free.bytes())) {
            let (picture, last) = free.swap_remove(at);
            return (picture, own(&last));
        }
        let made = glass.picture(size);
        // It serves for those too.
        free.retain(|(free, _)| !made.holds(free.size()));
        (made, false)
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
    ) -> Option<Arc<Made>> {
        let mut made = self.made.borrow_mut();
        if let Some((_, glass)) = made.iter().find(|(on, _)| on == device) {
            return glass.get().cloned();
        }
        let glass = Arc::new(OnceLock::new());
        made.push((device.clone(), Arc::clone(&glass)));
        let (device, display) = (device.clone(), display.clone());
        let waker = self.waker.borrow().clone();
        std::thread::spawn(move || {
            let drawn = Made {
                glass: display.making(|cache| Glass::new(&device, cache)),
                quads: Pipelines::new(&device)
                    .pipeline_by(be_lib_glass::FORMAT, |make| display.making(make)),
            };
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

    /// Whether some of it is still being made, or was since a frame last asked (`newly_ready`).
    pub(crate) fn making(&self) -> bool {
        self.heard.get() < self.made.borrow().len()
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
            let free = pool.free.borrow();
            free.iter().map(|(free, _)| free.bytes()).sum()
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
    /// What the picture keeps of the frame prepared last, unless its slabs moved since.
    kept: Option<Kept>,
    /// Where what is under the topmost slab changed since, in the window's points, and where that
    /// or the slab did.
    changed: (Region, Region),
    /// What the frame prepared last was for the topmost slab, and how many in a row were.
    row: (Frame, u32),
    /// How many pixels it has drawn of what lies under its topmost slab, and of that slab.
    pub(crate) drew: (u64, u64),
}

/// How many frames of one kind follow each other before what they need is kept whole for more:
/// drawing or keeping all of it costs more than one frame saves, and frames that alternate would
/// pay for it again and again.
const FEW: u32 = 3;

/// What a frame changed, for the topmost slab.
#[derive(Clone, Copy, Default, PartialEq)]
enum Frame {
    /// Neither the slab nor what shows through it, as when what lies on it scrolls.
    Rests,
    /// The slab alone.
    Moves,
    /// What lies under it, or nothing is kept to tell.
    #[default]
    Other,
}

/// What a picture keeps (`Glass::keep`) of what lies under the topmost slab.
struct Kept {
    /// The pixels of the frame it is of, and their scale.
    of: ((u32, u32), f32),
    /// The topmost slab that showed.
    slab: usize,
    /// With the slab.
    glazed: bool,
    /// Where it keeps none, in whole pixels, no part over another.
    stale: Vec<Rect>,
}

impl Kept {
    /// It with `areas` stale, and what it holds of `kept` anew.
    fn but(self, areas: Vec<Rect>, kept: &[Rect]) -> Self {
        let stale: Vec<Rect> = self.stale.into_iter().chain(areas).collect();
        let stale = without(&disjoint(&stale), kept);
        // More than it is does no harm, and a list that grows would.
        let stale = match stale.len() > Region::MOST {
            true => {
                let mut region = Region::NOTHING;
                stale.iter().for_each(|part| region.add(*part));
                region.rects().to_vec()
            }
            false => stale,
        };
        Self {
            stale: disjoint(&stale),
            ..self
        }
    }
}

/// How many pixels `parts` have, whole ones, no part over another.
fn pixels_in(parts: &[Rect]) -> u64 {
    let pixels = |part: &Rect| u64::from(part.width() as u32) * u64::from(part.height() as u32);
    parts.iter().map(pixels).sum()
}

/// Something a window draws, bottom first.
pub(super) enum Step {
    Quad(Bound, Quad),
    /// The slab of glass laid at this place among all of the window's.
    Glass(usize),
}

/// Where a step is drawn, in whole pixels, no part over another, and of glass how far around that
/// it shows what is behind it.
struct Area {
    drawn: Vec<Rect>,
    seen: Vec<Rect>,
}

/// The eye that sees what is drawn `at`.
pub(super) fn seen_by(at: DrawAt) -> Eye {
    Eye {
        size: at.screen / at.pixels_per_point,
        pixels_per_point: at.pixels_per_point,
    }
}

fn sides(rect: Rect) -> [f32; 4] {
    [rect.min.x, rect.min.y, rect.max.x, rect.max.y]
}

/// Where each step of `steps`, whose glass is laid as `laid`, is drawn for `damage`, in whole
/// pixels and no part over another, to show rightly in the window `whole`. A slab shows what is
/// under it within `reach` of itself, so all under it is drawn anew that far around where the slab
/// is.
fn areas(steps: &[Step], laid: &Laid, damage: &[Rect], whole: Rect, reach: f32) -> Vec<Area> {
    let mut drawn = Region::NOTHING;
    damage.iter().for_each(|part| drawn.add(*part));
    let areas = steps.iter().rev().map(|step| {
        let within = disjoint(drawn.rects());
        let mut seen = Region::NOTHING;
        if let Step::Glass(slab) = step {
            for part in laid.sees(*slab) {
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
    /// Its slabs are no longer as they were laid, or what lies under them may be another altogether.
    pub(super) fn moved(&mut self) {
        self.laid = None;
        self.kept = None;
    }

    /// It keeps nothing while no slab shows.
    pub(super) fn forget(&mut self) {
        *self = Self {
            drew: self.drew,
            ..Self::default()
        };
    }

    /// The layers `changed`, but the slabs are as they were laid, or `all` of them but the topmost.
    pub(super) fn changed(&mut self, changed: &Changed, all: bool) {
        let (under, glazed) = self.changed;
        self.changed = (under.union(changed.under), glazed.union(changed.glazed));
        if !all {
            self.laid = None;
        }
    }

    /// Takes a picture for a frame of `size` pixels, until it is `shown`: says whether it is the one
    /// it drew into last, as it left it.
    pub(crate) fn take(&mut self, glazier: &Glazier, glass: &Glass, size: (u32, u32)) -> bool {
        self.shown();
        let pool = self.pool.get_or_insert_with(|| {
            let pool = glazier.pool();
            pool.windows.borrow_mut().push(Rc::downgrade(&self.size));
            pool
        });
        self.size.set(size);
        let (picture, same) = pool.take(glass, size, &self.size);
        self.picture = Some(picture);
        same
    }

    /// Draws `steps`, which show `layers`, bottom first into a picture, since glass is drawn over
    /// what is drawn so far. The quad of it that shows that is right within `at.damage`.
    ///
    /// What lies under the topmost slab is kept, and once a few frames (`FEW`) changed neither, with
    /// the slab. So a list scrolled on still glass draws neither the glass anew nor what is under it,
    /// and a sheet of glass that moves over a still page draws the glass alone.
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
        let same = self.take(glazier, glass, size);
        let fits = |(laid, of, at): &(Laid, (u32, u32), f32)| {
            (*of, *at) == (size, scale) && glass.laid(laid)
        };
        if self.laid.as_ref().is_some_and(|laid| !fits(laid)) {
            self.moved();
        }
        let (laid, ..) = self.laid.get_or_insert_with(|| {
            let eye = seen_by(at);
            let slabs: Vec<GlassSlab> = layers
                .iter()
                .filter_map(|(layer, shown)| Some(shown.glass()?.of(layer, eye).slab.clone()))
                .collect();
            (glass.lay(&slabs, size, scale), size, scale)
        });
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32));
        let mut canvas = Canvas {
            glass,
            pipelines,
            queue,
            encoder,
            picture: self.picture.as_ref().expect("a picture is taken"),
            laid,
            runs: &mut self.runs,
            whole,
            reach: REACH * scale,
        };
        let [left, top, right, bottom] = at.clip;
        let clip = Rect::from_min_max(pos2(left, top), pos2(right, bottom)).intersect(whole);
        let within = |parts: &Region, clip: Rect, scale: f32| {
            let parts = parts.rects().iter();
            let parts = parts.map(|part| pixels(part.scaled(scale).intersect(clip), 1.0));
            disjoint(&parts.filter(Rect::is_positive).collect::<Vec<_>>())
        };
        let damage = within(&at.damage, clip, 1.0);
        let (under, glazed) = std::mem::take(&mut self.changed);
        let [under, glazed] = [under, glazed].map(|changed| within(&changed, whole, scale));

        let slabs = steps.iter().enumerate();
        let slabs = slabs.filter_map(|(at, step)| match step {
            Step::Glass(slab) => Some((at, *slab)),
            Step::Quad(..) => None,
        });
        let over = slabs.clone().count();
        let (topmost, slab) = slabs.last().expect("a slab is among the steps");
        let slabs = &steps[..=topmost];
        let of = (size, scale);
        let known = self
            .kept
            .take()
            .filter(|kept| same && kept.of == of && kept.slab == slab);
        let rests = known.is_some() && shared(&damage, &glazed).is_empty();
        let known = known.filter(|kept| rests || !kept.glazed);
        let frame = match rests {
            true => Frame::Rests,
            false if known.is_some() && shared(&damage, &under).is_empty() => Frame::Moves,
            false => Frame::Other,
        };
        let before = if self.row.0 == frame { self.row.1 } else { 0 };
        self.row = (frame, before.saturating_add(1));
        let goes_on = before >= FEW;
        let nothing = |glazed| Kept {
            of,
            slab,
            glazed,
            stale: vec![whole],
        };
        let mut kept = known.unwrap_or_else(|| nothing(false));
        let changed = if kept.glazed { glazed } else { under.clone() };
        kept = kept.but(changed, &[]);
        self.kept = Some(if kept.glazed {
            let (anew, spoilt) = canvas.lacking(slabs, &damage, &kept.stale);
            self.drew.0 += pixels_in(&anew);
            self.drew.1 += pixels_in(&anew);
            canvas.put_back(&without(&damage, &anew));
            canvas.keep(&anew);
            kept.but(spoilt, &anew)
        } else {
            let areas = canvas.areas(slabs, &damage);
            let seen = areas.last().map_or(&[][..], |area| &area.seen);
            let moves = frame == Frame::Moves;
            let wanted: Vec<Rect> = damage.iter().chain(seen).copied().collect();
            let mut wanted = disjoint(&wanted);
            // One that goes on moving soon shows the rest of what is under it too.
            if moves && goes_on && !shared(&wanted, &kept.stale).is_empty() {
                wanted = vec![whole];
            }
            let (anew, spoilt) = canvas.lacking(&steps[..topmost], &wanted, &kept.stale);
            // While what is under it changes, more than the slab reads would only cost a copy.
            let keeps = if moves {
                anew.clone()
            } else {
                shared(&anew, seen)
            };
            canvas.keep(&keeps);
            canvas.put_back(&without(&damage, &anew));
            let kept = kept.but(spoilt, &keeps);
            canvas.slab(slab, &damage, seen);
            self.drew.0 += pixels_in(&anew);
            self.drew.1 += pixels_in(&damage);
            if rests && goes_on {
                canvas.keep(&damage);
                nothing(true).but(Vec::new(), &damage)
            } else {
                kept
            }
        });
        canvas.quads(over, &steps[topmost + 1..], |_| &damage);
        let picture = canvas.picture;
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
            let left = (picture, Rc::downgrade(&self.size));
            pool.free.borrow_mut().push(left);
        }
    }
}

/// The picture a frame's steps are drawn into.
struct Canvas<'a> {
    glass: &'a Glass,
    pipelines: &'a Pipelines,
    queue: &'a wgpu::Queue,
    encoder: &'a mut wgpu::CommandEncoder,
    picture: &'a Picture,
    laid: &'a Laid,
    runs: &'a mut Vec<Quads>,
    whole: Rect,
    reach: f32,
}

impl Canvas<'_> {
    fn areas(&self, steps: &[Step], shown: &[Rect]) -> Vec<Area> {
        areas(steps, self.laid, shown, self.whole, self.reach)
    }

    /// Draws `steps`, the lowest of the frame, wherever `wanted` is `stale`, and says where that is
    /// and where it spoilt what was kept.
    fn lacking(
        &mut self,
        steps: &[Step],
        wanted: &[Rect],
        stale: &[Rect],
    ) -> (Vec<Rect>, Vec<Rect>) {
        let spoilt = |areas: &[Area]| -> Vec<Rect> {
            areas.iter().flat_map(|area| area.seen.clone()).collect()
        };
        let mut anew = shared(wanted, stale);
        if anew.is_empty() {
            return (anew, Vec::new());
        }
        let mut areas = self.areas(steps, &anew);
        if !shared(&spoilt(&areas), &without(wanted, &anew)).is_empty() {
            anew = wanted.to_vec();
            areas = self.areas(steps, &anew);
        }
        // Where glass is the lowest, it shows that there is nothing under it.
        let lowest = areas
            .first()
            .map_or([&anew, &[][..]], |area| [&area.drawn, &area.seen]);
        for cleared in lowest {
            self.glass.clear(self.encoder, self.picture, cleared);
        }
        let mut from = 0;
        let runs = steps.split_inclusive(|step| matches!(step, Step::Glass(_)));
        for (run, steps) in runs.enumerate() {
            let within = &areas[from..from + steps.len()];
            self.quads(run, steps, |at| &within[at].drawn);
            if let (Some(Step::Glass(slab)), Some(area)) = (steps.last(), within.last()) {
                self.keep(&area.seen);
                self.slab(*slab, &area.drawn, &area.seen);
            }
            from += steps.len();
        }
        (anew, spoilt(&areas))
    }

    /// Draws the quads of `steps`, each `within` its areas: run `run` of them in this frame.
    fn quads<'b>(&mut self, run: usize, steps: &[Step], within: impl Fn(usize) -> &'b [Rect]) {
        while self.runs.len() <= run {
            self.runs.push(Quads::default());
        }
        let quads = steps
            .iter()
            .enumerate()
            .filter_map(|(at, step)| match step {
                Step::Quad(bound, quad) => Some((bound, quad, within(at))),
                Step::Glass(_) => None,
            });
        let clipped = quads.flat_map(|(bound, quad, within)| {
            within.iter().map(move |part| {
                let clip = sides(*part);
                (bound, Quad { clip, ..*quad })
            })
        });
        let mut clipped = clipped.peekable();
        if clipped.peek().is_none() {
            return;
        }
        let (width, height) = self.picture.size();
        self.runs[run].prepare(
            self.pipelines,
            self.queue,
            be_lib_glass::FORMAT,
            [width as f32, height as f32],
            clipped,
        );
        self.runs[run].paint(&mut self.picture.pass(self.encoder));
    }

    fn slab(&mut self, slab: usize, shown: &[Rect], seen: &[Rect]) {
        let (picture, laid) = (self.picture, self.laid);
        self.glass
            .draw(self.encoder, picture, laid, slab, shown, seen);
    }

    fn keep(&mut self, areas: &[Rect]) {
        self.glass.keep(self.encoder, self.picture, areas);
    }

    fn put_back(&mut self, areas: &[Rect]) {
        self.glass.put_back(self.encoder, self.picture, areas);
    }
}

/// Where both `these` and `those` are, of which neither has a part over another.
fn shared(these: &[Rect], those: &[Rect]) -> Vec<Rect> {
    let both = |this: &Rect| those.iter().map(|that| that.intersect(*this)).collect();
    let both: Vec<Rect> = these
        .iter()
        .flat_map(|this| -> Vec<Rect> { both(this) })
        .collect();
    both.into_iter().filter(Rect::is_positive).collect()
}

fn without(these: &[Rect], those: &[Rect]) -> Vec<Rect> {
    these.iter().flat_map(|this| this.subtract(those)).collect()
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

    /// Whether `eye` sees any of it: a sheet's has yet to come in as it starts to rise, clipped to
    /// nothing.
    pub(super) fn shows(&self, layer: &Layer, eye: Eye) -> bool {
        layer.clip.is_positive() && self.of(layer, eye).slab.shows(eye)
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
        let changed = changed.map(|pane| pane.seen(eye).expand(SPILL).intersect(clip));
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
