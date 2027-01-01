//! Push notifications on Android, through a UnifiedPush distributor
//! (projects/be3/decisions/android_push_via_unifiedpush.md,
//! projects/be3/guides/running/android.md, "Push notifications"). The Java side
//! (`android/java/com/be3/host`) registers with the distributor and receives its broadcasts in
//! `PushReceiver`, which may run with no activity: it loads this library and calls the `native*`
//! entries here. Each asks the root (`host.push-asks`, `ask`): the one the activity runs, while
//! there is one, else one run without a UI until it answered (`run_root`). The root keeps the
//! distributor's endpoint with this device's RFC 8291 keys, registers it with the server, and
//! opens what the distributor hands over.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use be_host_base::push_device::set_state;
use be_lib_ui_types::PushDevice;
use be_wasm_host_types::ReceivedPush;
use be_wasm_root_api::{PushAnswer, PushAskKind};
use beui_host_window::{AndroidApp, on_activity, on_front_activity};
use jni::errors::{Error as JniError, LogErrorAndDefault};
use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::{Env, EnvUnowned, jni_sig, jni_str};

use crate::root::RootShell;
use crate::root_turns::RootTurns;

type Ask = crate::root_turns::Ask<PushAskKind, PushAnswer>;

/// Who runs the root, and what waits to be asked of it, from any thread (`serve`).
static ROOT: RootTurns<Ask> = RootTurns::new();

/// Set from any thread when the activity's notification state changed: the root's frame reads
/// it again (`serve`).
static CHANGED: AtomicBool = AtomicBool::new(false);

/// How long a receiver holds its broadcast for the root's answer, and then for a root run for it to
/// end (`nativeSettle`): together within the 10 seconds Android gives a foreground broadcast. What
/// is still unanswered then stays asked. With an activity its root answers it. Without one the
/// process may be frozen once the broadcast is done, or be ended: a push lost so was never
/// acknowledged, and the distributor may send it again.
const ANSWERED_WITHIN: Duration = Duration::from_secs(7);
const ENDED_WITHIN: Duration = Duration::from_secs(2);

/// How long a root run for a push may take to answer all it is asked, those that join it too: its
/// stack may never start. What it left unanswered is dropped, never acknowledged. The time a frozen
/// process waits counts.
const RUNS_WITHIN: Duration = Duration::from_secs(30);

thread_local! {
    /// What waits on the answers of the root this thread runs, by the id it asked by (`serve`): in
    /// the order asked, which another root is asked them in again.
    static ASKED: RefCell<BTreeMap<u64, Ask>> = const { RefCell::new(BTreeMap::new()) };
}

fn note_changed() {
    CHANGED.store(true, Ordering::SeqCst);
    be_host_base::host::wake();
}

/// Asks the activity's root `kind` of this device's pushes, answering through `answering`, from
/// any thread.
fn ask_root(kind: PushAskKind, answering: impl FnOnce(PushAnswer) + Send + 'static) {
    ROOT.ask_activity(Ask::heard(kind, answering).0);
    be_host_base::host::wake();
}

/// Asks the root `kind`, which has `answering` do what it answers: the activity's root where there
/// is an activity, else one run without a UI on `android`'s files. Returns once it has, or after
/// `ANSWERED_WITHIN`, with the answer yet to come.
fn ask(
    android: AndroidApp,
    kind: PushAskKind,
    answering: impl FnOnce(PushAnswer) + Send + 'static,
) {
    beui_host_window::forward_stdio_to_logcat();
    let (ask, answered) = Ask::heard(kind, answering);
    let runs = ROOT.ask(ask);
    be_host_base::host::wake();
    if runs {
        let started = std::thread::Builder::new()
            .name("be-push root".to_owned())
            .spawn(move || {
                ROOT.run(|asked| run_root(&android, asked));
                // Not while the activity waits for it.
                be_wasm_host::persist();
            });
        if let Err(error) = started {
            eprintln!("be-host: no root runs for a push: {error}");
            ROOT.run(|_| Vec::new());
        }
    }
    let _ = answered.recv_timeout(ANSWERED_WITHIN);
}

/// Runs the root without a UI until it answered `asked`, the activity takes over or `RUNS_WITHIN`
/// passed: what it had not answered.
fn run_root(android: &AndroidApp, asked: Vec<Ask>) -> Vec<Ask> {
    let until = Instant::now() + RUNS_WITHIN;
    crate::read_assets(android);
    let platform = match crate::host_platform::Platform::open(android.files().to_owned()) {
        Ok(platform) => platform,
        Err(error) => {
            eprintln!("be-host: the host did not open for a push: {error}");
            return Vec::new();
        }
    };
    crate::root::run_background(
        platform,
        |shell| hand_over(shell, asked),
        || !ROOT.ends() && Instant::now() < until && ASKED.with_borrow(|asked| !asked.is_empty()),
        answer,
    );
    let unanswered: Vec<_> = ASKED.take().into_values().collect();
    if !unanswered.is_empty() && !ROOT.ends() {
        let count = unanswered.len();
        eprintln!("be-host: a push's root ended with {count} of its asks unanswered");
    }
    unanswered
}

fn hand_over(shell: &mut RootShell, asked: Vec<Ask>) {
    for ask in asked {
        let id = shell.ask_push(ask.kind.clone());
        ASKED.with_borrow_mut(|asked| asked.insert(id, ask));
    }
}

/// Hands the root `shell` the asks made since and their answers back, each frame, and reads the
/// activity's notification state again once it changed.
pub(crate) fn serve(shell: &mut RootShell) {
    if !shell.background && CHANGED.swap(false, Ordering::SeqCst) {
        refresh();
    }
    hand_over(shell, ROOT.take());
    answer(shell);
}

