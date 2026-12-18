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
    be_host_staged::discovery::block_type(content_type).is_some()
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
        sources.push(staged(&app, &module).await.declaring(declared));
    }
    sources
}

/// The type module of each app discovery found (`be_host_staged::discovery::manifests`), each read
/// through `be_host_staged::discovery::open` when it first starts: from the bundle beside the
/// executable, or from what `be_host_staged::discovery::use_assets` serves. be-host's stack runs these
/// beside its own types; `be` runs only these (projects/be3/guides/type_modules.md, "Hosts").
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub fn app_sources() -> Vec<Source> {
    type_modules()
        .map(|(app, module, declared)| staged(&app, &module).declaring(declared))
        .collect()
}

/// Each found app with a type module: its id, the module's file and the types it declares.
#[cfg(not(test))]
fn type_modules() -> impl Iterator<Item = (String, String, Vec<Uuid>)> {
    be_host_staged::discovery::manifests()
        .into_iter()
        .filter_map(|manifest| {
            let module = manifest.type_module()?.to_owned();
            let declared = manifest
                .block_types
                .iter()
                .map(|block_type| Uuid::from_bytes(block_type.content_type()))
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
    sources
}

#[cfg(test)]
pub static CRASH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
struct Crashing(be_type_example_counter::BlockTypes);

#[cfg(test)]
impl Guest for Crashing {
    fn start(waker: Waker, outbound: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self(be_type_example_counter::BlockTypes::start(
            waker, outbound,
        )?))
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        woken: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        if CRASH.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return Err("the test stopped the type module".to_owned());
        }
        self.0.step(inbound, woken, outbound)
    }
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn staged(name: &str, module: &str) -> Source {
    let entry = module.to_owned();
    be_block_type_host::modules::wasm(name, be_host_staged::staged_tag(module), move |host| {
        host.load_from(&entry, be_host_staged::discovery::open)
    })
}

#[cfg(all(not(test), target_arch = "wasm32", not(be_guest)))]
async fn staged(name: &str, module: &str) -> Source {
    be_block_type_host::modules::web(
        name,
        module.to_owned(),
        be_host_staged::staged_tag(module).await,
    )
}

#[cfg(be_guest)]
thread_local! {
    /// The session tag of each app's type module, by the app's id (`hand_tags`).
    static TAGS: std::cell::RefCell<std::collections::HashMap<String, be_sdk_type_api::SessionTag>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The session tag of each app's type module, by the app's id, in place of those handed before:
/// the module's hash (projects/be3/guides/type_modules.md, staged beside it as `NAME.sha256`), which a guest
/// cannot read, so its host hands them in with the apps (`be3:stack`'s `start`).
#[cfg(be_guest)]
pub fn hand_tags(tags: impl IntoIterator<Item = (String, [u8; 32])>) {
    let tags = tags
        .into_iter()
        .map(|(app, tag)| (app, be_sdk_type_api::SessionTag(tag)))
        .collect();
    TAGS.set(tags);
}

/// A guest's staged type module, which starts through the sandbox its spawner granted it
/// (be-block-type-host's `modules::sandboxed`), under the tag its host handed in (`hand_tags`).
#[cfg(all(not(test), be_guest))]
async fn staged(name: &str, _module: &str) -> Source {
    let tag = TAGS
        .with_borrow(|tags| tags.get(name).copied())
        .ok_or_else(|| format!("the stack was handed no session tag for {name}'s type module"));
    be_block_type_host::modules::sandboxed(name, name.to_owned(), tag)
}
