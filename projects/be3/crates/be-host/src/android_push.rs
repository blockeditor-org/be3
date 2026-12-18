//! Push notifications on Android, through a UnifiedPush distributor
//! (projects/be3/decisions/android_push_via_unifiedpush.md, projects/be3/guides/running/android.md, "Push
//! notifications"). The Java side (`android/java/com/be3/host`) registers with the
//! distributor and receives its broadcasts in `PushReceiver`, which may run with no activity:
//! it loads this library and calls the `native*` entries here. Each asks the block stack's
//! instance through the root (`host.push-asks`, `ask`): the root the activity runs, while it
//! runs, else one run without a UI for the ask alone (`root::run_background`). The instance
//! keeps the distributor's endpoint with this device's RFC 8291 keys in its own directory,
//! registers it with the server, and opens what the distributor hands over.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

use crate::android_activity::on_activity;
use be_host_base::push_device::{PushDevice, set_state};
use be_wasm_root_api::{PushAnswer, PushAskKind};
use be_wasm_host_types::{ReceivedPush};
use jni::errors::{Error as JniError, LogErrorAndDefault};
use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::sys::jobjectArray;
use jni::{EnvUnowned, jni_sig, jni_str};
use uuid::Uuid;

/// What hears a push ask's answer, from the thread the root runs on.
type Answering = Box<dyn FnOnce(PushAnswer) + Send>;

/// Whether the activity's root runs (`serve`), which then takes the asks; else each is run
/// without a UI.
static FOREGROUND: AtomicBool = AtomicBool::new(false);

/// Asks from any thread for the activity's root, until it takes them (`serve`).
static WAITING: Mutex<Vec<(PushAskKind, Answering)>> = Mutex::new(Vec::new());

/// Set from any thread when the activity's notification state changed: the root's frame reads
/// it again (`serve`).
static CHANGED: AtomicBool = AtomicBool::new(false);

/// How long a receiver waits for the activity's root to answer: within the seconds a
/// broadcast receiver is given.
const FOREGROUND_PATIENCE: Duration = Duration::from_secs(8);

thread_local! {
    /// What waits on the activity's root's answers, by the id it asked by (`serve`).
    static ASKED: std::cell::RefCell<HashMap<u64, Answering>> = std::cell::RefCell::default();
}

fn note_changed() {
    CHANGED.store(true, Ordering::SeqCst);
    be_host_base::host::wake();
}

/// Asks the block stack's instance `ask` for this device's pushes, answering through
/// `answering`: through the activity's root while it runs, from any thread.
fn ask_root(ask: PushAskKind, answering: Answering) {
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((ask, answering));
    be_host_base::host::wake();
}

/// Asks the block stack's instance `ask` and waits for its answer: through the activity's root
/// while it runs, else by running one without a UI on the files directory `files`.
fn ask(files: PathBuf, ask: PushAskKind) -> Option<PushAnswer> {
    if FOREGROUND.load(Ordering::SeqCst) {
        let (answer, answered) = mpsc::channel();
        ask_root(
            ask,
            Box::new(move |answered| {
                let _ = answer.send(answered);
            }),
        );
        return answered.recv_timeout(FOREGROUND_PATIENCE).ok();
    }
    let platform = crate::host_platform::Platform::open(files)
        .map_err(|error| eprintln!("be-host: the host did not open for a push: {error}"))
        .ok()?;
    crate::root::run_background(crate::root::BE_ROOT.to_owned(), platform, vec![ask])
        .into_iter()
        .next()
        .map(|(_, answer)| answer)
}

/// Hands the activity's root `shell` the asks made since and their answers back, each frame,
/// and reads the notification state again once it changed.
pub(crate) fn serve(shell: &mut crate::root::RootShell) {
    FOREGROUND.store(true, Ordering::SeqCst);
    if CHANGED.swap(false, Ordering::SeqCst) {
        refresh();
    }
    let waiting = std::mem::take(&mut *WAITING.lock().unwrap_or_else(PoisonError::into_inner));
    ASKED.with_borrow_mut(|asked| {
        for (ask, answering) in waiting {
            asked.insert(shell.ask_push(ask), answering);
        }
        for (id, answer) in shell.take_push_answers() {
            if let Some(answering) = asked.remove(&id) {
                answering(answer);
            }
        }
    });
}

/// The activity's root stopped: asks run without a UI from now on.
pub(crate) fn left() {
    FOREGROUND.store(false, Ordering::SeqCst);
}

