#[cfg(test)]
use be_wasm_guest_abi::{Flow, Guest, Waker};
use uuid::Uuid;

pub use be_block_type_host::Source;
pub(super) use be_block_type_host::{Modules, in_process};

#[cfg(not(test))]
pub fn provided(content_type: Uuid) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(types) = crate::testing::in_process() {
        return be_sdk_type_host::block_types().knows(content_type) || (types.knows)(content_type);
    }
    crate::apps::block_type(content_type).is_some()
}

#[cfg(test)]
pub fn provided(content_type: Uuid) -> bool {
    be_sdk_type_host::block_types().knows(content_type) || be_type_bundle::knows(content_type)
}

#[cfg(not(test))]
pub(super) async fn sources() -> Vec<Source> {
    let mut sources = vec![in_process::<be_sdk_type_host::BlockTypes>("host-types")];
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(types) = crate::testing::in_process() {
        sources.extend((types.sources)());
        return sources;
    }
    #[cfg(not(target_arch = "wasm32"))]
    sources.extend(app_sources());
    #[cfg(target_arch = "wasm32")]
    for (app, module, declared) in type_modules() {
        sources.push(staged(&app, &module).declaring(declared));
    }
    sources
}

/// The type module of each app discovery found (`crate::apps::manifests`), each read
/// through `be_host_shipped::open` when it first starts. be-host's stack runs these beside its own
/// types; `be` runs only these (projects/be3/guides/type_modules.md, "Hosts").
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub fn app_sources() -> Vec<Source> {
    type_modules()
        .map(|(app, module, declared)| staged(&app, &module).declaring(declared))
        .collect()
}

/// Each found app with a type module: its id, the module's file and the types it declares.
#[cfg(not(test))]
fn type_modules() -> impl Iterator<Item = (String, String, Vec<Uuid>)> {
    crate::apps::manifests().into_iter().filter_map(|manifest| {
        let module = manifest.type_module()?.to_owned();
        let declared = manifest
            .block_types
            .iter()
            .map(|block_type| block_type.content_type())
            .collect();
        Some((manifest.identity.id.clone(), module, declared))
    })
}

#[cfg(test)]
pub(super) async fn sources() -> Vec<Source> {
    let mut sources = vec![in_process::<be_sdk_type_host::BlockTypes>("host-types")];
    sources.extend(be_type_bundle::sources().into_iter().map(
        |source| match source.name.as_str() {
            "be3.counter" => be_type_bundle::in_process::<Crashing>(
                "be3.counter",
                be_type_example_counter::registrations(),
            ),
            _ => source,
        },
    ));
    if WITHOUT_COUNTER.load(std::sync::atomic::Ordering::SeqCst) {
        sources.retain(|source| source.name != "be3.counter");
    }
    sources
}

#[cfg(test)]
pub static CRASH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The stack starts as on a device the counter's app is not installed on.
#[cfg(test)]
pub static WITHOUT_COUNTER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
static HANGS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What wakes the counter's type module.
#[cfg(test)]
static WAKER: std::sync::Mutex<Option<Waker>> = std::sync::Mutex::new(None);

/// The counter's type module does nothing with what it is sent, as one that hangs, until it no
/// longer `hangs`: then it takes it all.
#[cfg(test)]
pub fn hang(hangs: bool) {
    HANGS.store(hangs, std::sync::atomic::Ordering::SeqCst);
    let waker = WAKER.lock().unwrap().clone();
    if let Some(waker) = waker.filter(|_| !hangs) {
        waker.wake();
    }
}

/// The counter's types, and what they were sent while they hung.
#[cfg(test)]
struct Crashing(be_type_example_counter::BlockTypes, Vec<Vec<u8>>);

#[cfg(test)]
impl Guest for Crashing {
    fn start(waker: Waker, outbound: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        *WAKER.lock().unwrap() = Some(waker.clone());
        let types = be_type_example_counter::BlockTypes::start(waker, outbound)?;
        Ok(Self(types, Vec::new()))
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        if CRASH.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return Err("the test stopped the type module".to_owned());
        }
        self.1.extend(inbound);
        if HANGS.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(Flow::Running);
        }
        self.0.step(std::mem::take(&mut self.1), outbound)
    }
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn staged(name: &str, module: &str) -> Source {
    let entry = module.to_owned();
    be_block_type_host::modules::wasm(name, move |host| {
        host.load_from(&entry, be_host_shipped::open)
    })
}

/// A guest's staged type module, which starts through the sandbox its spawner granted it
/// (be-block-type-host's `modules::sandboxed`) by its app's id.
#[cfg(all(not(test), be_guest))]
fn staged(name: &str, _module: &str) -> Source {
    be_block_type_host::modules::sandboxed(name, name.to_owned())
}
