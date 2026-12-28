//! Frame pacing and settling: when a host asks an app for a frame, how long it waits for the
//! answers before drawing its own, and which app waits for another's layout
//! (projects/be3/guides/apps/runtime.md, Frames and pacing). `Pacing`'s times are the host's frame clock,
//! which a driven host may stop; `FrameClock`'s are real time, which the host reads (a
//! `Duration` since an origin of its choosing) and interprets, so the library reads no clock.

use std::{collections::VecDeque, hash::Hash, time::Duration};

use be_lib_stable_hash::HashSet;

/// How long a frame asked for may go unanswered before the host asks again.
pub const FRAME_TIMEOUT: Duration = Duration::from_secs(1);
/// How many frames in a row an app may say its input is still waiting (`input-waiting`) before
/// the host counts one as answering it all the same, so an app that always says so cannot hold
/// a press's answer for ever.
pub const INPUT_WAITING_FRAMES: u32 = 4;
/// How long settling waits while a driven host's clock is stopped (projects/be3/guides/running/drive.md), so
/// a slow machine never changes which frame shows an answer.
pub const STOPPED_CLOCK_FRAME_BUDGET: Duration = Duration::from_secs(10);
const UNKNOWN_REFRESH: Duration = Duration::from_micros(16_667);
const UNMEASURED_COMPOSITE: Duration = Duration::from_millis(4);
const SUBMIT_MARGIN: Duration = Duration::from_millis(1);
const REMEMBERED_COMPOSITES: usize = 16;
/// How many of the last 16 frames asked of an app come too late before the host shows each a frame
/// later (`Pacing::shows_earlier`).
const MISSES: u32 = 3;

/// One app's frames: whether it needs one, when it was asked and answered, and when it wants
/// the next.
#[derive(Default)]
pub struct Pacing {
    needed: bool,
    animating: bool,
    paint_at: Option<Duration>,
    drawn_at: Duration,
    requested_at: Option<Duration>,
    animated: u64,
    asked_in: u64,
    painting: bool,
    needed_again: bool,
    /// Frames asked of the app and answered by it, so the host can tell when the app has drawn
    /// a frame that took input it sent: the first answer to a request made after it. A frame
    /// that says it has not taken in all its input yet (`input-waiting`) does not count as
    /// answered, for up to `INPUT_WAITING_FRAMES` in a row.
    asked: u64,
    answered: u64,
    /// The frames in a row that said their input was still waiting.
    waiting: u32,
    /// Its pictures come too late for the host frames that ask for them, so each host frame shows
    /// the one asked for in the frame before (`shows_earlier`).
    behind: bool,
    /// Which of the last frames asked for came too late for the host frame that asked, a bit each,
    /// the last lowest.
    missed: u16,
    /// It presented since the host's last frame began.
    came: bool,
    /// The host frame, by its time, that went on without waiting for the one it asked for.
    let_go: Option<Duration>,
    /// The host's last frame, by its time, and whether it shows the picture before.
    began: Option<(Duration, bool)>,
    /// Its picture came since a host frame last ended, and the last frame that showed one new.
    fresh: bool,
    shown_in: Option<Duration>,
    /// The host's last frame showed the picture it asked for.
    own_shown: bool,
    /// The host frame, by its time, that has a picture due and could not ask for it yet, as the app
    /// had input to take in first (`Ask::AfterInput`).
    held_by_input: Option<Duration>,
    /// The frame in flight was asked for since the host's last frame, for the time of that
    /// (`asked_ahead`).
    ahead: bool,
    /// The host frame, by its time, that the frame in flight was asked for ahead of: it comes too
    /// late for that one, or not.
    ahead_of: Option<Duration>,
}

/// What `Pacing::ask` decides from.
#[derive(Clone, Copy, Debug)]
pub struct Asking {
    /// The app has a surface to draw to.
    pub drawing: bool,
    /// The host's frame clock.
    pub now: Duration,
    /// The host frame.
    pub pass: u64,
    /// Its placer lays out first (`held_behind`).
    pub held: bool,
    /// Input sent to it is still in flight.
    pub holds_input: bool,
}