/// Lets apps turn pushes on this device on and off (`host-services.set-push-device`): on asks
/// the activity to ask for the permission to notify and to register with the distributor,
/// with the server's VAPID key once the instance gives it, since some push services take pushes
/// only signed with the key an endpoint was made for. Off unregisters from the distributor and
/// has the instance forget the endpoint, which the server forgets too.
pub(crate) fn install() {
    be_host_base::push_device::install(std::rc::Rc::new(move |on, reply| {
        if on {
            ask_root(
                PushAskKind::Key,
                Box::new(|answer| {
                    let key = match answer {
                        PushAnswer::Key(Ok(key)) => Some(base64url(&key)),
                        _ => None,
                    };
                    enable(key);
                }),
            );
            reply(Ok(()));
            return;
        }
        let disabled = on_activity(|env, activity| {
            env.call_method(activity, jni_str!("pushDisable"), jni_sig!("()V"), &[])?;
            Ok(())
        });
        if let Err(error) = disabled {
            eprintln!("be-host: the push distributor was not told to unregister: {error}");
        }
        ask_root(PushAskKind::Address(None), Box::new(|_| {}));
        note_changed();
        reply(Ok(()));
    }));
    refresh();
}

/// Reads whether this device shows pushes from the activity (`MainActivity.pushState`).
fn refresh() {
    let state = on_activity(|env, activity| {
        env.call_method(activity, jni_str!("pushState"), jni_sig!("()I"), &[])?
            .i()
    });
    set_state(match state {
        Ok(1) => PushDevice::Off,
        Ok(2) => PushDevice::On,
        Ok(3) => PushDevice::Denied,
        _ => PushDevice::Unsupported,
    });
}

/// Asks the activity to turn pushes on (`MainActivity.pushEnable`), from any thread.
fn enable(vapid: Option<String>) {
    let enabled = on_activity(|env, activity| {
        let vapid = match &vapid {
            Some(vapid) => JObject::from(env.new_string(vapid)?),
            None => JObject::null(),
        };
        env.call_method(
            activity,
            jni_str!("pushEnable"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&vapid)],
        )?;
        Ok(())
    });
    if let Err(error) = enabled {
        eprintln!("be-host: pushes were not turned on: {error}");
    }
    note_changed();
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let joined = chunk.iter().enumerate().fold(0u32, |joined, (at, byte)| {
            joined | u32::from(*byte) << (16 - 8 * at)
        });
        for at in 0..=chunk.len() {
            text.push(char::from(
                ALPHABET[(joined >> (18 - 6 * at)) as usize & 63],
            ));
        }
    }
    text
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_PushReceiver_nativeNewEndpoint<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    files: JString<'local>,
    endpoint: JString<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let files = PathBuf::from(files.try_to_string(env)?);
        let endpoint = endpoint.try_to_string(env)?;
        if let Some(PushAnswer::Done(Err(error))) = ask(files, PushAskKind::Address(Some(endpoint)))
        {
            eprintln!("be-host: the push endpoint was not registered: {error}");
        }
        note_changed();
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_PushReceiver_nativeUnregistered<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    files: JString<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let files = PathBuf::from(files.try_to_string(env)?);
        if let Some(PushAnswer::Done(Err(error))) = ask(files, PushAskKind::Address(None)) {
            eprintln!("be-host: the push endpoint was not forgotten: {error}");
        }
        note_changed();
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// Opens a push the distributor handed over, which the instance decrypts with this device's
/// keys (`ReceivedPush::Sealed`): the notification's title, body, organization and block, or
/// null for a push to drop.
// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_PushReceiver_nativeMessage<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    files: JString<'local>,
    body: JByteArray<'local>,
) -> jobjectArray {
    env.with_env(|env| -> Result<jobjectArray, JniError> {
        let files = PathBuf::from(files.try_to_string(env)?);
        let body = env.convert_byte_array(&body)?;
        let Some(PushAnswer::Shown(Some(shown))) =
            ask(files, PushAskKind::Open(ReceivedPush::Sealed(body)))
        else {
            return Ok(std::ptr::null_mut());
        };
        let organization = Uuid::from_bytes(shown.organization).to_string();
        let block = Uuid::from_bytes(shown.block).to_string();
        let string_class = env.find_class(jni_str!("java/lang/String"))?;
        let fields = env.new_object_array(4, &string_class, JObject::null())?;
        for (index, field) in [shown.title, shown.body, organization, block]
            .into_iter()
            .enumerate()
        {
            let field = env.new_string(field)?;
            fields.set_element(env, index, &field)?;
        }
        Ok(fields.into_raw())
    })
    .resolve::<LogErrorAndDefault>()
}

/// A notification was pressed (`MainActivity`): the activity's root opens its block.
// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_MainActivity_nativeOpen<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    organization: JString<'local>,
    block: JString<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let organization = organization.try_to_string(env)?;
        let block = block.try_to_string(env)?;
        if let (Ok(organization), Ok(block)) = (organization.parse::<Uuid>(), block.parse::<Uuid>())
        {
            ask_root(
                PushAskKind::Pressed {
                    organization: organization.into_bytes(),
                    block: block.into_bytes(),
                },
                Box::new(|_| {}),
            );
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// The permission to notify was answered, or the distributor was asked to register or
/// unregister: the host reads the state again.
// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_MainActivity_nativePushChanged<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
) {
    note_changed();
}
