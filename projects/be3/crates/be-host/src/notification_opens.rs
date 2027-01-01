//! What a notification the root showed opens when pressed (`be_wasm_root_api::ShownNotification`'s
//! `opens`), as the page's service worker and Android's intents carry it: in hex, since both keep
//! it as text. The host never reads what it says.

/// `bytes` in lowercase hex.
#[cfg(any(target_os = "android", target_arch = "wasm32", test))]
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes `text` spells in hex, or none if it spells none.
pub(crate) fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests;
