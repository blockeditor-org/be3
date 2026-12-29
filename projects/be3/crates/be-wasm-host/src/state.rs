use std::{
    collections::VecDeque,
    marker::PhantomData,
    sync::Arc,
    time::{Duration, Instant},
};

use be_wasm_canonical::{Budget, Handles, List, Owed};
use be_wasm_gpu_host::{Gpu, Imports};
use be_wasm_guest_host::canonical::host;

use crate::display::Drawn;
use crate::engine;
use crate::interrupt::Interrupt;
use crate::tape::{Answer, Tape};
use crate::wake::Wake;

pub(crate) type Connect = Arc<dyn Fn() -> Result<Drawn, String> + Send + Sync>;

pub(crate) enum Device {
    Ready(Box<Gpu>),
    Unconnected { connect: Connect, wakes: bool },
    Unavailable(String),
}

impl Device {
    pub(crate) fn ready(&self) -> Option<&Gpu> {
        match self {
            Self::Ready(gpu) => Some(gpu.as_ref()),
            Self::Unconnected { .. } | Self::Unavailable(_) => None,
        }
    }

    pub(crate) fn ready_mut(&mut self) -> Option<&mut Gpu> {
        match self {
            Self::Ready(gpu) => Some(gpu.as_mut()),
            Self::Unconnected { .. } | Self::Unavailable(_) => None,
        }
    }
}

/// A guest's linear memory as the host reads and writes it.
pub(crate) enum Memory {
    /// Not known yet: a module that exports its memory has not been instantiated.
    None,
    /// A memory that stays where it was made as it grows (`engine::memories_stay_put`), so a call
    /// reads where it is and how long it is from its backing store without V8, which a fast-API
    /// call may not reach.
    Fixed(v8::SharedRef<v8::BackingStore>),
    /// One that may move when it grows: every call that reads it asks V8 for its buffer, so only
    /// calls made through a scope may.
    Moving(v8::Global<v8::Object>),
}

impl Memory {
    /// The guest's `memory`, a `WebAssembly.Memory`, as the host reads it.
    pub(crate) fn of(scope: &mut v8::PinScope<'_, '_>, memory: v8::Local<v8::Object>) -> Self {
        if engine::memories_stay_put()
            && let Some(buffer) = engine::get(scope, memory, "buffer")
                .and_then(|buffer| v8::Local::<v8::ArrayBuffer>::try_from(buffer).ok())
        {
            return Self::Fixed(buffer.get_backing_store());
        }
        Self::Moving(v8::Global::new(scope, memory))
    }
}

/// Where a memory's bytes are, for one call.
#[derive(Clone, Copy)]
pub(crate) struct View {
    base: *mut u8,
    size: usize,
}

impl View {
    pub(crate) const EMPTY: Self = Self {
        base: std::ptr::null_mut(),
        size: 0,
    };

    pub(crate) fn of(store: &v8::BackingStore) -> Self {
        Self {
            base: store
                .data()
                .map_or(std::ptr::null_mut(), |data| data.as_ptr().cast()),
            size: store.byte_length(),
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    /// Whether `length` bytes at `pointer` lie inside the memory.
    pub(crate) fn check(&self, pointer: u32, length: usize) -> Result<(), String> {
        self.range(pointer, length).map(|_| ())
    }

    fn range(&self, pointer: u32, length: usize) -> Result<std::ops::Range<usize>, String> {
        if self.base.is_null() {
            return Err(NO_MEMORY.to_owned());
        }
        let start = pointer as usize;
        let end = start
            .checked_add(length)
            .ok_or_else(|| "an app pointer overflowed".to_owned())?;
        if end > self.size {
            return Err(format!(
                "an app pointer ran past its memory: {start}..{end} of {}",
                self.size
            ));
        }
        Ok(start..end)
    }

    pub(crate) fn read(&self, pointer: u32, length: u32) -> Result<Vec<u8>, String> {
        self.check(pointer, length as usize)?;
        let mut bytes = vec![0u8; length as usize];
        self.read_into(pointer, &mut bytes);
        Ok(bytes)
    }

    /// All it holds, while the guest does not run.
    pub(crate) fn bytes(&self) -> &[u8] {
        if self.base.is_null() {
            return &[];
        }
        // the memory is this long, and stays as it is until the guest, which runs on this thread
        // alone, runs again.
        // unsafe(ffi)
        unsafe { std::slice::from_raw_parts(self.base, self.size) }
    }

    /// Reads bytes the memory holds, as `check` said.
    pub(crate) fn read_into(&self, pointer: u32, into: &mut [u8]) {
        let range = self.held(pointer, into.len());
        // the range lies inside the memory, checked above, and the memory stays where
        // it is for the call: the guest, its one thread, is in the call.
        // unsafe(ffi)
        unsafe {
            std::ptr::copy_nonoverlapping(self.base.add(range.start), into.as_mut_ptr(), into.len())
        };
    }

    fn held(&self, pointer: u32, length: usize) -> std::ops::Range<usize> {
        self.range(pointer, length)
            .unwrap_or_else(|error| panic!("{error}"))
    }

    pub(crate) fn write(&self, pointer: u32, bytes: &[u8]) -> Result<(), String> {
        self.check(pointer, bytes.len())?;
        self.write_from(pointer, bytes);
        Ok(())
    }

    /// Writes bytes the memory has room for, as `check` said.
    pub(crate) fn write_from(&self, pointer: u32, bytes: &[u8]) {
        let range = self.held(pointer, bytes.len());
        // as in read_into.
        // unsafe(ffi)
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.base.add(range.start), bytes.len())
        };
    }
}

