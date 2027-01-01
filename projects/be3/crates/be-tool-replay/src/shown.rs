//! The window frame by frame, as the host put each together: every layer where the root's recording
//! says that frame had it, painted as its guest had painted the very present it showed.

use std::{collections::BTreeMap, ops::RangeInclusive, rc::Rc, time::Duration};

use be_host_recorder::{Archive, Frame, Header, Placed, Recorded, Replay, frames};
use be_lib_layers::Layer;
use be_wasm_ops::OpId;
use be_wasm_root_api::{frames::WindowSize, paintings::WholeWindow};
use beui_paint_format::Painting;

use crate::{
    Modules, module, painting, whole,
    window::{Of, Painted, put_together, root_of},
};

/// A frame and what it showed.
pub struct Pictured {
    /// Its number among those recorded, from 1, as `places` lists them.
    pub number: usize,
    pub frame: Frame,
    pub painting: Painting,
}

/// The apps, each played once, from when a frame first shows it.
struct Apps<'a> {
    archive: &'a mut Archive,
    modules: &'a Modules,
    of: &'a [Recorded],
    /// The presents the frames show of each, and the last frame that shows each.
    needed: BTreeMap<OpId, BTreeMap<u64, usize>>,
    playing: BTreeMap<OpId, Result<Playing, String>>,
}

impl Apps<'_> {
    /// What `does` answers of the app in `instance`, if it plays: once that fails, it plays no more.
    fn with<T>(
        &mut self,
        instance: OpId,
        does: impl FnOnce(&mut Playing) -> Result<T, String>,
    ) -> Option<T> {
        let playing = self.playing.entry(instance).or_insert_with(|| {
            let app = self.of.iter().find(|app| app.path == [instance]);
            let app = app.ok_or("it is not in the report")?;
            let needed = self.needed.get(&instance).cloned().unwrap_or_default();
            Playing::load(self.archive, app, self.modules, needed)
        });
        match does(playing.as_mut().ok()?) {
            Ok(done) => Some(done),
            Err(why) => {
                *playing = Err(why);
                None
            }
        }
    }

    /// Those that could not be replayed, and why.
    fn missing(self) -> Vec<String> {
        let failed = self.playing.into_iter();
        let failed = failed.filter_map(|(instance, app)| {
            let named = self.of.iter().find(|app| app.path == [instance]);
            let named = named.map_or("an app", |app| &app.guest);
            Some(format!("{named}: {}", app.err()?))
        });
        failed.collect()
    }
}

/// An app, kept as it was at the presents the frames showed.
struct Playing {
    replay: Replay,
    /// When it began, as the root's (`Header::at`).
    began: Duration,
    /// How many times it has presented, and the presents that are needed, as `Apps::needed`.
    presents: u64,
    needed: BTreeMap<u64, usize>,
    kept: BTreeMap<u64, Painted>,
    /// What it paints where it stands, once asked.
    now: Option<Painted>,
    ended: bool,
}

impl Playing {
    fn load(
        archive: &mut Archive,
        app: &Recorded,
        modules: &Modules,
        needed: BTreeMap<u64, usize>,
    ) -> Result<Self, String> {
        let recording = archive.recording(app)?.recording;
        let header = Header::read(&recording)?;
        let module = module(&recording, None, modules)?;
        let mut playing = Self {
            replay: Replay::load(recording, &module, |identity| modules.find(identity))?,
            began: header.at,
            presents: header.presents,
            needed,
            kept: BTreeMap::new(),
            now: None,
            ended: false,
        };
        // A present from before its recording is what it paints as that begins.
        playing.keep(0..=header.presents)?;
        Ok(playing)
    }

    /// Keeps what it paints now for those of `presents` that are needed.
    fn keep(&mut self, presents: RangeInclusive<u64>) -> Result<(), String> {
        let needed = self.needed.keys().filter(|at| presents.contains(at));
        let presented: Vec<u64> = needed.copied().collect();
        if !presented.is_empty() {
            let painted = self.paints()?;
            let painted = presented.into_iter().map(|at| (at, Rc::clone(&painted)));
            self.kept.extend(painted);
        }
        Ok(())
    }

    fn paints(&mut self) -> Result<Painted, String> {
        if let Some(now) = &self.now {
            return Ok(Rc::clone(now));
        }
        let painted = Rc::new(painting::painted(self.replay.aside()?)?);
        self.now = Some(Rc::clone(&painted));
        Ok(painted)
    }

    fn step(&mut self) -> Result<(), String> {
        let Some(step) = self.replay.step()?.filter(whole) else {
            self.ended = true;
            return Ok(());
        };
        self.now = None;
        let before = self.presents;
        self.presents += step.presents();
        self.keep(before + 1..=self.presents)
    }

