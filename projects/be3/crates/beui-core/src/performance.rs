use std::cell::Cell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How many of the last frames a tracker keeps.
pub const SAMPLE_CAPACITY: usize = 120;

thread_local! {
    static TIMED: Cell<bool> = const { Cell::new(true) };
}

/// Whether frames on the calling thread time their work. Timings read the real clock, so a page
/// that shows them (the inspector's performance panel) paints differently every run; off, every
/// timing is zero. be-sdk-test turns it off, as it turns on `fail_unsettled_layout`.
pub fn time_frames(enabled: bool) {
    TIMED.set(enabled);
}

/// The real clock when frames are timed, and one instant otherwise, so nothing elapses.
fn stopwatch() -> Instant {
    thread_local! {
        static STOPPED: Instant = Instant::now();
    }
    match TIMED.get() {
        true => Instant::now(),
        false => STOPPED.with(|stopped| *stopped),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PerformanceTimings {
    pub total: Duration,
    pub layout: Duration,
    pub interaction: Duration,
    pub paint: Duration,
    pub accessibility: Duration,
    pub other: Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameWork {
    pub measured: usize,
    pub reused_measurements: usize,
    pub least_lengths: usize,
    pub reused_least_lengths: usize,
    pub placed: usize,
    pub reused_placements: usize,
    pub painted_nodes: usize,
    pub replayed_nodes: usize,
    pub described_nodes: usize,
    pub walked_nodes: usize,
    /// Nodes gone over to tell where they are to what asked (`measure`).
    pub told_nodes: usize,
    /// Effects and memos run since the frame before, on the document's thread.
    pub computed: usize,
    /// Those woken by what they read, run or not: each is gone through (`computations_woken`).
    pub woken: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FramePerformance {
    /// Which frame of the document it was, counted by the tracker that recorded it from 1.
    pub number: u64,
    pub timings: PerformanceTimings,
    pub work: FrameWork,
    pub layout_passes: usize,
    pub painted: bool,
    pub nodes: usize,
    pub shapes: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PerformanceSnapshot {
    pub samples: usize,
    pub latest: FramePerformance,
    pub average: PerformanceTimings,
    pub peak: PerformanceTimings,
    pub layout_cache_hits: usize,
    pub paint_cache_hits: usize,
    /// The frames kept, oldest first: copied once, and shared by whoever shows them.
    pub frames: std::sync::Arc<[FramePerformance]>,
}

/// The frames a document measured, newest last, up to a bound (`Document::performance`).
#[derive(Default)]
pub struct PerformanceTracker {
    frames: VecDeque<FramePerformance>,
    recorded: u64,
}

impl PerformanceTracker {
    pub(crate) fn record(&mut self, mut frame: FramePerformance) {
        self.recorded += 1;
        frame.number = self.recorded;
        if self.frames.len() == SAMPLE_CAPACITY {
            self.frames.pop_front();
        }
        self.frames.push_back(frame);
    }

    pub fn clear(&mut self) {
        self.frames.clear();
    }

    /// The newest frame kept, without the copy of every frame `snapshot` makes.
    pub fn latest(&self) -> FramePerformance {
        self.frames.back().copied().unwrap_or_default()
    }

    pub fn snapshot(&self) -> PerformanceSnapshot {
        let mut snapshot = PerformanceSnapshot {
            samples: self.frames.len(),
            latest: self.latest(),
            frames: self.frames.iter().copied().collect(),
            ..PerformanceSnapshot::default()
        };
        if self.frames.is_empty() {
            return snapshot;
        }
        let mut total = PerformanceTimings::default();
        for frame in &self.frames {
            add(&mut total, frame.timings);
            peak(&mut snapshot.peak, frame.timings);
            snapshot.layout_cache_hits += usize::from(frame.layout_passes == 0);
            snapshot.paint_cache_hits += usize::from(!frame.painted);
        }
        snapshot.average = divide(total, self.frames.len() as u32);
        snapshot
    }
}

pub struct FrameMeasurement {
    started: Instant,
    pub timings: PerformanceTimings,
    pub work: FrameWork,
    pub layout_passes: usize,
    pub painted: bool,
}

impl Default for FrameMeasurement {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameMeasurement {
    pub fn new() -> Self {
        Self {
            started: stopwatch(),
            timings: PerformanceTimings::default(),
            work: FrameWork::default(),
            layout_passes: 0,
            painted: false,
        }
    }

    pub fn measure<R>(slot: &mut Duration, work: impl FnOnce() -> R) -> R {
        let started = stopwatch();
        let result = work();
        *slot += stopwatch().saturating_duration_since(started);
        result
    }

    pub fn finish(mut self, nodes: usize, shapes: usize) -> FramePerformance {
        self.timings.total = stopwatch().saturating_duration_since(self.started);
        self.timings.other = self.timings.total.saturating_sub(
            self.timings.layout
                + self.timings.interaction
                + self.timings.paint
                + self.timings.accessibility,
        );
        FramePerformance {
            number: 0,
            timings: self.timings,
            work: self.work,
            layout_passes: self.layout_passes,
            painted: self.painted,
            nodes,
            shapes,
        }
    }
}

fn add(total: &mut PerformanceTimings, value: PerformanceTimings) {
    total.total += value.total;
    total.layout += value.layout;
    total.interaction += value.interaction;
    total.paint += value.paint;
    total.accessibility += value.accessibility;
    total.other += value.other;
}

fn peak(maximum: &mut PerformanceTimings, value: PerformanceTimings) {
    maximum.total = maximum.total.max(value.total);
    maximum.layout = maximum.layout.max(value.layout);
    maximum.interaction = maximum.interaction.max(value.interaction);
    maximum.paint = maximum.paint.max(value.paint);
    maximum.accessibility = maximum.accessibility.max(value.accessibility);
    maximum.other = maximum.other.max(value.other);
}

fn divide(total: PerformanceTimings, count: u32) -> PerformanceTimings {
    PerformanceTimings {
        total: total.total / count,
        layout: total.layout / count,
        interaction: total.interaction / count,
        paint: total.paint / count,
        accessibility: total.accessibility / count,
        other: total.other / count,
    }
}

#[cfg(test)]
mod tests;
