//! A password as the person typed it: its bytes, zeroed when it is dropped and never printed
//! (`Debug` shows `Password(..)`). A root guest hands one to its host to check (`be3:root`'s
//! `host.unlock`, whose argument it is), and be-host checks it against the platform (the login
//! session's lock, PAM).
//!
//! Zeroing covers this value only: the text field it was typed into, the buffers that encoded
//! it and the frames that carried it are not scrubbed by it.

use be_wasm_schema::Secrecy;

/// A password as typed. It is neither cloned nor compared: the host checks it against the
/// platform and drops it. It travels as its bytes, in a frame that says it
/// holds a secret (`be_wasm_ops::secrecy`).
#[derive(be_wasm_schema::Schema)]
#[schema(unfrozen, secrecy = |_| Secrecy::Held)]
pub struct Password(Vec<u8>);

// unsafe(memory)
/// Its `Drop` zeroes its bytes, so it may be a `#[secret]` argument.
unsafe impl be_wasm_schema::ZeroesOnDrop for Password {}

impl Password {
    /// The password `bytes`, as typed.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The bytes as typed.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The text as typed, if it is UTF-8, as a platform that checks text (PAM) takes it.
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }

    /// Whether nothing was typed.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<String> for Password {
    fn from(typed: String) -> Self {
        Self(typed.into_bytes())
    }
}

impl Drop for Password {
    fn drop(&mut self) {
        be_wasm_schema::scrub(&mut self.0);
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Password(..)")
    }
}

/// A text that is a secret and yet kept and shown, as an app does a link that lets in whoever has
/// it, which it lists, compares and has copied: empty where there is none. A frame that carries one
/// says so as it does of a `Password`, which is for what is handed over once.
#[derive(Clone, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, secrecy = |secret| match secret.0.is_empty() {
    true => Secrecy::Open,
    false => Secrecy::Held,
})]
pub struct SecretText(pub String);

impl From<String> for SecretText {
    fn from(secret: String) -> Self {
        Self(secret)
    }
}

impl std::ops::Deref for SecretText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for SecretText {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SecretText(..)")
    }
}

/// Whether a view shows a field a secret is typed in, masked or not. A frame that says so says that
/// a secret may follow (`be_wasm_ops::secrecy`): what is typed there.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, secrecy = |masked| match masked.0 {
    true => Secrecy::Ahead,
    false => Secrecy::Open,
})]
pub struct Masked(pub bool);

/// Whether block content beside it is of a kind that holds secrets (`BlockContent::HOLDS_SECRETS`): a
/// frame that carries such content says it holds a secret, whatever the content holds at the time.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, secrecy = |holds| match holds.0 {
    true => Secrecy::Held,
    false => Secrecy::Open,
})]
pub struct HoldsSecrets(pub bool);

#[cfg(test)]
mod tests;
