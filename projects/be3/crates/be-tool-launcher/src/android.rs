use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock, mpsc};

use beui_host_window::AndroidApp;
use jni::objects::{JClass, JString, JValue};
use jni::refs::Reference;
use jni::strings::JNIStr;
use jni::{
    EnvUnowned, jni_sig, jni_str,
    sys::{jboolean, jint},
};

use crate::LauncherProgram;
use crate::apps::{Answer, Event};
use crate::device::Device;
use crate::net::Network;
use crate::tasks::{self, Tasks};

static TASKS: OnceLock<Tasks> = OnceLock::new();

// unsafe(ffi)
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let (sender, events) = mpsc::channel::<tasks::Event>();
    let tasks = tasks(app.files(), sender);
    let _ = TASKS.set(tasks.clone());
    let launcher = LauncherProgram::new(tasks, events);
    let options = beui_host_window::RunOptions::default();
    let code = match beui_host_window::block_on(beui_host_window::run_program(options, launcher)) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("The launcher stopped: {error}");
            1
        }
    };
    std::process::exit(code);
}

fn tasks(files: &Path, sender: Sender<tasks::Event>) -> Tasks {
    Tasks::new(
        files.to_owned(),
        Arc::new(Network::new()),
        Arc::new(Phone),
        sender,
    )
}

struct Phone;

impl Device for Phone {
    fn apk(&self, package: &str) -> Option<PathBuf> {
        ask(jni_str!("apk"), &[package])
            .ok()
            .flatten()
            .map(PathBuf::from)
    }

    fn install(&self, apk: &Path, package: &str, certificate: &str) -> Result<(), String> {
        tell(
            jni_str!("install"),
            &[&apk.to_string_lossy(), package, certificate],
        )
    }

    fn uninstall(&self, package: &str) -> Result<(), String> {
        tell(jni_str!("uninstall"), &[package])
    }

    fn open(&self, package: &str) -> Result<(), String> {
        tell(jni_str!("open"), &[package])
    }

    fn open_url(&self, url: &str) {
        if let Err(error) = tell(jni_str!("openUrl"), &[url]) {
            eprintln!("{url}: {error}");
        }
    }
}

/// Calls a method of LauncherActivity that answers what went wrong.
fn tell(method: &JNIStr, texts: &[&str]) -> Result<(), String> {
    match ask(method, texts)? {
        None => Ok(()),
        Some(error) => Err(error),
    }
}

fn ask(method: &JNIStr, texts: &[&str]) -> Result<Option<String>, String> {
    beui_host_window::on_activity(|env, activity| {
        let mut given = Vec::new();
        for text in texts {
            given.push(env.new_string(text)?);
        }
        let given: Vec<JValue<'_>> = given.iter().map(|text| JValue::Object(text)).collect();
        let signature = match given.len() {
            1 => jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
            _ => jni_sig!(
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"
            ),
        };
        let answer = env.call_method(activity, method, signature, &given)?.l()?;
        if answer.is_null() {
            return Ok(None);
        }
        let answer = env.cast_local::<JString<'_>>(answer)?;
        Ok(Some(answer.to_string()))
    })
    .map_err(|error| error.to_string())
}

fn hear(event: Event) {
    if let Some(tasks) = TASKS.get() {
        tasks.send(tasks::Event::Apps(event));
    }
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_launcher_LauncherActivity_nativeAsked(
    _env: EnvUnowned<'_>,
    _: JClass<'_>,
    asked: jint,
) {
    hear(Event::Asked(asked));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_launcher_LauncherActivity_nativeUnasked(
    _env: EnvUnowned<'_>,
    _: JClass<'_>,
    asked: jint,
) {
    hear(Event::Unasked(asked));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_launcher_LauncherActivity_nativeAnswered(
    _env: EnvUnowned<'_>,
    _: JClass<'_>,
    asked: jint,
    done: jboolean,
    error: JString<'_>,
) {
    let answer = match (done, error.is_null()) {
        (true, _) => Answer::Done,
        (false, true) => Answer::Declined,
        (false, false) => Answer::Failed(error.to_string()),
    };
    hear(Event::Answered(asked, answer));
}
