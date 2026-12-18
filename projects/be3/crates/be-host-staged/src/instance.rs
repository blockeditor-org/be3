//! What the block stack's instance is handed of the staged apps as it starts, and the session tag
//! of a staged type module, which a guest cannot read.

/// The session tag staged beside `module` (be-tool-package's stage writes NAME.sha256).
#[cfg(not(be_guest))]
fn tag_name(module: &str) -> String {
    format!("{}.sha256", module.strip_suffix(".wasm").unwrap_or(module))
}

#[cfg(not(be_guest))]
fn parse_tag(
    name: &str,
    read: Result<Vec<u8>, String>,
) -> Result<be_sdk_type_api::SessionTag, String> {
    let hex = String::from_utf8(read?).map_err(|error| error.to_string())?;
    let hex = hex.trim().as_bytes();
    let mut tag = [0; 32];
    if hex.len() != 64 {
        return Err(format!("{name} holds no hash"));
    }
    for (byte, pair) in tag.iter_mut().zip(hex.chunks(2)) {
        let pair = std::str::from_utf8(pair).map_err(|_| format!("{name} holds no hash"))?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| format!("{name} holds no hash"))?;
    }
    Ok(be_sdk_type_api::SessionTag(tag))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn staged_tag(module: &str) -> Result<be_sdk_type_api::SessionTag, String> {
    let name = tag_name(module);
    let read = crate::discovery::open(&name).and_then(be_wasm_host::Stored::into_bytes);
    parse_tag(&name, read)
}

/// What the block stack's instance is handed of the bundle beside the executable
/// (`be3:stack`'s `start`): the build's metadata, and each app's manifest name and text with its
/// type module's session tag, which a guest cannot read. Every manifest read goes, so the
/// instance's discovery reports those it refuses; one whose tag cannot be read goes without it.
#[cfg(not(target_arch = "wasm32"))]
pub fn staged_for_instance() -> (Option<String>, Vec<be_wasm_stack_api::StagedApp>) {
    let (build, manifests) = crate::discovery::bundle().into_parts();
    let apps = manifests
        .into_iter()
        .map(|(name, manifest)| {
            let tag = type_module(&manifest).map(|module| staged_tag(&module));
            staged_app(name, manifest, tag)
        })
        .collect();
    (build, apps)
}

/// What the block stack's instance is handed of the apps the page staged, as natively of the
/// bundle beside the executable: those the page read as it started (`discovery::load`).
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub async fn staged_for_instance() -> (Option<String>, Vec<be_wasm_stack_api::StagedApp>) {
    let (build, manifests) = crate::discovery::fetched()
        .map(crate::discovery::Read::into_parts)
        .unwrap_or_default();
    let mut apps = Vec::with_capacity(manifests.len());
    for (name, manifest) in manifests {
        let tag = match type_module(&manifest) {
            Some(module) => Some(staged_tag(&module).await),
            None => None,
        };
        apps.push(staged_app(name, manifest, tag));
    }
    (build, apps)
}

/// The type module the manifest `manifest` names, if it parses and names one.
#[cfg(not(be_guest))]
fn type_module(manifest: &str) -> Option<String> {
    be_sdk_manifest::manifest_from_json(manifest)
        .ok()
        .and_then(|parsed| parsed.type_module().map(str::to_owned))
}

/// The app `name` as the instance is handed it, with its type module's session tag where it has
/// one and it was read.
#[cfg(not(be_guest))]
fn staged_app(
    name: String,
    manifest: String,
    tag: Option<Result<be_sdk_type_api::SessionTag, String>>,
) -> be_wasm_stack_api::StagedApp {
    let type_module_tag = tag.and_then(|tag| match tag {
        Ok(tag) => Some(tag.0),
        Err(error) => {
            eprintln!("be-host-staged: {name}'s type module has no tag: {error}");
            None
        }
    });
    be_wasm_stack_api::StagedApp {
        name,
        manifest,
        type_module_tag,
    }
}

#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub async fn staged_tag(module: &str) -> Result<be_sdk_type_api::SessionTag, String> {
    let name = tag_name(module);
    let read = be_host_base::platform::http::get(name.clone(), Vec::new()).await;
    parse_tag(&name, read)
}
