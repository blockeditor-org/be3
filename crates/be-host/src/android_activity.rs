//! Calls into the activity be-host runs in (`MainActivity`), from any of its threads.

use jni::errors::Error as JniError;
use jni::objects::JObject;
use jni::vm::JavaVM;
use jni::{jni_sig, jni_str};

/// Calls `method` on the activity (`MainActivity`), whose class this thread may not find by
/// name: a thread Rust started has only the system's class loader.
pub(crate) fn on_activity<T>(
    call: impl FnOnce(&mut jni::Env<'_>, &JObject<'_>) -> Result<T, JniError>,
) -> Result<T, JniError> {
    let context = ndk_context::android_context();
    // unsafe(ffi)
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) };
    vm.attach_current_thread_for_scope(|env| {
        // unsafe(ffi)
        let activity = unsafe { JObject::from_raw(env, context.context().cast()) };
        call(env, &activity)
    })
}

/// Tells the activity the root's first frame shows something, so its splash screen goes
/// (`MainActivity.rootShown`).
pub(crate) fn root_shown() {
    let told = on_activity(|env, activity| {
        env.call_method(activity, jni_str!("rootShown"), jni_sig!("()V"), &[])?;
        Ok(())
    });
    if let Err(error) = told {
        eprintln!("be-host: the splash screen was not told the root shows: {error}");
    }
}
