//! The browser's half of `be3:capabilities`
//! (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md): what a granted instance's
//! worker answers its capability calls with, in the worker itself, as natively they are answered
//! on its thread. be-wasm-guest-host's `guest.js` hands it every frame the guest sends (`route`),
//! keeps the ones it gives back for the page, and steps the guest with what its calls answered
//! (`answers`) when it asks (the `step` it was started with), reporting that step as one its own
//! host ran. The answering is be-wasm-capabilities-host's `Serving`, native `Capable`'s; this
//! adds only the browser's network (`net`), the page's sound (`audio`) and its timer, `setTimeout` on the clock WASI reads to
//! the guest as its monotonic one, which follows the page's frame clock while the page holds it
//! (`hold_clock`).

mod audio;
mod net;

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use be_wasm_capabilities_host::{Grants, Net, Regrant, Role, Serving, Timers};
use be_wasm_guest_host::pipe::{Change, End, Handed};
use js_sys::{Array, Function, Uint8Array};
use wasm_bindgen::{JsCast, prelude::*};

thread_local! {
    /// The one instance this worker runs, once started.
    static SERVING: RefCell<Option<Serving>> = const { RefCell::new(None) };
    /// What `guest.js` steps the guest with when asked.
    static STEP: RefCell<Option<Function>> = const { RefCell::new(None) };
    static SLEEPS: RefCell<Sleeps> = RefCell::default();
}

/// Starts answering the instance's capability calls, granted `net` and `timers` or not, `audio`
/// if it is the page's end of a channel to Web Audio (`audio`) rather than null, and the
/// sandbox if its spawner granted it (`sandbox`, as be-wasm-sandbox-host hands it on, else null),
/// which runs the instance's children from this worker as natively from its thread; and asks
/// `step` (called with nothing, later, from the browser's own task) for a step of the guest
/// whenever answers wait for it.
#[wasm_bindgen]
pub fn start(
    net: bool,
    timers: bool,
    audio: JsValue,
    sandbox: JsValue,
    step: Function,
) -> Result<(), JsError> {
    let sandbox = match sandbox.is_null() || sandbox.is_undefined() {
        true => None,
        false => Some(granted_sandbox(&sandbox)?),
    };
    STEP.set(Some(step));
    let serving = Serving::new(Grants {
        net: net.then(|| Arc::new(crate::net::Browser) as Arc<dyn Net>),
        timers: timers.then(|| Arc::new(Timeouts) as Arc<dyn Timers>),
        audio: audio.dyn_into::<web_sys::MessagePort>().ok().map(|page| {
            crate::audio::start(page);
            Arc::new(crate::audio::WebAudio) as Arc<dyn be_wasm_capabilities_host::Audio>
        }),
        sandbox,
        // The web host offers no platform extension yet.
        extensions: Vec::new(),
    });
    serving.set_step(Arc::new(|| {
        STEP.with_borrow(|step| {
            if let Some(step) = step {
                // A failure here is the guest's worker's to report.
                let _ = step.call0(&JsValue::NULL);
            }
        });
    }));
    SERVING.set(Some(serving));
    Ok(())
}

/// The sandbox its spawner handed the instance, whose instances' sound goes through this worker's
/// own channel to the page.
fn granted_sandbox(value: &JsValue) -> Result<be_wasm_capabilities_host::MakeInterface, JsError> {
    be_wasm_sandbox_host::granted_sandbox(value, crate::audio::reach)
        .map_err(|why| JsError::new(&why))
}

