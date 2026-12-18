//! Counting what a guest sends, by method, for a test's pacer (`thread::Pacer`).

/// What a guest sends, by the method of the call each frame starts or answers, which a pacer
/// counts (`Gate::left`, `Pacer::sent`): the calls made to it that are still open, by op, which
/// the bytes of their answers count under.
#[derive(Default)]
pub struct Tally {
    calls: std::collections::BTreeMap<be_wasm_ops::OpId, be_wasm_ops::MethodId>,
}

impl Tally {
    /// `frames` were delivered to the guest: the calls they start.
    pub fn delivered(&mut self, frames: &[Vec<u8>]) {
        for frame in frames {
            if let Ok(be_wasm_ops::FrameHead::Start { op, method, .. }) =
                be_wasm_ops::FrameHead::of_start(frame)
            {
                self.calls.insert(op, method);
            }
        }
    }

    /// The bytes of `frames`, which the guest sent, by the method of the call each starts or
    /// answers (none for one it cannot tell).
    pub fn sent(&mut self, frames: &[Vec<u8>]) -> Vec<(Option<be_wasm_ops::MethodId>, usize)> {
        let mut bytes: Vec<(Option<be_wasm_ops::MethodId>, usize)> = Vec::new();
        for frame in frames {
            let method = match be_wasm_ops::FrameHead::of_start(frame) {
                Ok(be_wasm_ops::FrameHead::Start { method, .. }) => Some(method),
                Ok(be_wasm_ops::FrameHead::Yield { op }) => self.calls.get(&op).copied(),
                Ok(be_wasm_ops::FrameHead::Complete { op }) => self.calls.remove(&op),
                _ => None,
            };
            match bytes.iter_mut().find(|(of, _)| *of == method) {
                Some((_, sent)) => *sent += frame.len(),
                None => bytes.push((method, frame.len())),
            }
        }
        bytes
    }
}

/// For a guest stepped on the calling thread (be-wasm-root-host's root), under a pacer
/// (`thread::paced`): `frames` were delivered to it, which `tally` keeps. Nothing paces a guest
/// on the web.
#[cfg(target_arch = "wasm32")]
pub fn delivered_inline(_: &mut Tally, _: &[Vec<u8>]) {}

/// For a guest named `guest` stepped on the calling thread, under a pacer: it sent `frames`,
/// which the pacer counts. Nothing paces a guest on the web.
#[cfg(target_arch = "wasm32")]
pub fn sent_inline(_: &str, _: &mut Tally, _: &[Vec<u8>]) {}

#[cfg(not(target_arch = "wasm32"))]
pub use crate::thread::{delivered_inline, sent_inline};
