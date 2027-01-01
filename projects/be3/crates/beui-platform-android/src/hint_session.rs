//! Telling Android which threads a frame works on and how long they took
//! (`PerformanceHintManager`, Android 12).

use std::time::Duration;

use jni::errors::Error;
use jni::objects::{Global, JObject, JValue};
use jni::{jni_sig, jni_str};

/// A `PerformanceHintManager.Session`, closed as it is dropped.
struct Session {
    held: Global<JObject<'static>>,
    target: Duration,
}

/// The session of the threads Android was told of last.
#[derive(Default)]
pub(crate) struct Hints {
    threads: Vec<i32>,
    session: Option<Session>,
}

impl Hints {
    /// `threads` worked for `worked`, of the `refresh` the display leaves a frame. Whether Android
    /// takes it.
    pub(crate) fn worked(&mut self, threads: &[i32], worked: Duration, refresh: Duration) -> bool {
        if threads != self.threads {
            self.threads = threads.to_vec();
            // Closed before the next starts.
            self.session = None;
            self.session = Session::start(threads, refresh);
        }
        if let Some(session) = &mut self.session {
            session.worked(worked, refresh);
        }
        self.session.is_some()
    }
}

fn nanos(time: Duration) -> i64 {
    i64::try_from(time.as_nanos()).unwrap_or(i64::MAX).max(1)
}

impl Session {
    /// None where Android has no such service or the device doesn't support it.
    fn start(threads: &[i32], target: Duration) -> Option<Self> {
        crate::on_activity(|env, activity| {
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
            let named = env.new_int_array(threads.len())?;
            named.set_region(env, 0, threads)?;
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
        .inspect_err(crate::java_failed)
        .ok()
        .flatten()
    }

    /// A frame took its threads `took`, of the `target` the display leaves it.
    fn worked(&mut self, took: Duration, target: Duration) {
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
        let done = crate::on_activity(|env, _| call(env, self.held.as_obj()));
        if let Err(error) = &done {
            crate::java_failed(error);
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