/// Gives the instance `what` (`net`, `audio`, `sandbox`, `extension` or `sibling`) while it runs, or takes it back
/// (`given`), as its spawner asked (`be3:sandbox`'s `instance.grant`): `value` is the page's end
/// of a new channel to Web Audio for sound given, the sandbox as `start` takes it, the
/// extension's name and whether it is held with its shell-only part, or the name of what it holds
/// of another instance or serves it, whether it serves it, and what the spawner knows its end by
/// and the end's port, or how many messages its holder had sent (`pipe::Change`). Taking one
/// back ends what it holds with `denied`.
#[wasm_bindgen]
pub fn regrant(what: &str, given: bool, value: JsValue) -> Result<(), JsError> {
    let regrant = match what {
        "net" => Regrant::Net(given.then(|| Arc::new(crate::net::Browser) as Arc<dyn Net>)),
        "audio" => Regrant::Audio(match value.dyn_into::<web_sys::MessagePort>() {
            Ok(page) if given => {
                crate::audio::stop();
                crate::audio::start(page);
                Some(Arc::new(crate::audio::WebAudio) as Arc<dyn be_wasm_capabilities_host::Audio>)
            }
            _ => None,
        }),
        "sandbox" => Regrant::Sandbox(match given {
            true => Some(granted_sandbox(&value)?),
            false => None,
        }),
        // Its name, and whether it is held with its shell-only part.
        "extension" => {
            let held = Array::from(&value);
            Regrant::Extension(
                held.get(0).as_string().unwrap_or_default(),
                given.then(|| be_wasm_capabilities_host::GivenExtension {
                    shell: held.get(1).is_truthy(),
                    interface: None,
                }),
            )
        }
        "sibling" => {
            let value = Array::from(&value);
            let serves = value.get(1).is_truthy();
            let number = value.get(2).as_f64().unwrap_or_default() as u32;
            Regrant::Sibling(
                value.get(0).as_string().unwrap_or_default(),
                match serves {
                    true => Role::Serves,
                    false => Role::Holds,
                },
                match value.get(3).dyn_into() {
                    Ok(port) if given => {
                        Change::Given(End::over(Handed { port, end: number }, !serves))
                    }
                    _ => Change::TakenBack { sent: number },
                },
            )
        }
        _ => return Err(JsError::new(&format!("no grant is named {what}"))),
    };
    let audio_taken = matches!(regrant, Regrant::Audio(None));
    SERVING.with_borrow_mut(|serving| {
        if let Some(serving) = serving {
            serving.regrant(regrant);
        }
    });
    // Its streams ended above; the page's channel goes with them.
    if audio_taken {
        crate::audio::stop();
    }
    Ok(())
}

/// How much of a frame's start `claims` needs.
#[wasm_bindgen]
pub fn claim_head() -> usize {
    be_wasm_capabilities_host::CLAIM_HEAD
}

/// Whether a frame the guest sent, of which `head` is the start (`claim_head` bytes), is one of
/// its capability calls', which `route` takes: `guest.js` hands over only those, so the page's
/// frames, however large, are not copied in.
#[wasm_bindgen]
pub fn claims(head: &[u8]) -> bool {
    SERVING.with_borrow_mut(|serving| serving.as_mut().is_some_and(|serving| serving.claims(head)))
}

/// Takes the capability frames among `frames`, which the guest sent and `claims` claimed, and
/// answers any it does not take, for the page.
#[wasm_bindgen]
pub fn route(frames: Array) -> Array {
    let frames: Vec<Vec<u8>> = frames
        .iter()
        .map(|frame| frame.unchecked_into::<Uint8Array>().to_vec())
        .collect();
    let onward = SERVING.with_borrow_mut(|serving| match serving {
        Some(serving) => serving.route(frames),
        None => frames,
    });
    to_array(onward)
}

/// Whether its spawner is to wait for what the instance's capabilities have left to do as a step
/// ends (`Serving::unsettled`).
#[wasm_bindgen]
pub fn busy() -> bool {
    SERVING.with_borrow(|serving| {
        serving
            .as_ref()
            .is_some_and(|serving| serving.unsettled().is_some())
    })
}

/// Sends other instances what the step that ends sent them, and answers what its spawner is to
/// hear of that and of what the step took in from them (`pipe::crossed`).
#[wasm_bindgen]
pub fn crossed() -> Array {
    SERVING.with_borrow_mut(|serving| {
        if let Some(serving) = serving {
            serving.take_crossing().send();
        }
    });
    be_wasm_guest_host::pipe::crossed()
}

/// Lets go of everything the instance held, once it stopped (it failed, or its worker is shutting
/// down): its sockets close, its sleeps are cleared and nothing asks for its steps again.
#[wasm_bindgen]
pub fn stop() {
    SERVING.take();
    crate::audio::stop();
    STEP.take();
    let sleeps = SLEEPS.take();
    for sleep in sleeps.held.into_values() {
        scope().clear_timeout_with_handle(sleep.timeout);
    }
}

/// What the instance's capability calls answered since, for its next step: unless it `steps`
/// anyway, nothing while that is only that the calls it canceled ended.
#[wasm_bindgen]
pub fn answers(steps: bool) -> Array {
    to_array(SERVING.with_borrow_mut(|serving| {
        serving
            .as_mut()
            .map(|serving| serving.take_answers(steps))
            .unwrap_or_default()
    }))
}

fn to_array(frames: Vec<Vec<u8>>) -> Array {
    frames
        .iter()
        .map(|frame| JsValue::from(Uint8Array::from(frame.as_slice())))
        .collect()
}

/// The worker's `setTimeout`, timing the clock WASI reads to the guest as its monotonic one
/// (be-host's `wasi.js`: the page's time origin plus `performance.now()`, in nanoseconds).
struct Timeouts;

