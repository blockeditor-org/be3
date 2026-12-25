//! The threads a frame waits on: the window's, which steps the root too, and those of the apps that
//! draw. Android is told which they are, how long the display leaves them for a frame and how long
//! each took (`PerformanceHintManager`, Android 12), so it gives them the cores and clocks that
//! takes: bursts of a few milliseconds would else run on small cores at low ones. It never asks for
//! a refresh rate. Any other system is told nothing.

use std::time::{Duration, Instant};

use beui::native::FrameTiming;

/// How long after it last painted an app's thread is still one a frame waits on: Android takes the
/// threads as a session starts (more only from Android 14 on), so one that pauses isn't dropped.
const PAUSES: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct FrameThreads {
    /// The apps' threads that painted, by the system's id, and when each last did.
    painters: Vec<(i32, Instant)>,
    /// Those a frame waited on last, and the session that names them to Android, if one does.
    named: Vec<i32>,
    session: Option<session::Session>,
}

impl FrameThreads {
    /// An app took `steps` since the last frame.
    pub(crate) fn stepped(&mut self, steps: &be_wasm_guest_host::Steps, now: Instant) {
        let Some(thread) = steps.thread.filter(|_| steps.painted > 0) else {
            return;
        };
        match self.painters.iter_mut().find(|(held, _)| *held == thread) {
            Some((_, last)) => *last = now,
            None => self.painters.push((thread, now)),
        }
    }

    /// The apps' threads a frame at `now` waits on, in the order they first painted.
    fn painting(&mut self, now: Instant) -> impl Iterator<Item = i32> {
        self.painters
            .retain(|(_, last)| now.saturating_duration_since(*last) < PAUSES);
        self.painters.iter().map(|(thread, _)| *thread)
    }

    /// The window's frame, on whose thread this is, took what `timing` says, on a display that
    /// refreshes every `refresh`.
    pub(crate) fn framed(&mut self, timing: &FrameTiming, refresh: Option<Duration>) {
        let Some(refresh) = refresh.filter(|_| !timing.presented.is_zero()) else {
            return;
        };
        let mut threads: Vec<i32> = be_wasm_thread_priority::thread().into_iter().collect();
        threads.extend(self.painting(Instant::now()));
        if threads != self.named {
            self.session = None;
            self.session = session::Session::start(&threads, refresh);
            self.named = threads;
        }
        if let Some(session) = &mut self.session {
            // Without the wait for the display, which `presented` is for the most part.
            session.worked(timing.updated + timing.prepared, refresh);
        }
    }

    /// Nobody sees the app: none of its threads is waited on.
    pub(crate) fn rest(&mut self) {
        *self = Self::default();
    }

    /// How the threads stand, for the performance report.
    pub(crate) fn line(&self) -> String {
        let nice: Vec<String> = (self.named.iter())
            .filter_map(|thread| be_wasm_thread_priority::nice(*thread))
            .map(|nice| nice.to_string())
            .collect();
        if nice.is_empty() {
            return String::new();
        }
        let session = match &self.session {
            Some(_) => "a performance hint session names them",
            None => "no performance hint session",
        };
        format!("frame threads at nice {}, {session}\n", nice.join(" "))
    }
}

#[cfg(target_os = "android")]
mod session {
    use std::time::Duration;

    use jni::errors::Error;
    use jni::objects::{Global, JObject, JValue};
    use jni::{jni_sig, jni_str};

    /// A `PerformanceHintManager.Session`, closed as it is dropped.
    pub(super) struct Session {
        held: Global<JObject<'static>>,
        target: Duration,
    }

    fn nanos(time: Duration) -> i64 {
        i64::try_from(time.as_nanos()).unwrap_or(i64::MAX).max(1)
    }

    impl Session {
        /// None where Android has no such service or the device doesn't support it.
        pub(super) fn start(threads: &[i32], target: Duration) -> Option<Self> {
            beui_host_window::on_activity(|env, activity| {
                let service = env.new_string("performance_hint")?;
                let manager = env
                    .call_method(
                        activity,
                        jni_str!("getSystemService"),
                        jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                        &[JValue::Object(&service)],
                    )?
                    .l()?;
                if manager.is_null() {
                    return Ok(None);
                }
                // One that ended meanwhile would have the others refused.
                let mut running = threads.to_vec();
                running.retain(|thread| {
                    std::path::Path::new(&format!("/proc/self/task/{thread}")).exists()
                });
                let named = env.new_int_array(running.len())?;
                named.set_region(env, 0, &running)?;
                let session = env
                    .call_method(
                        &manager,
                        jni_str!("createHintSession"),
                        jni_sig!("([IJ)Landroid/os/PerformanceHintManager$Session;"),
                        &[JValue::Object(&named), JValue::Long(nanos(target))],
                    )?
                    .l()?;
                if session.is_null() {
                    return Ok(None);
                }
                let held = env.new_global_ref(&session)?;
                Ok(Some(Self { held, target }))
            })
            .inspect_err(beui_host_window::java_failed)
            .ok()
            .flatten()
        }

        /// A frame took its threads `took`, of the `target` the display leaves it.
        pub(super) fn worked(&mut self, took: Duration, target: Duration) {
            let changed = std::mem::replace(&mut self.target, target) != target;
            self.call(|env, session| {
                if changed {
                    env.call_method(
                        session,
                        jni_str!("updateTargetWorkDuration"),
                        jni_sig!("(J)V"),
                        &[JValue::Long(nanos(target))],
                    )?;
                }
                env.call_method(
                    session,
                    jni_str!("reportActualWorkDuration"),
                    jni_sig!("(J)V"),
                    &[JValue::Long(nanos(took))],
                )?;
                Ok(())
            });
        }

        fn call(&self, call: impl FnOnce(&mut jni::Env<'_>, &JObject<'_>) -> Result<(), Error>) {
            let done = beui_host_window::on_activity(|env, _| call(env, self.held.as_obj()));
            if let Err(error) = &done {
                beui_host_window::java_failed(error);
            }
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            self.call(|env, session| {
                env.call_method(session, jni_str!("close"), jni_sig!("()V"), &[])?;
                Ok(())
            });
        }
    }
}

#[cfg(not(target_os = "android"))]
mod session {
    use std::time::Duration;

    /// No other system takes one.
    pub(super) enum Session {}

    impl Session {
        pub(super) fn start(_threads: &[i32], _target: Duration) -> Option<Self> {
            None
        }

        pub(super) fn worked(&mut self, _took: Duration, _target: Duration) {
            match *self {}
        }
    }
}

#[cfg(test)]
mod tests;