/// Hands the asks the root `shell` answered their answers.
fn answer(shell: &mut RootShell) {
    for (id, answer) in shell.take_push_answers() {
        if let Some(ask) = ASKED.with_borrow_mut(|asked| asked.remove(&id)) {
            (ask.answering)(answer);
        }
    }
}

/// The activity's root is about to start: ends one a push runs and waits for it. Then installs
/// this device's switch (`install`). A stack too slow to end can still overlap the activity's for a
/// moment: a root leaves an instance's thread that has not ended after two seconds, and one that
/// panicked waits for none.
pub(crate) fn open_activity() {
    crate::android_activity::waits_for("a push's root to end");
    ROOT.open_activity();
    install();
}

/// Lets apps turn pushes on this device on and off (`host-services.set-push-device`): on asks the
/// activity to ask for the permission to notify and to register with the distributor, with the
/// server's VAPID key once the root gives it, since some push services take pushes only signed
/// with the key an endpoint was made for. Off unregisters from the distributor and has the root
/// forget the endpoint, which the server forgets too.
fn install() {
    be_host_base::push_device::install(std::rc::Rc::new(move |on, reply| {
        if on {
            ask_root(PushAskKind::Key, |answer| {
                let key = match answer {
                    PushAnswer::Key(Ok(key)) => Some(base64url(&key)),
                    _ => None,
                };
                enable(key);
            });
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
        ask_root(PushAskKind::Address(None), |_| {});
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

/// Turns pushes on (`MainActivity.pushEnable`), from any thread, asking what it has to in the
/// window the person is in.
fn enable(vapid: Option<String>) {
    let enabled = on_activity(|_, activity| {
        on_front_activity(|env, front| {
            let vapid = match &vapid {
                Some(vapid) => JObject::from(env.new_string(vapid)?),
                None => JObject::null(),
            };
            env.call_method(
                activity,
                jni_str!("pushEnable"),
                jni_sig!("(Lcom/be3/beui/BeuiActivity;Ljava/lang/String;)V"),
                &[JValue::Object(front), JValue::Object(&vapid)],
            )?;
            Ok(())
        })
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
    assets: JObject<'local>,
    files: JString<'local>,
    endpoint: JString<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let android = AndroidApp::from_java(env, &assets, &files)?;
        let endpoint = endpoint.try_to_string(env)?;
        ask(android, PushAskKind::Address(Some(endpoint)), |answered| {
            if let PushAnswer::Done(Err(error)) = answered {
                eprintln!("be-host: the push endpoint was not registered: {error}");
            }
            note_changed();
        });
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_PushReceiver_nativeUnregistered<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    assets: JObject<'local>,
    files: JString<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let android = AndroidApp::from_java(env, &assets, &files)?;
        ask(android, PushAskKind::Address(None), |answered| {
            if let PushAnswer::Done(Err(error)) = answered {
                eprintln!("be-host: the push endpoint was not forgotten: {error}");
            }
            note_changed();
        });
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// Waits for a root run for a push to end, once what it answered is shown.
// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_PushReceiver_nativeSettle<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
) {
    ROOT.settle(ENDED_WITHIN);
}

/// Opens a push the distributor handed over, which the instance decrypts with this device's
/// keys (`ReceivedPush::Sealed`), and has `opened` (`PushReceiver.Opened`) show it: its title, body
/// and what pressing it opens, in hex, or nulls for a push to drop.
// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_PushReceiver_nativeMessage<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    assets: JObject<'local>,
    files: JString<'local>,
    body: JByteArray<'local>,
    opened: JObject<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let android = AndroidApp::from_java(env, &assets, &files)?;
        let body = env.convert_byte_array(&body)?;
        let vm = env.get_java_vm()?;
        let opened = env.new_global_ref(&opened)?;
        ask(
            android,
            PushAskKind::Open(ReceivedPush::Sealed(body)),
            move |answered| {
                let shown = match answered {
                    PushAnswer::Shown(Ok(shown)) => shown,
                    // Not acknowledged: the distributor may send it again.
                    PushAnswer::Shown(Err(error)) | PushAnswer::Done(Err(error)) => {
                        eprintln!("be-host: a push was not opened: {error}");
                        return;
                    }
                    PushAnswer::Key(_) | PushAnswer::Done(Ok(())) => return,
                };
                let told = vm.attach_current_thread(|env| tell_opened(env, &opened, shown));
                if let Err(error) = told {
                    eprintln!("be-host: a push was not shown: {error}");
                }
            },
        );
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

fn tell_opened(
    env: &mut Env<'_>,
    opened: &JObject<'_>,
    shown: Option<be_wasm_root_api::ShownNotification>,
) -> Result<(), JniError> {
    let fields = shown.map(|shown| {
        let opens = crate::notification_opens::hex(&shown.opens);
        [shown.title, shown.body, opens]
    });
    let [title, body, opens] = match fields {
        Some([title, body, opens]) => [
            JObject::from(env.new_string(title)?),
            JObject::from(env.new_string(body)?),
            JObject::from(env.new_string(opens)?),
        ],
        None => [JObject::null(), JObject::null(), JObject::null()],
    };
    env.call_method(
        opened,
        jni_str!("opened"),
        jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"),
        &[
            JValue::Object(&title),
            JValue::Object(&body),
            JValue::Object(&opens),
        ],
    )?;
    Ok(())
}

/// A notification was pressed (`MainActivity`): hands the activity's root what it opens, in hex,
/// as `nativeMessage` gave it.
// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_host_MainActivity_nativePressed<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    opens: JString<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let opens = opens.try_to_string(env)?;
        if let Some(opens) = crate::notification_opens::unhex(&opens) {
            ask_root(PushAskKind::Pressed(opens), |_| {});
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