/// What `Pacing::ask` decided for this host frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// No frame is due.
    Nothing,
    /// A frame is due but waits for a later host frame: the app was asked in this one, or its
    /// placer lays out first (`held_behind`).
    Later,
    /// A frame is due once the app has taken in the input it holds.
    AfterInput,
    /// Ask the app for a frame now (`Draw`).
    Draw,
}

/// The first time past `frame`, which what is stepped in each frame wants its next for: the host
/// draws that at its display's next refresh.
pub fn just_after(frame: Duration) -> Duration {
    frame + Duration::from_nanos(1)
}

impl Pacing {
    fn due(&self, now: Duration, pass: u64) -> bool {
        (self.needed || (self.animated != pass && self.asked_by(now, pass)))
            && self
                .requested_at
                .is_none_or(|at| now.saturating_sub(at) >= FRAME_TIMEOUT)
    }

    /// The time the app asked for its next frame has come, past the frame it drew: by the
    /// clock, or, for an app not animating, by the host frame, so with a driven host's clock
    /// stopped (which never moves past the frame it drew in) a present that asks for one more
    /// frame at once (to let go of what it held) is answered in the next. An animation waits
    /// for the clock to move, so it still settles.
    fn asked_by(&self, now: Duration, pass: u64) -> bool {
        self.paint_at.is_some_and(|at| at <= now)
            && (now > self.drawn_at || (!self.animating && pass > self.asked_in))
    }

    /// Whether the app would be asked for a frame in host frame `pass`.
    pub fn will_draw(&self, now: Duration, pass: u64) -> bool {
        self.asked_in != pass && self.due(now, pass)
    }

    /// Whether the app was asked for a frame in host frame `pass` and has yet to lay it out.
    pub fn laying_out(&self, pass: u64) -> bool {
        self.requested_at.is_some() && self.asked_in == pass && !self.painting
    }

    /// Whether a frame is needed that none in flight meets.
    pub fn needs(&self) -> bool {
        match self.requested_at {
            Some(_) => self.needed_again,
            None => self.needed,
        }
    }

    /// Whether a frame is needed or in flight.
    pub fn drawing(&self) -> bool {
        self.needed || self.requested_at.is_some()
    }

    /// Whether a frame was asked for and not yet presented (until `FRAME_TIMEOUT`, past which
    /// `ask` asks again).
    pub fn in_flight(&self) -> bool {
        self.requested_at.is_some()
    }

    /// Whether a frame asked for has been laid out and not yet presented.
    pub fn painting(&self) -> bool {
        self.painting
    }

    /// Whether the app's last present said it is animating.
    pub fn animating(&self) -> bool {
        self.animating
    }

    /// When an app that animates wants its next frame, as `ask` asks it (`asked_by`): once the
    /// clock has moved past the frame it drew, however little, as the display paces its frames.
    /// With a driven host's clock stopped, the clock never moves past it, so an animation waits
    /// for the clock rather than asking for frames at the same time again and again.
    pub fn animation_frame(&self, now: Duration) -> Option<Duration> {
        self.animating.then(|| match now > self.drawn_at {
            true => now,
            false => just_after(self.drawn_at),
        })
    }

    /// The frames asked of the app and the frames it answered: input sent while the first was
    /// `n` has been drawn once the second exceeds `n`.
    pub fn answered(&self) -> (u64, u64) {
        (self.asked, self.answered)
    }

    /// Asks for a frame. One asked for while a frame is in flight is asked again once that
    /// frame is answered, which `ready` would otherwise clear along with the frame's own need.
    pub fn need(&mut self) {
        self.needed = true;
        self.needed_again |= self.requested_at.is_some();
    }

    /// The app said it needs a frame (`frame-needed`). Heard before it laid out one asked for, it
    /// said so before it began that one, which shows what it needs it for.
    pub fn app_needs(&mut self) {
        self.need_if(self.requested_at.is_none() || self.painting);
    }

    pub fn need_if(&mut self, needed: bool) {
        if needed {
            self.need();
        }
    }

