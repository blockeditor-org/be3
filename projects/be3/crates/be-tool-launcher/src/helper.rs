use std::path::{Path, PathBuf};

use be_tool_build_helper_protocol::{self as protocol, Manifest, Refusal, Status, platform};

use crate::net::{Http, get};

pub(crate) const HELPER: &str = "https://api.be3.pfg.pw/build";
pub(crate) const PUBLIC: &str = "https://be3-ci.b-cdn.net";
const GATEWAY_HEADER: &str = "Be3-Gateway-Authorization";
const KEY_VARIABLE: &str = "BE3_AUTHORIZATION";
const KEY_FILE: &str = "gateway-authorization";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Product {
    Host,
    #[cfg(not(target_os = "android"))]
    Demo,
    #[cfg(target_os = "android")]
    Launcher,
}

impl Product {
    pub(crate) fn wire(self) -> protocol::Product {
        match self {
            Product::Host if cfg!(target_os = "android") => protocol::Product::Android,
            Product::Host => protocol::Product::Native(platform()),
            #[cfg(not(target_os = "android"))]
            Product::Demo => protocol::Product::BeuiDemo(platform()),
            #[cfg(target_os = "android")]
            Product::Launcher => protocol::Product::LauncherAndroid,
        }
    }

    pub(crate) fn name(self) -> String {
        self.wire().name()
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Product::Host => "be-host",
            #[cfg(not(target_os = "android"))]
            Product::Demo => "beui's demo",
            #[cfg(target_os = "android")]
            Product::Launcher => "its launcher",
        }
    }

    pub(crate) fn executable(self) -> String {
        let name = match self {
            Product::Host if cfg!(target_os = "android") => return "be-host.apk".to_owned(),
            #[cfg(target_os = "android")]
            Product::Launcher => return "be-launcher.apk".to_owned(),
            Product::Host => "be-host",
            #[cfg(not(target_os = "android"))]
            Product::Demo => "beui-demo",
        };
        if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_owned()
        }
    }
}

/// Reads a published build's manifest, refusing one that names a file outside the build or by
/// anything but a sha256.
pub(crate) fn parse_manifest(document: &[u8]) -> Result<Manifest, String> {
    let manifest: Manifest = serde_json::from_slice(document)
        .map_err(|error| format!("the build helper described the build as {error}"))?;
    for file in &manifest.files {
        let plain = !file.path.is_empty()
            && !file.path.starts_with('/')
            && file
                .path
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..");
        let hashed =
            file.sha256.len() == 64 && file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !plain || !hashed {
            return Err(format!(
                "the build helper named a file {} {}",
                file.path, file.sha256
            ));
        }
    }
    Ok(manifest)
}

pub(crate) fn file_url(sha256: &str) -> String {
    protocol::file_url(PUBLIC, sha256)
}

pub(crate) struct Helper<'a> {
    pub(crate) http: &'a mut dyn Http,
    pub(crate) key: String,
}

impl Helper<'_> {
    fn url(product: Product, commit: &str) -> String {
        format!("{HELPER}/products/{}/{commit}", product.name())
    }

    fn call(&mut self, method: &str, url: &str) -> Result<(u16, Vec<u8>), String> {
        let mut body = Vec::new();
        let status = self.http.send(
            method,
            url,
            &[(GATEWAY_HEADER, self.key.as_str())],
            &mut body,
        )?;
        if status == 401 || status == 403 {
            return Err(UNAUTHORIZED.to_owned());
        }
        Ok((status, body))
    }

    fn status_from(&mut self, method: &str, url: &str) -> Result<Status, String> {
        let (code, body) = self.call(method, url)?;
        let unreadable = || {
            format!(
                "the build helper answered {code}: {}",
                String::from_utf8_lossy(&body).trim()
            )
        };
        let refused = match code {
            200 => return serde_json::from_slice::<Status>(&body).map_err(|_| unreadable()),
            404 => "The build helper knows no such build.",
            422 => "The build helper will not build it.",
            _ => return Err(unreadable()),
        };
        let refusal = serde_json::from_slice::<Refusal>(&body).map_err(|_| unreadable())?;
        Err(refusal.error.unwrap_or_else(|| refused.to_owned()))
    }

    pub(crate) fn request(&mut self, product: Product, commit: &str) -> Result<Status, String> {
        self.status_from("POST", &Self::url(product, commit))
    }

    pub(crate) fn status(&mut self, product: Product, commit: &str) -> Result<Status, String> {
        self.status_from("GET", &Self::url(product, commit))
    }

    pub(crate) fn log(
        &mut self,
        product: Product,
        commit: &str,
        from: usize,
    ) -> Result<Vec<u8>, String> {
        let url = format!("{}/log?from={from}", Self::url(product, commit));
        let (code, body) = self.call("GET", &url)?;
        if code != 200 {
            return Err(format!("the build helper answered {code} for the log"));
        }
        Ok(body)
    }
}

pub(crate) const UNAUTHORIZED: &str = "The build helper refused the gateway key.";
pub(crate) const NO_KEY: &str = "Enter the API gateway's key to build.";

pub(crate) fn manifest(http: &mut dyn Http, url: &str) -> Result<Manifest, String> {
    let (code, body) = get(http, url, &[])?;
    if code != 200 {
        return Err(format!("{url} answered {code}"));
    }
    parse_manifest(&body)
}

/// The gateway key, read as every tool reads one (be_lib_prompt::Saved): from BE3_AUTHORIZATION, then
/// the saved file, which on Android is in the app's own files rather than a config directory.
pub(crate) fn key(files: &Path) -> Option<String> {
    let saved = saved_key();
    saved
        .stored()
        .or_else(|| read_key(&android_key_file(files)?))
}

pub(crate) fn save_key(files: &Path, key: &str) -> Result<(), String> {
    match android_key_file(files) {
        Some(path) => be_lib_prompt::save_private(&path, &format!("{}\n", key.trim())),
        None => saved_key().save(key),
    }
    .map_err(|error| error.to_string())
}

fn saved_key() -> be_lib_prompt::Saved<'static> {
    be_lib_prompt::Saved {
        variable: KEY_VARIABLE,
        name: KEY_FILE,
        what: "api.be3.pfg.pw gateway key",
        checkout: None,
    }
}

fn read_key(path: &Path) -> Option<String> {
    let key = std::fs::read_to_string(path).ok()?.trim().to_owned();
    (!key.is_empty()).then_some(key)
}

fn android_key_file(files: &Path) -> Option<PathBuf> {
    cfg!(target_os = "android").then(|| files.join(KEY_FILE))
}