pub struct State {
    pub(crate) memory: Memory,
    pub(crate) device: Device,
    pub(crate) imports: Imports,
    pub(crate) error: Option<String>,
    /// Why a host call stopped the guest, which the call that ran it reports.
    pub(crate) fatal: Option<String>,
    /// The message the guest panicked with.
    pub(crate) panicked: Option<String>,
    /// The handles the guest holds of the gpu's objects.
    pub(crate) handles: Handles,
    /// The result a gpu call has yet to write into the guest, whose `realloc` it calls.
    pub(crate) owed: Option<Owed>,
    pub(crate) realloc: Option<v8::Global<v8::Function>>,
    /// Whether the guest runs its `realloc`, during which it calls no import but to say it
    /// panicked, and WASI's, which hold nothing of a call's.
    pub(crate) reallocating: bool,
    /// The frames the host has for the guest, and those it sent.
    pub(crate) inbox: VecDeque<Vec<u8>>,
    pub(crate) outbox: Vec<Vec<u8>>,
    pub(crate) interrupt: Arc<Interrupt>,
    pub(crate) wake: Arc<Wake>,
    pub(crate) wasi: Arc<crate::wasi::Wasi>,
    /// Whether its gpu delivers every completion at the app's next poll, in a test's rounds
    /// (`be_wasm_guest_host::thread::paced`).
    pub(crate) paced: bool,
    pub(crate) gpu_time: Duration,
    pub(crate) submit_time: Duration,
    /// Terminated when the host is interrupted (Interrupt::watch).
    pub(crate) isolate: Arc<v8::IsolateHandle>,
    /// What hears the guest, or plays it (tape.rs).
    pub(crate) tape: Option<Box<dyn Tape>>,
}

impl State {
    /// The memory as it is now, when it stays put; a fast-API call reads it so.
    pub(crate) fn view(&self) -> View {
        match &self.memory {
            Memory::Fixed(store) => View::of(store),
            Memory::None | Memory::Moving(_) => View::EMPTY,
        }
    }

    /// The memory as it is now, whichever it is.
    pub(crate) fn view_in(&self, scope: &mut v8::PinScope<'_, '_>) -> View {
        match &self.memory {
            Memory::None => View::EMPTY,
            Memory::Fixed(store) => View::of(store),
            Memory::Moving(memory) => {
                let memory = v8::Local::new(scope, memory);
                engine::get(scope, memory, "buffer")
                    .and_then(|buffer| v8::Local::<v8::ArrayBuffer>::try_from(buffer).ok())
                    .map_or(View::EMPTY, |buffer| View::of(&buffer.get_backing_store()))
            }
        }
    }

    pub(crate) fn gpu(&mut self) -> Result<&mut Gpu, String> {
        if let Device::Unconnected { connect, wakes } = &self.device {
            self.device = match connect() {
                Ok(drawn) => {
                    let mut gpu = drawn.gpu(&self.imports);
                    let wake = Arc::clone(&self.wake);
                    // Paced, the app's next step comes from its spawner, never a gpu wake.
                    if self.paced {
                        gpu.pace();
                    } else if *wakes {
                        gpu = gpu.waking(Arc::new(move || wake.wake()));
                    }
                    Device::Ready(Box::new(gpu))
                }
                Err(message) => Device::Unavailable(format!(
                    "the app used the gpu, and no device could be opened: {message}"
                )),
            };
        }
        match &mut self.device {
            Device::Ready(gpu) => Ok(gpu.as_mut()),
            Device::Unavailable(message) => Err(message.clone()),
            Device::Unconnected { .. } => Err("the app's gpu was never connected".to_owned()),
        }
    }

    #[inline]
    fn draw<R>(
        &mut self,
        function: &'static str,
        call: impl FnOnce(&mut Gpu) -> R,
    ) -> Result<R, String> {
        if let Device::Ready(gpu) = &mut self.device {
            if be_wasm_gpu_host::only_records(function) {
                return Ok(call(gpu.as_mut()));
            }
            let started = Instant::now();
            let result = call(gpu.as_mut());
            self.took(function, started.elapsed());
            return Ok(result);
        }
        let gpu = self.gpu()?;
        let started = Instant::now();
        let result = call(gpu);
        self.took(function, started.elapsed());
        Ok(result)
    }