#[derive(Default)]
struct Sleeps {
    next: u32,
    held: HashMap<u32, Sleep>,
    /// The closures of sleeps that fired, which cannot go while the browser still calls them:
    /// let go of at the next sleep.
    spent: Vec<Closure<dyn FnMut()>>,
}

struct Sleep {
    fire: Box<dyn FnOnce() + Send>,
    /// When it falls due, on `monotonic`'s clock.
    at: f64,
    timeout: i32,
    canceled: Arc<AtomicBool>,
    /// What the browser calls, kept until it does or the sleep is canceled.
    called: Closure<dyn FnMut()>,
}

pub(crate) fn scope() -> web_sys::WorkerGlobalScope {
    js_sys::global().unchecked_into()
}

/// Where the page holds the clock, in milliseconds, while its frame clock is stopped
/// (`guest.js`'s `holdClock`).
fn held() -> Option<f64> {
    js_sys::Reflect::get(&js_sys::global(), &"be3HeldClock".into())
        .ok()
        .and_then(|held| held.as_f64())
}

/// The monotonic clock WASI reads to the guest, in milliseconds: where the page holds it, or
/// the page's time origin plus `performance.now()`. Best-effort, unlike wasi.js's it may read
/// behind where it was held once let go.
fn monotonic() -> f64 {
    held().unwrap_or_else(|| {
        scope().performance().map_or(0.0, |performance| {
            performance.time_origin() + performance.now()
        })
    })
}

/// The page held its clock somewhere else, or let it go (`guest.js`'s `holdClock`): each sleep
/// is timed again, so one it reached fires and the rest wait for it.
#[wasm_bindgen]
pub fn hold_clock() {
    SLEEPS.with_borrow_mut(|sleeps| {
        for sleep in sleeps.held.values_mut() {
            scope().clear_timeout_with_handle(sleep.timeout);
            sleep.timeout = timeout(&sleep.called, sleep.at);
        }
    });
    SERVING.with_borrow_mut(|serving| {
        if let Some(serving) = serving {
            serving.clock_held(held());
        }
    });
}

impl Timers for Timeouts {
    fn at(&self, at: u64, fire: Box<dyn FnOnce() + Send>) -> Arc<AtomicBool> {
        let canceled = Arc::new(AtomicBool::new(false));
        SLEEPS.with_borrow_mut(|sleeps| {
            sleeps.spent.clear();
            let id = sleeps.next;
            sleeps.next = sleeps.next.wrapping_add(1);
            let called = Closure::<dyn FnMut()>::new(move || fired(id));
            let at = at as f64 / 1e6;
            let timeout = timeout(&called, at);
            sleeps.held.insert(
                id,
                Sleep {
                    fire,
                    at,
                    timeout,
                    canceled: Arc::clone(&canceled),
                    called,
                },
            );
        });
        canceled
    }

    fn cancel(&self, canceled: &Arc<AtomicBool>) {
        canceled.store(true, Ordering::Release);
        let gone = SLEEPS.with_borrow_mut(|sleeps| {
            let id = sleeps
                .held
                .iter()
                .find_map(|(id, sleep)| Arc::ptr_eq(&sleep.canceled, canceled).then_some(*id))?;
            sleeps.held.remove(&id)
        });
        if let Some(sleep) = gone {
            scope().clear_timeout_with_handle(sleep.timeout);
        }
    }
}

/// Has the browser call `called` once `monotonic` reaches `at`, or as near it as one timeout
/// reaches (`i32::MAX` milliseconds), after which `fired` waits again. A clock the page holds
/// short of `at` arms nothing: `hold_clock` times it again as the page moves it.
fn timeout(called: &Closure<dyn FnMut()>, at: f64) -> i32 {
    if held().is_some_and(|held| held < at) {
        return -1;
    }
    let delay = (at - monotonic()).max(0.0).ceil();
    scope()
        .set_timeout_with_callback_and_timeout_and_arguments_0(
            called.as_ref().unchecked_ref(),
            delay.min(f64::from(i32::MAX)) as i32,
        )
        .unwrap_or(-1)
}

/// The sleep `id` fell due: what it waits on hears it, outside any borrow of the sleeps, unless
/// it was further off than one timeout reaches, when it waits again.
fn fired(id: u32) {
    let sleep = SLEEPS.with_borrow_mut(|sleeps| {
        let held = sleeps.held.get_mut(&id)?;
        if monotonic() < held.at {
            held.timeout = timeout(&held.called, held.at);
            return None;
        }
        let sleep = sleeps.held.remove(&id)?;
        sleeps.spent.push(sleep.called);
        Some((sleep.fire, sleep.canceled))
    });
    if let Some((fire, canceled)) = sleep
        && !canceled.load(Ordering::Acquire)
    {
        fire();
    }
}
