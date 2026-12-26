use std::collections::VecDeque;
use std::time::{Duration, Instant};

use be_lib_geometry::{Pos2, Vec2};

/// How far back the samples it measures by go, as Android's velocity tracker's do.
const HORIZON: Duration = Duration::from_millis(100);
const MIN_SPAN: Duration = Duration::from_millis(4);
/// How long after its last sample it is taken to have stopped, as Android's velocity tracker does.
const RESTS: Duration = Duration::from_millis(40);
/// The most it says, in points a second, so nothing let go of flies out of sight: a thrown sheet,
/// or a window pulled past its limit, however fast the finger or the mouse was.
const MOST: f32 = 4_000.0;

/// A time on whichever clock what is sampled is timed by.
pub trait Moment: Copy {
    /// How long it is after `earlier`; no time where it isn't.
    fn since(self, earlier: Self) -> Duration;
}

impl Moment for Instant {
    fn since(self, earlier: Self) -> Duration {
        self.saturating_duration_since(earlier)
    }
}

/// A time since a start the caller keeps.
impl Moment for Duration {
    fn since(self, earlier: Self) -> Duration {
        self.saturating_sub(earlier)
    }
}

/// How fast what is sampled moves at its last sample, rather than on average up to it: the slope
/// there of the parabola that fits the samples best, as Android measures a finger's.
#[derive(Clone, Debug)]
pub struct Velocity<T = Instant> {
    samples: VecDeque<(T, Pos2)>,
}

impl<T: Moment> Velocity<T> {
    pub fn new(at: T, pos: Pos2) -> Self {
        Self {
            samples: VecDeque::from([(at, pos)]),
        }
    }

    /// It is at `pos` at `now`. One where it was says nothing of its speed (a finger lifts where it
    /// last moved to, some time after).
    pub fn sample(&mut self, now: T, pos: Pos2) {
        if self.samples.back().is_some_and(|(_, last)| *last == pos) {
            return;
        }
        // It rested since: how it moved before says nothing of how it moves on from there.
        if (self.samples.back()).is_some_and(|(when, _)| now.since(*when) > RESTS) {
            self.samples.drain(..self.samples.len() - 1);
        }
        self.samples.push_back((now, pos));
        while self.samples.len() > 2
            && (self.samples.front()).is_some_and(|(when, _)| now.since(*when) > HORIZON)
        {
            self.samples.pop_front();
        }
    }

    /// How fast it moves as of `now`: at rest once it has not moved for `RESTS`, as a finger
    /// that holds still before it lets go.
    pub fn at(&self, now: T) -> Vec2 {
        let (Some((first, _)), Some((last, origin))) = (self.samples.front(), self.samples.back())
        else {
            return Vec2::ZERO;
        };
        if now.since(*last) > RESTS || last.since(*first) < MIN_SPAN {
            return Vec2::ZERO;
        }
        let measured = slope(self.samples.iter().map(|(when, pos)| {
            let before = last.since(*when);
            (-before.as_secs_f32(), *pos - *origin)
        }));
        let speed = measured.length();
        match speed > MOST {
            true => measured * (MOST / speed),
            false => measured,
        }
    }
}

/// The slope at 0 of the parabola that fits `points` best by least squares, or, where no one
/// parabola does (samples at fewer than three times), of the line.
fn slope(points: impl Iterator<Item = (f32, Vec2)> + Clone) -> Vec2 {
    let count = points.clone().count() as f32;
    let (mut t, mut tt, mut y) = (0.0, 0.0, Vec2::ZERO);
    for (at, pos) in points.clone() {
        t += at / count;
        tt += at * at / count;
        y += pos / count;
    }
    // How the time, its square and the position vary together about their means.
    let (mut time, mut both, mut square) = (0.0, 0.0, 0.0);
    let (mut time_y, mut square_y) = (Vec2::ZERO, Vec2::ZERO);
    for (at, pos) in points {
        let (dt, dtt) = (at - t, at * at - tt);
        time += dt * dt;
        both += dt * dtt;
        square += dtt * dtt;
        time_y += (pos - y) * dt;
        square_y += (pos - y) * dtt;
    }
    let determinant = time * square - both * both;
    match determinant > time * square * 1e-4 {
        true => (time_y * square - square_y * both) / determinant,
        false => time_y / time,
    }
}

#[cfg(test)]
mod tests;