    fn took(&mut self, function: &str, took: Duration) {
        self.gpu_time += took;
        if be_wasm_gpu_host::submits(function) {
            self.submit_time += took;
        }
    }

    pub(crate) fn take_error(&mut self) -> Option<String> {
        self.error
            .take()
            .or_else(|| self.device.ready_mut().and_then(Gpu::take_error))
    }
}

// unsafe(memory)
/// The State behind an import's data, which is the `v8::External` every host function of an
/// isolate is made with.
///
/// # Safety
///
/// The State outlives every call of the isolate's functions: Running frees it only after its
/// isolate (an External has no finalizer). V8 runs one call of an isolate at a time, so nothing
/// else holds the State while an import runs.
pub(crate) unsafe fn state_of<'a>(data: v8::Local<v8::Value>) -> &'a mut State {
    let external: v8::Local<v8::External> = data
        .try_into()
        .unwrap_or_else(|_| unreachable!("every host function is made with its State"));
    // as the function's contract says.
    // unsafe(memory)
    unsafe { &mut *external.value().cast::<State>() }
}

const NO_MEMORY: &str = "the app has no memory to read from";

/// What answers a guest's imports, reached through its State.
pub(crate) trait Answers: Sized {
    /// Whether what it answers is a tape's to hear, or comes out alike by itself (tape.rs).
    const TAPED: bool;

    fn answer<R>(
        state: &mut State,
        function: &'static str,
        call: impl FnOnce(&mut Self) -> R,
    ) -> Result<R, String>;
}

impl Answers for Gpu {
    const TAPED: bool = true;

    #[inline]
    fn answer<R>(
        state: &mut State,
        function: &'static str,
        call: impl FnOnce(&mut Self) -> R,
    ) -> Result<R, String> {
        state.draw(function, call)
    }
}

/// The imports every guest has.
impl Answers for State {
    const TAPED: bool = false;

    fn answer<R>(
        state: &mut State,
        _: &'static str,
        call: impl FnOnce(&mut Self) -> R,
    ) -> Result<R, String> {
        let answer = call(state);
        // One that panicked stops where it says so.
        match &state.panicked {
            Some(message) => Err(message.clone()),
            None => Ok(answer),
        }
    }
}

impl host::Host for State {
    fn send(&mut self, frame: Vec<u8>) {
        if let Some(tape) = &mut self.tape {
            tape.sent(&frame);
        }
        self.outbox.push(frame);
    }

    fn receive(&mut self) -> Option<Vec<u8>> {
        self.inbox.pop_front()
    }

    fn wake(&mut self) {
        self.wake.wake();
    }

    fn panic(&mut self, message: String) {
        self.panicked = Some(message);
    }
}

/// The guest a call came from, which `H` answers.
pub(crate) struct Guest<'a, H> {
    state: &'a mut State,
    view: View,
    budget: Budget,
    answers: PhantomData<H>,
}

impl<'a, H> Guest<'a, H> {
    pub(crate) fn new(state: &'a mut State, view: View) -> Self {
        Self {
            state,
            view,
            budget: Budget::default(),
            answers: PhantomData,
        }
    }
}

impl<H: Answers> Guest<'_, H> {
    /// Tells the guest's tape, if it has one, the result it is given.
    fn written(&mut self, head: &[u8], lists: &[List]) {
        if H::TAPED
            && let Some(tape) = &mut self.state.tape
        {
            tape.answered(Answer::Written {
                head: head.into(),
                lists: lists.into(),
            });
        }
    }
}

impl<H: Answers> be_wasm_canonical::Memory for Guest<'_, H> {
    fn size(&mut self) -> u64 {
        self.view.size() as u64
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        self.view.read_into(at, into);
    }

    /// Only ever a whole result with no lists (`Lowering::give`).
    fn write(&mut self, at: u32, bytes: &[u8]) {
        self.written(bytes, &[]);
        self.view.write_from(at, bytes);
    }
}

impl<H: Answers> be_wasm_canonical::Guest for Guest<'_, H> {
    type Host = H;

    fn handles(&mut self) -> &mut Handles {
        &mut self.state.handles
    }

    fn budget(&mut self) -> &mut Budget {
        &mut self.budget
    }

    #[inline]
    fn host<R>(
        &mut self,
        function: &'static str,
        call: impl FnOnce(&mut H) -> R,
    ) -> Result<R, String> {
        H::answer(self.state, function, call)
    }

    fn owe(&mut self, owed: Owed) {
        self.written(&owed.head, &owed.lists);
        self.state.owed = Some(owed);
    }
}
