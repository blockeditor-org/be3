//! A canvas shows one texture while the app draws its next frame into another. A canvas nobody
//! draws needs only the one it shows, so the other rests between frames (`Resting`), and is let go
//! of once the canvas was still for `STILL`; the frame that ends the stillness makes another
//! (`Gpu::make_missing`), holding what the canvas shows.
//!
//! One thread lets go for every gpu of the process. It sleeps until a texture that rests may go
//! and, while none does, until one is laid to rest, so a still host is woken by nothing and a
//! moving canvas wakes it once a `STILL`. The web has no thread for it: its canvases keep both.

use std::sync::{Arc, Mutex, MutexGuard};

/// How long a canvas is still before it keeps only the texture it shows: longer than the pauses
/// in typing, scrolling or moving a pointer, and than a caret's blink or a clock's second, each of
/// which would make the texture again.
#[cfg(not(target_arch = "wasm32"))]
const STILL: std::time::Duration = std::time::Duration::from_millis(1500);

/// The texture a canvas's next frame is drawn into, with its generation, while nothing draws it.
#[derive(Clone, Default)]
pub(crate) struct Resting(Arc<Mutex<Held>>);

#[derive(Default)]
struct Held {
    texture: Option<(wgpu::Texture, u64)>,
    #[cfg(not(target_arch = "wasm32"))]
    since: Option<std::time::Instant>,
    /// The device whose memory the texture is, polled once it is let go of, since a texture a
    /// submission used is freed only at a poll after that finished.
    #[cfg(not(target_arch = "wasm32"))]
    device: Option<wgpu::Device>,
    /// Whether the thread has it to look at.
    #[cfg(not(target_arch = "wasm32"))]
    watched: bool,
}

impl Resting {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(|held| held.into_inner())
    }

    /// Lays `texture` of `device` to rest: until it is taken, or let go of if `goes`.
    pub(crate) fn lay(&self, texture: (wgpu::Texture, u64), device: &wgpu::Device, goes: bool) {
        let mut held = self.held();
        held.texture = Some(texture);
        #[cfg(target_arch = "wasm32")]
        let _ = (device, goes);
        #[cfg(not(target_arch = "wasm32"))]
        if goes {
            held.since = Some(std::time::Instant::now());
            held.device.get_or_insert_with(|| device.clone());
            if !std::mem::replace(&mut held.watched, true) {
                drop(held);
                letting_go::watch(self.clone());
            }
        }
    }

    /// The texture, if it was not let go of.
    pub(crate) fn take(&self) -> Option<(wgpu::Texture, u64)> {
        self.held().texture.take()
    }

    pub(crate) fn rests(&self) -> bool {
        self.held().texture.is_some()
    }

    /// Lets go of the texture if it rested for `STILL` by `now`; otherwise when to look again,
    /// none once there is nothing to look for.
    #[cfg(not(target_arch = "wasm32"))]
    fn let_go(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        let mut held = self.held();
        let until = held.since.map(|since| since + STILL);
        if let Some(until) = until.filter(|until| held.texture.is_some() && *until > now) {
            return Some(until);
        }
        held.watched = false;
        let texture = held.texture.take();
        let device = held.device.take();
        drop(held);
        if texture.is_some() {
            drop(texture);
            if let Some(device) = device {
                let _ = device.poll(wgpu::PollType::Poll);
            }
        }
        None
    }

    /// As though the canvas had been still long enough.
    #[cfg(test)]
    pub(crate) fn let_go_now(&self) {
        let _ = self.let_go(std::time::Instant::now() + STILL);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod letting_go {
    use super::{Resting, STILL};
    use std::collections::VecDeque;
    use std::sync::{Condvar, Mutex, Once};
    use std::time::Instant;

    /// What rests, by when to look at it, the soonest first.
    static WATCHED: Mutex<VecDeque<(Instant, Resting)>> = Mutex::new(VecDeque::new());
    static CHANGED: Condvar = Condvar::new();
    static THREAD: Once = Once::new();

    pub(super) fn watch(resting: Resting) {
        THREAD.call_once(|| {
            // Without it canvases keep both their textures.
            let _ = std::thread::Builder::new()
                .name("canvas textures".to_owned())
                .spawn(run);
        });
        let mut watched = WATCHED.lock().unwrap_or_else(|held| held.into_inner());
        watched.push_back((Instant::now() + STILL, resting));
        // Only the first is waited for: the thread looks at the rest after it.
        if watched.len() == 1 {
            CHANGED.notify_one();
        }
    }

    fn run() {
        be_wasm_thread_priority::normal();
        let mut watched = WATCHED.lock().unwrap_or_else(|held| held.into_inner());
        loop {
            let now = Instant::now();
            match watched.front().map(|(at, _)| *at) {
                None => {
                    watched = CHANGED
                        .wait(watched)
                        .unwrap_or_else(|held| held.into_inner());
                }
                Some(at) if at > now => {
                    watched = CHANGED
                        .wait_timeout(watched, at - now)
                        .unwrap_or_else(|held| held.into_inner())
                        .0;
                }
                Some(_) => {
                    let Some((_, resting)) = watched.pop_front() else {
                        continue;
                    };
                    drop(watched);
                    let again = resting.let_go(now);
                    watched = WATCHED.lock().unwrap_or_else(|held| held.into_inner());
                    if let Some(again) = again {
                        let at = watched.partition_point(|(at, _)| *at <= again);
                        watched.insert(at, (again, resting));
                    }
                }
            }
        }
    }
}