    /// A host frame for `now` begins. Whether it shows the picture asked for in the frame before,
    /// asks for the next once that came, and goes on without waiting for it (`let_go`), rather than
    /// wait for the one it asks for.
    ///
    /// An app whose pictures take about as long as a host frame waits would make some and miss
    /// others, so what moves would stand still in one refresh and leap in the next. So once `MISSES`
    /// came too late, each shows a steady one refresh later, until a host frame finds that the app
    /// rested, when nobody sees the change. A frame the app was too busy to be asked in, its input
    /// not taken in by the deadline, is one it came too late for, and no rest; the next has no
    /// picture under way to show, so it waits for its own. How fast it draws meanwhile can't end it: what came
    /// between two host frames is heard as the next begins, however long it was there. Never where
    /// each frame must show `its_own`.
    ///
    /// A picture may still come in its own frame, which waited for another app. It shows in that, so
    /// the next frame has none left to show and waits for its own too.
    pub fn shows_earlier(&mut self, now: Duration, its_own: bool) -> bool {
        if std::mem::take(&mut self.ahead) {
            self.ahead_of = Some(now);
        }
        // Drawn again, the frame still shows what it did.
        if let Some((at, earlier)) = self.began
            && at == now
            && !its_own
        {
            return earlier;
        }
        let came = std::mem::take(&mut self.came);
        let held = self.held_by_input.take().is_some();
        let comes = came || self.requested_at.is_some();
        self.behind &= !its_own && (comes || held);
        let earlier = self.behind && comes && !self.own_shown;
        self.began = Some((now, earlier));
        earlier
    }

    /// The host frame for `now` ends, or a pass of it. Whether the app had a picture due, asked for
    /// in this frame or before or to be asked for once it took in its input, and none came since the
    /// frame before.
    pub fn frame_ended(&mut self, now: Duration) -> bool {
        self.own_shown = self.requested_at.is_none() && self.drawn_at == now;
        if std::mem::take(&mut self.fresh) {
            self.shown_in = Some(now);
        }
        let due = self.requested_at.is_some() || self.held_by_input == Some(now);
        due && self.shown_in != Some(now)
    }

    /// The app stopped: it answers no frame asked for.
    pub fn stopped(&mut self) {
        self.requested_at = None;
        self.painting = false;
        self.behind = false;
        self.missed = 0;
        self.held_by_input = None;
        self.ahead = false;
        self.ahead_of = None;
    }

    /// The frame just asked for (`ask`) is for the host's next frame, which has yet to begin:
    /// whether it comes too late counts for that one (`went_without`).
    pub fn asked_ahead(&mut self) {
        self.ahead = true;
    }

    /// The host frame for `now` goes on without the frame it asked for.
    pub fn let_go(&mut self, now: Duration) {
        self.let_go = Some(now);
    }

    /// Whether the host frame for `now` went on so already, and is drawn again.
    pub fn went_on(&self, now: Duration) -> bool {
        self.let_go == Some(now)
    }

    /// Whether each host frame shows the picture asked for in the one before (`shows_earlier`).
    pub fn behind(&self) -> bool {
        self.behind
    }

    /// The host frame for `now` went out at its deadline: without the picture it asked for, unless
    /// one for that time came before (the app was asked again, for what it was told since).
    pub fn went_without(&mut self, now: Duration) {
        if self.drawn_at == now || self.behind {
            return;
        }
        // Not asked for, it has no bit of its own yet (`request`).
        let held = self.held_by_input == Some(now);
        self.missed <<= u32::from(held);
        let asked = self.requested_at == Some(now)
            || (self.requested_at.is_some() && self.ahead_of == Some(now));
        if held || asked {
            self.missed |= 1;
            self.behind = self.missed.count_ones() >= MISSES;
        }
    }

    /// Decides whether to ask an app for a frame, and records the request when it does.
    pub fn ask(&mut self, asking: Asking) -> Ask {
        let Asking {
            drawing,
            now,
            pass,
            held,
            holds_input,
        } = asking;
        self.held_by_input = None;
        let due = drawing && self.due(now, pass);
        if !due {
            Ask::Nothing
        } else if held || self.asked_in == pass {
            Ask::Later
        } else if holds_input {
            self.held_by_input = Some(now);
            Ask::AfterInput
        } else {
            self.request(now, pass);
            Ask::Draw
        }
    }

    fn request(&mut self, now: Duration, pass: u64) {
        self.asked += 1;
        if !self.behind {
            self.missed <<= 1;
        }
        self.requested_at = Some(now);
        self.ahead = false;
        self.ahead_of = None;
        self.animated = pass;
        self.asked_in = pass;
    }

