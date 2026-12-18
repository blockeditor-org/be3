//! What the page's push notifications (web/push.js, web/sw.js) call into the host:
//! subscribing registers an endpoint with the server, the service worker hands a push
//! to be opened and named, and pressing a notification asks the host to open its block.
//! Each goes through the root to the stack's instance it reaches (`root::push`).
//! projects/be3/guides/blocks/server.md, "Notifications", has the design.

use be_block_protocol::PushMessage;
use uuid::Uuid;
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use web_sys::js_sys;

/// What the stack the root reaches answered `ask`.
async fn asked_root(
    ask: be_wasm_root_api::PushAskKind,
) -> Result<be_wasm_root_api::PushAnswer, JsValue> {
    crate::root::push::ask(ask)
        .await
        .ok_or_else(|| JsValue::from_str("the root stopped"))
}

/// What a `PushAnswer::Done` said.
fn done(answer: be_wasm_root_api::PushAnswer) -> Result<(), JsValue> {
    match answer {
        be_wasm_root_api::PushAnswer::Done(done) => done.map_err(|error| JsValue::from_str(&error)),
        other => Err(JsValue::from_str(&format!("the root answered {other:?}"))),
    }
}

/// The server's VAPID public key, which the browser subscribes with.
#[wasm_bindgen]
pub async fn push_server_key() -> Result<Vec<u8>, JsValue> {
    // A page entry the host can call before beui_start: the page never waits.
    be_wasm_threads::initialize_page();
    match asked_root(be_wasm_root_api::PushAskKind::Key).await? {
        be_wasm_root_api::PushAnswer::Key(key) => key.map_err(|error| JsValue::from_str(&error)),
        other => Err(JsValue::from_str(&format!("the root answered {other:?}"))),
    }
}

/// Registers the subscription the browser made.
#[wasm_bindgen]
pub async fn push_register(address: String, p256dh: Vec<u8>, auth: Vec<u8>) -> Result<(), JsValue> {
    // A page entry the host can call before beui_start: the page never waits.
    be_wasm_threads::initialize_page();
    let endpoint = be_wasm_stack_api::PushEndpoint {
        service: be_wasm_stack_api::PushService::WebPush,
        address,
        p256dh,
        auth,
    };
    done(asked_root(be_wasm_root_api::PushAskKind::Register(endpoint)).await?)
}

#[wasm_bindgen]
pub async fn push_unregister(address: String) -> Result<(), JsValue> {
    // A page entry the host can call before beui_start: the page never waits.
    be_wasm_threads::initialize_page();
    done(asked_root(be_wasm_root_api::PushAskKind::Unregister(address)).await?)
}

/// Opens a push the service worker received: `{ title, body, block, organization }` for its
/// notification (the block and organization the push was sealed about), or
/// null when this device cannot open it (no key yet, another block's, too old).
#[wasm_bindgen]
pub async fn push_open(bytes: Vec<u8>) -> Result<JsValue, JsValue> {
    // A page entry the host can call before beui_start: the page never waits.
    be_wasm_threads::initialize_page();
    if PushMessage::decode(&bytes).is_none() {
        return Ok(JsValue::NULL);
    }
    let opened =
        be_wasm_root_api::PushAskKind::Open(be_wasm_stack_api::ReceivedPush::Opened(bytes));
    let Ok(be_wasm_root_api::PushAnswer::Shown(Some(shown))) = asked_root(opened).await else {
        return Ok(JsValue::NULL);
    };
    notification(
        shown.title,
        shown.body,
        Uuid::from_bytes(shown.organization),
        Uuid::from_bytes(shown.block),
    )
}

/// The notification the service worker shows: `{ title, body, block, organization }`.
fn notification(
    title: String,
    body: String,
    organization: Uuid,
    block: Uuid,
) -> Result<JsValue, JsValue> {
    let answer = js_sys::Object::new();
    js_sys::Reflect::set(&answer, &"title".into(), &title.into())?;
    js_sys::Reflect::set(&answer, &"body".into(), &body.into())?;
    js_sys::Reflect::set(&answer, &"block".into(), &block.to_string().into())?;
    js_sys::Reflect::set(
        &answer,
        &"organization".into(),
        &organization.to_string().into(),
    )?;
    Ok(answer.into())
}

/// A notification was pressed: the root opens its block.
#[wasm_bindgen]
pub fn push_open_block(organization: String, block: String) {
    // A page entry the host can call before beui_start: the page never waits.
    be_wasm_threads::initialize_page();
    let (Ok(organization), Ok(block)) = (organization.parse::<Uuid>(), block.parse::<Uuid>())
    else {
        return;
    };
    let pressed = be_wasm_root_api::PushAskKind::Pressed {
        organization: organization.into_bytes(),
        block: block.into_bytes(),
    };
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(Err(why)) = asked_root(pressed).await.map(done) {
            web_sys::console::warn_1(&why);
        }
    });
}

fn push() -> Option<JsValue> {
    js_sys::Reflect::get(&js_sys::global(), &"bePush".into())
        .ok()
        .filter(|push| !push.is_undefined())
}

/// Calls `bePush.method()` (host.js) and awaits what it returns.
async fn call(method: &str) -> Result<JsValue, String> {
    let push = push().ok_or("This browser cannot show notifications.")?;
    let function = js_sys::Reflect::get(&push, &method.into())
        .and_then(|function| function.dyn_into::<js_sys::Function>())
        .map_err(|_| format!("bePush.{method} is missing"))?;
    let promise = function.call0(&push).map_err(|error| error_text(&error))?;
    wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&promise))
        .await
        .map_err(|error| error_text(&error))
}

fn error_text(error: &JsValue) -> String {
    match error.clone().dyn_into::<js_sys::Error>() {
        Ok(error) => String::from(error.message()),
        Err(error) => error.as_string().unwrap_or_else(|| "failed".to_owned()),
    }
}

/// Reads this browser's state (`bePush.state`) into the host's.
async fn refresh() {
    use be_host_base::push_device::{PushDevice, set_state};
    let state = match call("state").await.ok().and_then(|state| state.as_string()) {
        Some(state) => match state.as_str() {
            "on" => PushDevice::On,
            "off" => PushDevice::Off,
            "denied" => PushDevice::Denied,
            _ => PushDevice::Unsupported,
        },
        None => PushDevice::Unsupported,
    };
    set_state(state);
}

/// Lets apps turn pushes on this browser on and off (`host-services.set-push-device`), and
/// reads what it does now.
pub(crate) fn install() {
    be_host_base::push_device::install(std::rc::Rc::new(|on, reply| {
        wasm_bindgen_futures::spawn_local(async move {
            let done = call(if on { "enable" } else { "disable" }).await;
            refresh().await;
            reply(done.map(|_| ()));
        });
    }));
    wasm_bindgen_futures::spawn_local(refresh());
}

/// Drops this browser's subscription (`bePush.unsubscribe`), once no account is signed in on
/// this device: the stack forgot its endpoint with the server as it signed out.
pub(crate) fn unsubscribe() {
    wasm_bindgen_futures::spawn_local(async {
        if let Err(error) = call("unsubscribe").await {
            web_sys::console::warn_1(&JsValue::from_str(&format!(
                "be-host: the browser's push subscription was not dropped: {error}"
            )));
        }
        refresh().await;
    });
}

/// Tells the server about this browser's subscription for the open organization
/// (`bePush.sync`): the push service may have replaced it, and an endpoint is registered per
/// organization.
pub(crate) fn sync() {
    wasm_bindgen_futures::spawn_local(async {
        let _ = call("sync").await;
    });
}
