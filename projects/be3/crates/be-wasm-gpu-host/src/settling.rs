use crate::tables::HashMap;
use std::ops::Range;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::task::Waker;

pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
enum State {
    /// Waiting for the map with this ticket: a buffer unmapped and mapped again can still hear
    /// its earlier map's callback, which must not settle the later one.
    Pending(u64),
    Mapped {
        /// The ticket of the map, or none if the buffer was made mapped.
        map: Option<u64>,
        range: Range<u64>,
        writable: bool,
    },
    /// Unmapped by the app while the map with this ticket was pending, which the app was told
    /// failed. The buffer is unmapped on the device only once that map has landed: wgpu maps a
    /// buffer in a poll without holding its state, so an unmap meeting the background poller
    /// there is lost and leaves the buffer mapped, failing every later map. A map the app asks
    /// for meanwhile waits here and starts then.
    Unmapping { map: u64, then: Option<Asked> },
}

/// A map the app asked for: its ticket, mode and range.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    ticket: u64,
    mode: wgpu::MapMode,
    range: Range<u64>,
}

#[derive(Default)]
struct Held {
    states: HashMap<u32, State>,
    /// The tickets of maps and of submitted work, counted together.
    tickets: u64,
    /// What settled since the app last polled.
    maps: Vec<(u64, bool)>,
    work_done: Vec<u64>,
    pending: usize,
    lost: Option<String>,
    stopped: bool,
    /// Whether the background poller is inside `device.poll`, and how many of its polls have
    /// ended: a poll that has ended has run every callback it found settled.
    polling: bool,
    rounds: u64,
}

#[derive(Default)]
pub(crate) struct Shared {
    held: Mutex<Held>,
    /// Whether `held.lost` is set: read on every per-draw call, which takes no lock for it.
    lost: std::sync::atomic::AtomicBool,
    changed: Condvar,
}

pub(crate) struct Settling {
    shared: Arc<Shared>,
    wake: Option<Wake>,
    #[cfg(not(target_arch = "wasm32"))]
    poller: Option<std::thread::JoinHandle<()>>,
}

impl Held {
    fn ticket(&mut self) -> u64 {
        self.tickets += 1;
        self.tickets
    }

    /// Fails the map with the ticket `map`, which landed, if the app has yet to hear of it: a
    /// buffer it let go of meanwhile is not mapped, as in WebGPU, whose unmap aborts a map that
    /// has not settled.
    fn cut_short(&mut self, map: Option<u64>) {
        let unheard = self
            .maps
            .iter_mut()
            .find(|(ticket, _)| Some(*ticket) == map);
        if let Some((_, mapped)) = unheard {
            *mapped = false;
        }
    }

    /// Forgets the buffer's map, as its buffer is destroyed or dropped: a map still pending
    /// settles as failed, and answers whether one did.
    fn forget(&mut self, buffer: u32) -> bool {
        match self.states.remove(&buffer) {
            Some(State::Pending(ticket)) => {
                self.pending -= 1;
                self.maps.push((ticket, false));
                true
            }
            Some(State::Unmapping { then, .. }) => {
                self.pending -= 1;
                let Some(asked) = then else {
                    return false;
                };
                self.pending -= 1;
                self.maps.push((asked.ticket, false));
                true
            }
            Some(State::Mapped { map, .. }) => {
                self.cut_short(map);
                false
            }
            None => false,
        }
    }
}

impl Shared {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|held| held.into_inner())
    }
}

impl Settling {
    pub(crate) fn new() -> Self {
        Self {
            shared: Arc::default(),
            wake: None,
            #[cfg(not(target_arch = "wasm32"))]
            poller: None,
        }
    }

    pub(crate) fn waking(&mut self, wake: Wake) {
        self.wake = Some(wake);
    }

    pub(crate) fn wake(&self) {
        if let Some(wake) = &self.wake {
            wake();
        }
    }

    pub(crate) fn waker(&self) -> Waker {
        Waker::from(Arc::new(Waking(self.wake.clone())))
    }