    /// The app sent the layout of the frame asked for.
    pub fn laid_out(&mut self) {
        self.painting = self.requested_at.is_some();
    }

    /// The app presented a frame: it is animating or not, wants the next after `repaint_after`
    /// if at all, and has or has not taken in all its input (`input_waiting`). A frame asked for
    /// meets the need it was asked for, but not one made while it was in flight (`need`). One
    /// the app presented unasked (it lays out when its surfaces are replaced) meets no need: a
    /// `frame-needed` it sent after it may still arrive first, as the call goes out at once and
    /// the present only with the step's other frames.
    pub fn presented(
        &mut self,
        now: Duration,
        animating: bool,
        repaint_after: Option<Duration>,
        input_waiting: bool,
    ) {
        self.animating = animating;
        self.painting = false;
        self.came = true;
        self.fresh = true;
        match input_waiting && self.waiting < INPUT_WAITING_FRAMES {
            true => self.waiting += 1,
            false => {
                self.answered = self.asked;
                self.waiting = 0;
            }
        }
        let needed_again = std::mem::take(&mut self.needed_again);
        if self.requested_at.is_some() {
            self.needed = needed_again;
        }
        // It drew the time it was asked for, however late it comes.
        self.drawn_at = self.requested_at.take().unwrap_or(now);
        self.paint_at = repaint_after.map(|delay| now + delay);
    }

    /// How long until the host should look again: a frame in flight times out, and an app that
    /// draws wants its next frame when it said.
    pub fn wake_after(&self, now: Duration, drawing: bool) -> Option<Duration> {
        match (self.requested_at, self.paint_at) {
            (Some(_), _) => Some(FRAME_TIMEOUT),
            (None, Some(at)) if drawing => Some(at.saturating_sub(now)),
            _ => None,
        }
    }
}

/// The host's frame deadline, the display's next present less the time the host's own work
/// after settling has been taking, and settling against it.
#[derive(Default)]
pub struct FrameClock {
    present: Option<(Duration, Duration)>,
    settled_at: Option<Duration>,
    composites: VecDeque<Duration>,
    deadline: Option<(u64, Duration)>,
    waited: Duration,
    over_budget: u64,
}

impl FrameClock {
    /// A host frame begins: the display presents next at `next_present` every `refresh`, and
    /// the last frame was ready to present at `prepared`.
    pub fn begin_frame(
        &mut self,
        next_present: Option<Duration>,
        refresh: Option<Duration>,
        prepared: Option<Duration>,
    ) {
        if let (Some(settled), Some(prepared)) = (self.settled_at.take(), prepared)
            && prepared > settled
        {
            if self.composites.len() == REMEMBERED_COMPOSITES {
                self.composites.pop_front();
            }
            self.composites.push_back(prepared - settled);
        }
        self.present = next_present.map(|at| (at, refresh.unwrap_or(UNKNOWN_REFRESH)));
    }

    /// When settling in host frame `pass` must end, read at `now`: the same for every settle of
    /// one frame, and with the host's clock stopped, `STOPPED_CLOCK_FRAME_BUDGET` after the first.
    pub fn deadline(&mut self, pass: u64, clock_stopped: bool, now: Duration) -> Duration {
        let deadline = match self.deadline {
            Some((at, deadline)) if at == pass => deadline,
            _ => self.next_deadline(clock_stopped, now),
        };
        self.deadline = Some((pass, deadline));
        deadline
    }

    fn next_deadline(&self, clock_stopped: bool, now: Duration) -> Duration {
        if clock_stopped {
            return now + STOPPED_CLOCK_FRAME_BUDGET;
        }
        let origin = self.present.map_or(now, |(at, _)| at.min(now));
        let present = self.present.map(|(at, interval)| (at - origin, interval));
        now + frame_wait(now - origin, present, &self.composites)
    }

    /// Waits for every asked app's answer at once, until `deadline` (`settle`); true when an
    /// answer changes what the host lays out. What follows until the frame is prepared is the
    /// host's own work.
    pub fn settle(&mut self, apps: &mut impl Settling, deadline: Duration) -> bool {
        let started = apps.now();
        let settled = settle(apps, deadline);
        self.settled(started, apps.now(), settled == Settled::OutOfTime);
        settled == Settled::Relaid
    }

