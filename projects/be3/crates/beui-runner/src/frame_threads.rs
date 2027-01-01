//! The threads a frame works on: the window's, and those the program said it waits for
//! (`Pacing::waits_for`), such as an app's that draws. The platform is told which they are, how
//! long the display leaves them for a frame and how long each took (`PlatformHandle::frame_worked`),
//! so that the system gives them the cores and clocks that takes: bursts of a few milliseconds
//! would else run on small cores at low ones. It never asks for a refresh rate.

use std::time::Duration;

use beui_core::context::Context;
use beui_core::pacing;
use beui_core::program::FrameTiming;

use crate::PlatformHandle;

#[derive(Default)]
pub(crate) struct FrameThreads {
    /// Those the program's frames wait for, by the system's id, in the order they first did. Android
    /// takes the threads as a session starts (more only from Android 14 on), so one that works
    /// seldom stays: it costs nothing while it rests.
    waited_for: Vec<i32>,
    /// The longest any worked at one go since a frame was told of.
    longest: Duration,
    /// Those the platform was told of last.
    named: Vec<i32>,
}

impl FrameThreads {
    fn worked_on(&mut self, thread: i32, longest: Duration) {
        self.longest = self.longest.max(longest);
        if !self.waited_for.contains(&thread) {
            self.waited_for.push(thread);
        }
    }

    /// How long the frame that `timing` tells of worked, without the wait for the display, which
    /// `presented` is for the most part. The window's thread waits for the others only as long as
    /// the display leaves it, so one that took longer says by how much.
    fn worked(&mut self, timing: &FrameTiming) -> Duration {
        (timing.updated + timing.prepared).max(std::mem::take(&mut self.longest))
    }

    /// Tells `platform` of the last frame, which took what `timing` says on this thread, if it
    /// presented something.
    pub(crate) fn framed(
        &mut self,
        context: &Context,
        timing: Option<FrameTiming>,
        platform: &mut dyn PlatformHandle,
    ) {
        let pacing = context.pacing();
        for (thread, longest) in pacing.take_waited_for() {
            self.worked_on(thread, longest);
        }
        let Some(timing) = timing else {
            return;
        };
        let worked = self.worked(&timing);
        let own = be_wasm_thread_priority::thread();
        let (Some(own), Some(refresh)) = (own, pacing.refresh_interval()) else {
            return;
        };
        if std::iter::once(&own)
            .chain(&self.waited_for)
            .ne(&self.named)
        {
            // One that ended would have the others refused.
            self.waited_for
                .retain(|thread| be_wasm_thread_priority::runs(*thread));
            self.named = std::iter::once(own)
                .chain(self.waited_for.iter().copied())
                .collect();
        }
        let told = platform.frame_worked(&self.named, worked, refresh);
        pacing.set_frame_threads(pacing::FrameThreads {
            threads: self.named.clone(),
            told,
        });
    }

    /// Nobody sees the app: none of its threads is waited on.
    pub(crate) fn rest(&mut self, context: &Context) {
        *self = Self::default();
        context.pacing().take_waited_for();
        context.pacing().set_frame_threads(Default::default());
    }
}

#[cfg(test)]
mod tests;