    pub(crate) fn losing(&self) -> impl Fn(wgpu::DeviceLostReason, String) + Send + Sync + 'static {
        let shared = Arc::clone(&self.shared);
        let wake = self.wake.clone();
        move |reason, message| {
            let message = match (reason, message.is_empty()) {
                (_, false) => message,
                (wgpu::DeviceLostReason::Destroyed, true) => {
                    "the host's gpu device was destroyed".to_owned()
                }
                (_, true) => "the host's gpu device was lost".to_owned(),
            };
            shared.held().lost.get_or_insert(message);
            shared
                .lost
                .store(true, std::sync::atomic::Ordering::Release);
            if let Some(wake) = &wake {
                wake();
            }
        }
    }

    /// Whether the host's device is lost, without reading why.
    pub(crate) fn is_lost(&self) -> bool {
        self.shared.lost.load(std::sync::atomic::Ordering::Acquire)
    }

    pub(crate) fn lost(&self) -> Option<String> {
        self.shared.held().lost.clone()
    }

    pub(crate) fn work_done(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> u64 {
        let ticket = {
            let mut held = self.shared.held();
            held.pending += 1;
            held.ticket()
        };
        let shared = Arc::clone(&self.shared);
        let wake = self.wake.clone();
        queue.on_submitted_work_done(move || {
            {
                let mut held = shared.held();
                held.pending -= 1;
                held.work_done.push(ticket);
            }
            if let Some(wake) = wake {
                wake();
            }
        });
        self.poll_in_background(device);
        ticket
    }

    /// Takes what settled since the last call: maps with whether they mapped, and done work.
    pub(crate) fn take_settled(&self) -> (Vec<(u64, bool)>, Vec<u64>) {
        let mut held = self.shared.held();
        (
            std::mem::take(&mut held.maps),
            std::mem::take(&mut held.work_done),
        )
    }

    /// Puts back what `take_settled` took that another interface's poll answers.
    pub(crate) fn give_back(&self, maps: Vec<(u64, bool)>, work_done: Vec<u64>) {
        let mut held = self.shared.held();
        held.maps.extend(maps);
        held.work_done.extend(work_done);
    }

    /// Whether a buffer is mapping (`Some(false)`), mapped (`Some(true)`) or neither.
    pub(crate) fn map_state(&self, buffer: u32) -> Option<bool> {
        match self.shared.held().states.get(&buffer)? {
            State::Pending(_) | State::Unmapping { then: Some(_), .. } => Some(false),
            State::Unmapping { then: None, .. } => None,
            State::Mapped { .. } => Some(true),
        }
    }

    pub(crate) fn mapped_at_creation(&mut self, buffer: u32, size: u64) {
        self.shared.held().states.insert(
            buffer,
            State::Mapped {
                map: None,
                range: 0..size,
                writable: true,
            },
        );
    }

    pub(crate) fn map(
        &mut self,
        device: &wgpu::Device,
        buffer: &wgpu::Buffer,
        handle: u32,
        mode: wgpu::MapMode,
        range: Range<u64>,
    ) -> Result<u64, String> {
        let (ticket, now) = {
            let mut held = self.shared.held();
            let ticket = held.ticket();
            let asked = Asked {
                ticket,
                mode,
                range,
            };
            let now = match held.states.get_mut(&handle) {
                None => {
                    held.states.insert(handle, State::Pending(ticket));
                    Some(asked)
                }
                Some(State::Unmapping {
                    then: then @ None, ..
                }) => {
                    *then = Some(asked);
                    None
                }
                Some(_) => {
                    return Err(format!(
                        "buffer {handle} was asked to map while it is mapped or mapping"
                    ));
                }
            };
            held.pending += 1;
            (ticket, now)
        };
        if let Some(asked) = now {
            start(
                &self.shared,
                self.wake.clone(),
                device,
                buffer,
                handle,
                asked,
            );
        }
        self.poll_in_background(device);
        Ok(ticket)
    }

    /// Unmaps the buffer for the app (`gpu_buffer_unmap`; a destroy or drop goes through `forget`),
    /// and answers whether to unmap it on the device now: a map still pending fails, and the
    /// device's buffer is unmapped once it lands (`Unmapping`).
    pub(crate) fn unmap(&mut self, buffer: u32) -> bool {
        let mut held = self.shared.held();
        let (state, now) = match held.states.remove(&buffer) {
            Some(State::Pending(map)) => {
                held.maps.push((map, false));
                (Some(State::Unmapping { map, then: None }), false)
            }
            Some(State::Unmapping { map, then }) => {
                if let Some(asked) = then {
                    held.pending -= 1;
                    held.maps.push((asked.ticket, false));
                }
                (Some(State::Unmapping { map, then: None }), false)
            }
            Some(State::Mapped { map, .. }) => {
                held.cut_short(map);
                (None, true)
            }
            None => (None, true),
        };
        let answered = state.is_some();
        if let Some(state) = state {
            held.states.insert(buffer, state);
        }
        drop(held);
        if answered {
            self.wake();
        }
        now
    }

    pub(crate) fn mapped(
        &self,
        buffer: u32,
        range: &Range<u64>,
        writing: bool,
    ) -> Result<(), String> {
        let held = self.shared.held();
        let Some(State::Mapped {
            range: mapped,
            writable,
            ..
        }) = held.states.get(&buffer)
        else {
            return Err(format!("buffer {buffer} is not mapped"));
        };
        if writing && !writable {
            return Err(format!(
                "buffer {buffer} is mapped for reading, not writing"
            ));
        }
        if range.start < mapped.start || range.end > mapped.end || range.start > range.end {
            return Err(format!(
                "{}..{} is outside the range {}..{} buffer {buffer} has mapped",
                range.start, range.end, mapped.start, mapped.end
            ));
        }
        if range.start % wgpu::MAP_ALIGNMENT != 0 || (range.end - range.start) % 4 != 0 {
            return Err(format!(
                "a mapped range starts at a multiple of {} and is a multiple of 4 long, not {}..{}",
                wgpu::MAP_ALIGNMENT,
                range.start,
                range.end
            ));
        }
        Ok(())
    }

    /// Forgets the buffer's map as the app destroys or drops the buffer (or its device), which
    /// lets go of whatever map is in flight on the device: a map still pending, or one waiting
    /// on an unmapped one, fails. An unmap goes through `unmap` instead.
    pub(crate) fn forget(&mut self, buffer: u32) {
        let forgot = self.shared.held().forget(buffer);
        if forgot {
            self.wake();
        }
    }

    /// Polls the device, waiting for the work submitted so far when `wait` is set. wgpu runs a
    /// submission's map and work-done callbacks on whichever thread's poll saw it finish, once
    /// that poll lets go of the device. So a wait that finds the queue empty because the
    /// background poller saw the work finish also waits for that poller's round to end, after
    /// which every callback the work owed has run.
    pub(crate) fn poll(&self, device: &wgpu::Device, wait: bool) -> Result<(), wgpu::PollError> {
        if self.shared.held().pending == 0 {
            return Ok(());
        }
        if !wait {
            return device.poll(wgpu::PollType::Poll).map(|_| ());
        }
        device.poll(wgpu::PollType::wait_indefinitely())?;
        let mut held = self.shared.held();
        let round = held.rounds;
        while held.polling && held.rounds == round {
            held = self
                .shared
                .changed
                .wait(held)
                .unwrap_or_else(|held| held.into_inner());
        }
        Ok(())
    }

    /// Polls the device without waiting while a map or finished work is pending, which runs the
    /// callbacks that settled it (each waking the app): where no thread polls in the background
    /// (the web), its host calls it between the app's steps (`Gpu::poll_pending`). Answers
    /// whether any is still pending.
    pub(crate) fn poll_pending(&self, device: &wgpu::Device) -> bool {
        if self.shared.held().pending == 0 {
            return false;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        self.shared.held().pending > 0
    }

    /// The web's browser runs WebGPU's callbacks itself; under WebGL they run as the host polls
    /// (`poll_pending`).
    #[cfg(target_arch = "wasm32")]
    fn poll_in_background(&mut self, _device: &wgpu::Device) {}

    #[cfg(not(target_arch = "wasm32"))]
    fn poll_in_background(&mut self, device: &wgpu::Device) {
        self.shared.changed.notify_all();
        if self.poller.is_some() {
            return;
        }
        let shared = Arc::clone(&self.shared);
        let device = device.clone();
        self.poller = std::thread::Builder::new()
            .name("app gpu maps".into())
            .spawn(move || {
                be_wasm_thread_priority::normal();
                loop {
                    {
                        let mut held = shared.held();
                        while held.pending == 0 && !held.stopped {
                            held = shared
                                .changed
                                .wait(held)
                                .unwrap_or_else(|held| held.into_inner());
                        }
                        if held.stopped {
                            return;
                        }
                        held.polling = true;
                    }
                    let _ = device.poll(wgpu::PollType::wait_indefinitely());
                    let mut held = shared.held();
                    held.polling = false;
                    held.rounds += 1;
                    drop(held);
                    shared.changed.notify_all();
                }
            })
            .ok();
    }
}

/// Maps `buffer` for `asked`, settling it as its callback answers, unless the app let go of
/// it first. A map the app unmapped while pending unmaps the buffer once it lands, and starts the
/// map asked for meanwhile.
fn start(
    shared: &Arc<Shared>,
    wake: Option<Wake>,
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    handle: u32,
    asked: Asked,
) {
    let Asked {
        ticket,
        mode,
        range,
    } = asked;
    let answered = Arc::clone(shared);
    let mapped = range.clone();
    let device_buffer = buffer.clone();
    let device = device.clone();
    buffer.map_async(mode, range, move |result| {
        // A failed map leaves the buffer unmapped in WebGPU, but wgpu keeps its range as though
        // mapped, failing every later map, until the buffer is unmapped: an unmap the device
        // reports as unneeded, which nobody hears. It runs too for a map the app let go of (a
        // destroyed or dropped buffer), where unmapping again does nothing.
        if result.is_err() {
            let unheard = device.push_error_scope(wgpu::ErrorFilter::Validation);
            device_buffer.unmap();
            drop(unheard);
        }
        let next = {
            let mut held = answered.held();
            match held.states.get(&handle) {
                Some(State::Pending(map)) if *map == ticket => {
                    held.pending -= 1;
                    held.maps.push((ticket, result.is_ok()));
                    match result {
                        Ok(()) => held.states.insert(
                            handle,
                            State::Mapped {
                                map: Some(ticket),
                                range: mapped,
                                writable: mode == wgpu::MapMode::Write,
                            },
                        ),
                        Err(_) => held.states.remove(&handle),
                    };
                    None
                }
                Some(State::Unmapping { map, .. }) if *map == ticket => {
                    held.pending -= 1;
                    // Unmapped on the device before the buffer's state lets go, under its lock: a
                    // map the app asks for once it has, which starts at once, must find the
                    // buffer unmapped, or it fails as mapping a mapped buffer.
                    if result.is_ok() {
                        device_buffer.unmap();
                    }
                    let then = match held.states.remove(&handle) {
                        Some(State::Unmapping { then, .. }) => then,
                        _ => None,
                    };
                    if let Some(asked) = &then {
                        held.states.insert(handle, State::Pending(asked.ticket));
                    }
                    Some(then)
                }
                _ => None,
            }
        };
        if let Some(then) = next {
            if let Some(asked) = then {
                start(
                    &answered,
                    wake.clone(),
                    &device,
                    &device_buffer,
                    handle,
                    asked,
                );
                // As `poll_in_background` does for each map it starts: whoever waits on
                // `changed` hears that a map is on the device. With no map waiting nothing
                // new is on the device, so there is nothing to tell.
                answered.changed.notify_all();
            }
        }
        if let Some(wake) = wake {
            wake();
        }
    });
}

struct Waking(Option<Wake>);

impl std::task::Wake for Waking {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if let Some(wake) = &self.0 {
            wake();
        }
    }
}

impl Drop for Settling {
    fn drop(&mut self) {
        self.shared.held().stopped = true;
        self.shared.changed.notify_all();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(poller) = self.poller.take() {
            let _ = poller.join();
        }
    }
}