    /// Settling that the host waited on itself ran from `started` to `ended`, and ran out of
    /// time or not: what follows until the frame is prepared is the host's own work, which the
    /// next deadlines leave room for. A root's frame is such a wait (be-host's `RootShell`):
    /// without it the clock never measures that work and assumes `UNMEASURED_COMPOSITE`, more
    /// than a whole refresh at 240 Hz. A root's frame includes the root's own steps, so the time
    /// `take_waited` reports includes them too.
    pub fn settled(&mut self, started: Duration, ended: Duration, out_of_time: bool) {
        self.waited += ended.saturating_sub(started);
        self.over_budget += u64::from(out_of_time);
        self.settled_at = Some(ended);
    }

    /// The time spent waiting on apps since last taken, and the frames that ran out of time.
    pub fn take_waited(&mut self) -> (Duration, u64) {
        (std::mem::take(&mut self.waited), self.over_budget)
    }
}

fn frame_wait(
    now: Duration,
    present: Option<(Duration, Duration)>,
    composites: &VecDeque<Duration>,
) -> Duration {
    let composite = composites
        .iter()
        .max()
        .copied()
        .unwrap_or(UNMEASURED_COMPOSITE)
        + SUBMIT_MARGIN;
    let (mut present, interval) = present.unwrap_or((now + UNKNOWN_REFRESH, UNKNOWN_REFRESH));
    let interval = interval.max(Duration::from_millis(1));
    while present < now + composite {
        present += interval;
    }
    present - composite - now
}

/// Which apps wait for another to lay out first, from each `(key, child app, placer app)` of a
/// child an active app places in another (or the other way round, where the placer fits to its
/// child), ordered by `key`: the second of each pair, unless the pair closes a cycle with those
/// before it, so two apps placing each other are never both held.
pub fn held_behind<K: Ord, I: Ord + Hash + Clone>(mut edges: Vec<(K, I, I)>) -> HashSet<I> {
    edges.sort();
    edges.dedup();
    let mut kept: Vec<(I, I)> = Vec::new();
    for (_, first, then) in edges {
        if !reaches(&kept, &then, &first) {
            kept.push((first, then));
        }
    }
    kept.into_iter().map(|(_, then)| then).collect()
}

fn reaches<I: Eq + Hash>(edges: &[(I, I)], from: &I, to: &I) -> bool {
    let mut seen = HashSet::default();
    let mut next = vec![from];
    while let Some(at) = next.pop() {
        if at == to {
            return true;
        }
        if seen.insert(at) {
            next.extend(
                edges
                    .iter()
                    .filter(|(placer, _)| placer == at)
                    .map(|(_, placed)| placed),
            );
        }
    }
    false
}

/// The apps a host settles: what `settle` steps and waits on.
pub trait Settling {
    /// Takes in what the asked apps sent; true when an answer changes what the host lays out.
    fn pump(&mut self) -> bool;
    /// Asks the apps for the frames now due.
    fn request_frames(&mut self);
    /// Whether an asked app still owes an answer.
    fn outstanding(&self) -> bool;
    /// Waits until an app may have sent something since `rung` (the bell's count before the
    /// last `pump`); false once `deadline` (real time, as `now` reads it) passed.
    fn wait(&mut self, rung: u64, deadline: Duration) -> bool;
    /// The bell's count, read before pumping.
    fn rung(&self) -> u64;
    /// Real time, since an origin of the host's choosing.
    fn now(&self) -> Duration;
}

/// How settling ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    /// Every asked app answered.
    Answered,
    /// An answer changes what the host lays out: lay out and settle again.
    Relaid,
    /// The deadline passed with answers outstanding.
    OutOfTime,
}

/// Waits for every asked app's answer at once, until `deadline`.
pub fn settle(apps: &mut impl Settling, deadline: Duration) -> Settled {
    loop {
        let rung = apps.rung();
        if apps.pump() {
            return Settled::Relaid;
        }
        apps.request_frames();
        if !apps.outstanding() {
            return Settled::Answered;
        }
        if !apps.wait(rung, deadline) {
            return Settled::OutOfTime;
        }
    }
}

#[cfg(test)]
mod tests;