    /// What it had painted at its present `at`.
    fn at_present(&mut self, at: u64) -> Result<Painted, String> {
        loop {
            if let Some(painted) = self.kept.get(&at) {
                return Ok(Rc::clone(painted));
            }
            if self.ended {
                return Err(format!("its recording ends before its present {at}"));
            }
            self.step()?;
        }
    }

    /// What it had painted by `at`, as the root's clock has it, or paints now if that is past.
    fn at_time(&mut self, at: Duration) -> Result<Painted, String> {
        let at = at.saturating_sub(self.began);
        while !self.ended && self.replay.next_at()?.is_some_and(|next| next <= at) {
            self.step()?;
        }
        self.paints()
    }
}

/// Hands `each` every frame `guests` showed from the first to the second of `between`, since the
/// root began, and the one each window showed at the first, and answers the apps that could not be
/// replayed, each an empty box where it showed, and why. Each guest is played once.
pub fn shown(
    archive: &mut Archive,
    guests: &[Recorded],
    modules: &Modules,
    between: (Duration, Duration),
    mut each: impl FnMut(Pictured) -> Result<(), String>,
) -> Result<Vec<String>, String> {
    let (root, apps) = root_of(guests)?;
    let recording = archive.recording(root)?.recording;
    let began = Header::read(&recording)?.at;
    let all: Vec<(usize, Frame)> = (1..).zip(frames(&recording)?).collect();
    let wanted = within(&all, between);

    let mut needed: BTreeMap<OpId, BTreeMap<u64, usize>> = BTreeMap::new();
    for (number, frame) in &wanted {
        for layer in &frame.layers {
            if let (Some(instance), Some(present)) = (layer.surface.instance(), layer.present) {
                needed.entry(instance).or_default().insert(present, *number);
            }
        }
    }
    let mut playing = Apps {
        archive,
        modules,
        of: apps,
        needed,
        playing: BTreeMap::new(),
    };

    let module = module(&recording, None, modules)?;
    let mut root = Replay::load(recording, &module, |identity| modules.find(identity))?;
    let (mut steps, mut window) = (0, None);
    for (number, frame) in wanted {
        while steps < frame.steps {
            let step = root.step()?;
            step.ok_or("the root's recording ends before its window's")?;
            steps += 1;
            window = None;
        }
        let of = match &window {
            Some(window) => window,
            None => window.insert(painting::window(root.aside()?)?),
        };
        let painted = pictured(frame, began, of, &mut playing)?;
        each(Pictured {
            number: *number,
            frame: frame.clone(),
            painting: painted,
        })?;
        for app in playing.playing.values_mut().flatten() {
            // What no later frame shows goes.
            app.kept.retain(|present, _| app.needed[present] > *number);
        }
    }
    Ok(playing.missing())
}

/// Those of `all`, numbered, that a window showed at some time of `between`.
pub(crate) fn within(
    all: &[(usize, Frame)],
    (from, to): (Duration, Duration),
) -> Vec<&(usize, Frame)> {
    let wanted = all.iter().enumerate().filter(|(at, (_, frame))| {
        let mut later = all[at + 1..].iter().map(|(_, later)| later);
        let next = later.find(|later| later.window == frame.window);
        let until = frame.closed.or(next.map(|next| next.at));
        frame.at <= to && until.is_none_or(|until| until > from)
    });
    wanted.map(|(_, frame)| frame).collect()
}

/// What `frame` showed of `root` and its apps, `playing` as that had `began`.
fn pictured(
    frame: &Frame,
    began: Duration,
    root: &WholeWindow,
    playing: &mut Apps<'_>,
) -> Result<Painting, String> {
    let layers = frame.layers.iter().map(|layer| as_layer(layer)).collect();
    let [width, height] = frame.size;
    let size = WindowSize {
        width,
        height,
        pixels_per_point: frame.pixels_per_point,
    };
    put_together(root, layers, (size, frame.background), |of| {
        let present = match of {
            Of::Layer(_, id) => {
                let layer = frame.layers.iter().find(|layer| layer.id == id)?;
                layer.present
            }
            Of::Pictures(_) => None,
        };
        playing.with(of.instance(), |app| match present {
            Some(present) => app.at_present(present),
            None => app.at_time(began + frame.at),
        })
    })
}

fn as_layer(placed: &Placed) -> Layer {
    Layer {
        id: placed.id,
        surface: placed.surface,
        size: placed.size,
        transform: placed.transform,
        clip: placed.clip,
        corner_radii: placed.corner_radii,
        opacity: placed.opacity,
        fill: placed.fill,
        effect: placed.effect.clone(),
        shown: true,
        held: placed.held,
        keeps_finger: false,
        input: Default::default(),
    }
}
