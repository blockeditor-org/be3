use be_wasm_canonical::{Budget, Handles, Memory, Owed, Realloc};
use be_wasm_gpu_host::Gpu;
use wasm_bindgen::{JsCast, JsValue};

use crate::{SHIM, Shim};

/// The guest the gpu's imports answer, as the page's modules reach it.
#[derive(Default)]
pub(crate) struct Guest {
    memory: Option<js_sys::WebAssembly::Memory>,
    /// The memory's bytes, until it grows: that detaches their buffer, which leaves them empty.
    bytes: Option<js_sys::Uint8Array>,
    realloc: Option<js_sys::Function>,
    /// Whether the guest runs its `realloc`, during which it calls no gpu import.
    reallocating: bool,
    handles: Handles,
    /// What the call being answered may still hand over.
    budget: Budget,
    /// The result a gpu call has yet to write into the guest, whose `realloc` it calls.
    owed: Option<Owed>,
}

impl Guest {
    pub(crate) fn bind(&mut self, memory: JsValue) {
        self.memory = memory.dyn_into().ok();
        self.bytes = None;
    }

    pub(crate) fn bind_realloc(&mut self, realloc: JsValue) {
        self.realloc = realloc.dyn_into().ok();
    }

    /// How many bytes the guest's memory has, once `bytes` are those it has now. It asks the page
    /// once, since a call made for every draw asks it.
    fn size(&mut self) -> u32 {
        if let Some(length) = self.bytes.as_ref().map(js_sys::Uint8Array::length)
            && length > 0
        {
            return length;
        }
        let bytes = match &self.memory {
            Some(memory) => js_sys::Uint8Array::new(&memory.buffer()),
            None => js_sys::Uint8Array::new_with_length(0),
        };
        self.bytes.insert(bytes).length()
    }

    /// The bytes `size` found.
    fn bytes(&self) -> &js_sys::Uint8Array {
        self.bytes.as_ref().expect("the memory's size was asked")
    }

    /// The memory's bytes as they are now.
    fn current(&mut self) -> js_sys::Uint8Array {
        self.size();
        self.bytes().clone()
    }
}

fn read(bytes: &js_sys::Uint8Array, at: u32, into: &mut [u8]) {
    bytes.subarray(at, at + into.len() as u32).copy_to(into);
}

fn write(into: &js_sys::Uint8Array, at: u32, bytes: &[u8]) {
    // A result that is only its case, as a call made for every draw answers, needs no view made.
    if let [byte] = bytes {
        return into.set_index(at, *byte);
    }
    into.subarray(at, at + bytes.len() as u32).copy_from(bytes);
}

impl Memory for Shim {
    fn size(&mut self) -> u64 {
        u64::from(self.guest.size())
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        read(self.guest.bytes(), at, into);
    }

    fn write(&mut self, at: u32, bytes: &[u8]) {
        write(self.guest.bytes(), at, bytes);
    }
}

impl be_wasm_canonical::Guest for Shim {
    type Host = Gpu;

    fn handles(&mut self) -> &mut Handles {
        &mut self.guest.handles
    }

    fn budget(&mut self) -> &mut Budget {
        &mut self.guest.budget
    }

    fn host<R>(
        &mut self,
        function: &'static str,
        call: impl FnOnce(&mut Gpu) -> R,
    ) -> Result<R, String> {
        if be_wasm_gpu_host::only_records(function) {
            return Ok(call(&mut self.gpu));
        }
        let started = crate::now();
        let result = call(&mut self.gpu);
        let took = crate::now() - started;
        self.gpu_time += took;
        if be_wasm_gpu_host::submits(function) {
            self.submit_time += took;
        }
        Ok(result)
    }

    fn owe(&mut self, owed: Owed) {
        self.guest.owed = Some(owed);
    }
}

/// Acts on the shim, which a guest without a display has none of.
fn guest<R>(act: impl FnOnce(&mut Shim) -> Result<R, String>) -> Result<R, String> {
    SHIM.with(|shim| match shim.borrow_mut().as_mut() {
        Some(shim) => act(shim),
        None => Err("the app used the gpu, and it was given none".to_owned()),
    })
}

/// The guest while a result's lists are written into it. It holds the shim only between calls
/// into the guest, which `cabi_realloc` is one of.
struct Owing<'a> {
    bytes: js_sys::Uint8Array,
    /// What the guest threw in `cabi_realloc`, which goes on to its caller.
    thrown: &'a mut Option<JsValue>,
}

impl Memory for Owing<'_> {
    fn size(&mut self) -> u64 {
        u64::from(self.bytes.length())
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        read(&self.bytes, at, into);
    }

    fn write(&mut self, at: u32, bytes: &[u8]) {
        write(&self.bytes, at, bytes);
    }
}

impl Realloc for Owing<'_> {
    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, String> {
        let realloc = guest(|shim| {
            let realloc = shim.guest.realloc.clone();
            let realloc = realloc.ok_or_else(|| "the app exports no cabi_realloc".to_owned())?;
            shim.guest.reallocating = true;
            Ok(realloc)
        })?;
        let arguments = js_sys::Array::of4(&0.into(), &0.into(), &align.into(), &size.into());
        let place = realloc.apply(&JsValue::UNDEFINED, &arguments);
        self.bytes = guest(|shim| {
            shim.guest.reallocating = false;
            Ok(shim.guest.current())
        })?;
        match place {
            // An i32 that JavaScript reads as signed.
            Ok(place) => Ok(place.as_f64().unwrap_or_default() as i32 as u32),
            Err(thrown) => {
                *self.thrown = Some(thrown);
                Err("the app stopped in cabi_realloc".to_owned())
            }
        }
    }
}

/// Answers an import, writing what it owes the guest once nothing holds the shim. `Err` is what
/// to throw into the guest.
fn answered<R>(call: impl FnOnce(&mut Shim) -> Result<R, String>) -> Result<R, JsValue> {
    let answer = guest(|shim| {
        if shim.guest.reallocating {
            return Err("the app called its host from cabi_realloc".to_owned());
        }
        shim.guest.budget = Budget::default();
        let result = call(shim)?;
        let owed = shim.guest.owed.take();
        Ok((result, owed.map(|owed| (owed, shim.guest.current()))))
    });
    let mut thrown = None;
    let paid = answer.and_then(|(result, owed)| {
        if let Some((owed, bytes)) = owed {
            owed.pay(&mut Owing {
                bytes,
                thrown: &mut thrown,
            })?;
        }
        Ok(result)
    });
    paid.map_err(|trap| thrown.unwrap_or_else(|| js_sys::Error::new(&trap).into()))
}

macro_rules! exported_gpu {
    ($($glue:path, $module:literal, $name:literal, $export:literal, $owes:literal, $pointers:literal,
        ($($argument:ident: $kind:ty),*) $(-> $result:ty)?;)*) => {
        $(
            const _: () = {
                #[unsafe(export_name = $export)]
                extern "C" fn exported($($argument: $kind),*) $(-> $result)? {
                    match answered(|shim| $glue(shim, $($argument),*)) {
                        Ok(result) => result,
                        Err(thrown) => wasm_bindgen::throw_val(thrown),
                    }
                }
            };
        )*
    };
}

be_wasm_gpu_host::gpu_imports!(exported_gpu);
