//! The gpu's imports and those every guest has (be-wasm-guest-abi's WIT), one host function each,
//! generated from the lists be-wasm-canonical-bindgen makes of their WIT (`gpu_imports!`,
//! `guest_imports!`). They lift and lower the canonical ABI (be-wasm-canonical). An import whose
//! result may hold lists cannot write one itself, since that calls the guest, which a fast-API
//! function may not: it answers whether it owes the guest one, and the guest is given a wasm
//! function around it that calls `pay`, an ordinary function, when it does (owing.rs).
//!
//! Where memories stay put (`engine::memories_stay_put`, `Memory::Fixed`), each is a fast-API
//! function that V8 calls straight from the guest's code with the import's own arguments and its
//! State in the callback's options: no JavaScript and no handles, so it reaches the memory without
//! V8 (`State::view`). Where a memory may move when it grows, a guest gets the same functions made
//! the ordinary way, which read where the memory is through a scope on every call
//! (`State::view_in`).
//!
//! A host call that must stop the guest (a trap of the canonical ABI's, or a gpu that could not be
//! opened) leaves why in `State::fatal`: an ordinary function throws, and a fast one, which may not
//! throw, terminates its isolate, which stops the guest at its next call or loop. Until then no
//! import does anything (`answered`).

use std::ffi::c_void;
use std::sync::OnceLock;

use be_wasm_canonical::Owed;
use be_wasm_gpu_host::Gpu;
use be_wasm_guest_host::canonical::host::names::PANIC;
use be_wasm_ops::method_id;
use v8::fast_api::{CFunction, CFunctionInfo, FastApiCallbackOptions, Int64Representation, Type};
use wasm_encoder::ValType;

use crate::engine::{Defined, Module};
use crate::owing::{self, Owing};
use crate::state::{Answers, Guest, State, View, state_of};
use crate::tape::{Answer, Called};

/// A wasm value as a fast-API call and an ordinary call each carry it.
pub(crate) trait Wasm: Sized {
    const TYPE: Type;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self;
    fn give(self, scope: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>);
    /// Its bits, every NaN the same one's, unless it is nothing.
    fn bits(&self) -> Option<u64>;
    fn of(bits: u64) -> Self;
}

impl Wasm for () {
    const TYPE: Type = Type::Void;
    fn from_value(_: &mut v8::PinScope<'_, '_>, _: v8::Local<v8::Value>) -> Self {}
    fn give(self, _: &mut v8::PinScope<'_, '_>, _: &mut v8::ReturnValue<v8::Value>) {}
    fn bits(&self) -> Option<u64> {
        None
    }
    fn of(_: u64) -> Self {}
}

impl Wasm for i32 {
    const TYPE: Type = Type::Int32;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        value.int32_value(scope).unwrap_or(0)
    }
    fn give(self, _: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set_int32(self);
    }
    fn bits(&self) -> Option<u64> {
        Some(u64::from(*self as u32))
    }
    fn of(bits: u64) -> Self {
        bits as i32
    }
}

impl Wasm for i64 {
    const TYPE: Type = Type::Int64;
    fn from_value(_: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        v8::Local::<v8::BigInt>::try_from(value).map_or(0, |value| value.i64_value().0)
    }
    fn give(self, scope: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set(v8::BigInt::new_from_i64(scope, self).into());
    }
    fn bits(&self) -> Option<u64> {
        Some(*self as u64)
    }
    fn of(bits: u64) -> Self {
        bits as i64
    }
}

impl Wasm for f32 {
    const TYPE: Type = Type::Float32;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        value.number_value(scope).unwrap_or(0.0) as f32
    }
    fn give(self, _: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set_double(f64::from(self));
    }
    fn bits(&self) -> Option<u64> {
        Some(u64::from(match self.is_nan() {
            true => f32::NAN.to_bits(),
            false => self.to_bits(),
        }))
    }
    fn of(bits: u64) -> Self {
        f32::from_bits(bits as u32)
    }
}

impl Wasm for f64 {
    const TYPE: Type = Type::Float64;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        value.number_value(scope).unwrap_or(0.0)
    }
    fn give(self, _: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set_double(self);
    }
    fn bits(&self) -> Option<u64> {
        Some(match self.is_nan() {
            true => f64::NAN.to_bits(),
            false => self.to_bits(),
        })
    }
    fn of(bits: u64) -> Self {
        f64::from_bits(bits)
    }
}

/// A wasm value an import takes, by its type in wasm.
trait Argument: Wasm {
    const VALUE: ValType;
}

macro_rules! arguments {
    ($($kind:ty: $value:ident,)*) => {
        $(impl Argument for $kind {
            const VALUE: ValType = ValType::$value;
        })*
    };
}

arguments! { i32: I32, i64: I64, f32: F32, f64: F64, }

/// What an import's function returns: its result, or for one that may owe lists, which has none,
/// whether it does.
macro_rules! returns {
    (true) => {
        i32
    };
    (false) => {
        ()
    };
    (false $result:ty) => {
        $result
    };
}

/// Runs a host call's body so that a panic in it (in the gpu glue, say) stops the one guest rather
/// than unwinding into V8, which would abort the process.
pub(crate) fn contained<R>(call: impl FnOnce() -> R) -> Result<R, String> {
    be_wasm_panic::contain(call).map_err(|message| format!("a host call panicked: {message}"))
}

/// Throws an Error with `message` into the guest that called.
pub(crate) fn throw(scope: &mut v8::PinScope<'_, '_>, message: &str) {
    let message = v8::String::new(scope, message).unwrap_or_else(|| v8::String::empty(scope));
    let error = v8::Exception::error(scope, message);
    scope.throw_exception(error);
}

/// Runs a host call's body for the guest, or has its tape answer it, leaving in its State why it
/// must stop, if it must.
#[inline]
fn answered<H: Answers, R: Wasm + Default>(
    state: &mut State,
    view: View,
    name: &str,
    called: &Called<'_>,
    call: impl FnOnce(&mut Guest<'_, H>) -> Result<R, String>,
) -> R {
    // It stopped in a fast call, which its code runs on from until V8 next looks.
    if state.fatal.is_some() {
        return R::default();
    }
    // It may still say it panicked there, having no room.
    let result = match state.reallocating && name != PANIC {
        true => Err("the app called its host from cabi_realloc".to_owned()),
        false => {
            let mut taped = false;
            let played = state.tape.as_mut().filter(|_| H::TAPED).and_then(|tape| {
                taped = true;
                tape.called(called)
            });
            match played {
                Some(played) => play(state, view, called, played).map(R::of),
                None => {
                    let result = contained(|| call(&mut Guest::new(&mut *state, view))).flatten();
                    if taped {
                        hear(state, result.as_ref().map(Wasm::bits));
                    }
                    result
                }
            }
        }
    };
    result.unwrap_or_else(|trap| {
        state.fatal.get_or_insert(trap);
        R::default()
    })
}

/// Tells the guest's tape what a host call returned, or why it stopped the guest.
#[cold]
fn hear(state: &mut State, result: Result<Option<u64>, &String>) {
    let Some(tape) = &mut state.tape else {
        return;
    };
    match result {
        Ok(Some(bits)) => tape.answered(Answer::Number(bits)),
        Ok(None) => tape.answered(Answer::Nothing),
        Err(trap) => tape.answered(Answer::Trap(trap.into())),
    }
}

/// Gives the guest what a tape `played` for its call, and answers the bits the call returns.
#[cold]
fn play(
    state: &mut State,
    view: View,
    called: &Called<'_>,
    played: Answer<'static>,
) -> Result<u64, String> {
    match played {
        Answer::Nothing => Ok(0),
        Answer::Number(bits) => Ok(bits),
        Answer::Written { head, lists } => {
            // Where a result goes is the last argument of a call that writes one.
            let at = called.arguments.last().copied().unwrap_or_default() as u32;
            match lists.is_empty() {
                true => view.write(at, &head)?,
                false => {
                    state.owed = Some(Owed {
                        at,
                        head: head.into_owned(),
                        lists: lists.into_owned(),
                    });
                }
            }
            Ok(0)
        }
        Answer::Trap(trap) => Err(trap.into_owned()),
    }
}

/// As `answered`, whether the guest is owed the result's lists.
fn owed<H: Answers>(
    state: &mut State,
    view: View,
    name: &str,
    called: &Called<'_>,
    call: impl FnOnce(&mut Guest<'_, H>) -> Result<(), String>,
) -> i32 {
    answered(state, view, name, called, call);
    i32::from(state.fatal.is_none() && state.owed.is_some())
}

macro_rules! answers {
    (true) => {
        owed
    };
    (false) => {
        answered
    };
}

/// Throws, after an ordinary host call, where the guest must stop.
pub(crate) fn stop<'s>(scope: &mut v8::PinScope<'s, '_>, data: v8::Local<'s, v8::Value>) {
    // the function's data is its State (state_of).
    // unsafe(memory)
    if let Some(fatal) = &unsafe { state_of(data) }.fatal {
        throw(scope, &fatal.clone());
    }
}

/// A host function: fast-API when `fast`, else ordinary.
fn function<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    name: &str,
    data: v8::Local<'s, v8::Value>,
    slow: impl v8::MapFnTo<v8::FunctionCallback>,
    fast: Option<&'static [CFunction]>,
) -> Result<v8::Local<'s, v8::Function>, String> {
    let template = v8::FunctionTemplate::builder(slow).data(data);
    let template = match fast {
        Some(fast) => template.build_fast(scope, fast),
        None => template.build(scope),
    };
    template
        .get_function(scope)
        .ok_or_else(|| format!("{name} could not be made"))
}

/// A function making a host function of each import, which `$host` answers, fast-API when asked.
macro_rules! bind {
    ($define:ident, $host:ty: $($glue:path, $module:literal, $name:literal, $export:literal,
        $owes:tt, $pointers:literal, ($($argument:ident: $kind:ty),*) $(-> $result:ty)?;)*) => {
        pub(crate) fn $define<'s>(
            scope: &mut v8::PinScope<'s, '_>,
            defined: &mut Defined<'s>,
            data: v8::Local<'s, v8::Value>,
            fast: bool,
        ) -> Result<(), String> {
            let mut owing: Vec<Owing<'s>> = Vec::new();
            $({
                extern "C" fn fast_call(
                    _receiver: v8::Local<v8::Value>,
                    $($argument: $kind,)*
                    options: &FastApiCallbackOptions,
                ) -> returns!($owes $($result)?) {
                    // V8 hands a fast call the options of the function it calls, whose
                    // data is its State (state_of).
                    let state = unsafe { state_of(options.data) };
                    let view = state.view();
                    let called = Called {
                        import: const { method_id($export) },
                        arguments: &[$(Wasm::bits(&$argument).unwrap_or_default()),*],
                        pointers: $pointers,
                    };
                    let result = answers!($owes)(state, view, $name, &called, |guest: &mut Guest<'_, $host>| {
                        $glue(guest, $($argument),*)
                    });
                    if state.fatal.is_some() {
                        state.isolate.terminate_execution();
                    }
                    result
                }
                #[allow(unused_assignments)]
                fn slow_call<'s>(
                    scope: &mut v8::PinScope<'s, '_>,
                    arguments: v8::FunctionCallbackArguments<'s>,
                    mut returned: v8::ReturnValue<v8::Value>,
                ) {
                    // the function's data is its State (state_of).
                    let state = unsafe { state_of(arguments.data()) };
                    #[allow(unused_mut, unused_variables, unused_assignments)]
                    let mut index = 0;
                    $(
                        let $argument = <$kind as Wasm>::from_value(scope, arguments.get(index));
                        index += 1;
                    )*
                    let view = state.view_in(scope);
                    let called = Called {
                        import: const { method_id($export) },
                        arguments: &[$(Wasm::bits(&$argument).unwrap_or_default()),*],
                        pointers: $pointers,
                    };
                    let result = answers!($owes)(state, view, $name, &called, |guest: &mut Guest<'_, $host>| {
                        $glue(guest, $($argument),*)
                    });
                    stop(scope, arguments.data());
                    result.give(scope, &mut returned);
                }
                const INFO: CFunctionInfo = CFunctionInfo::new(
                    <returns!($owes $($result)?) as Wasm>::TYPE.as_info(),
                    &[
                        Type::V8Value.as_info(),
                        $(<$kind as Wasm>::TYPE.as_info(),)*
                        Type::CallbackOptions.as_info(),
                    ],
                    Int64Representation::BigInt,
                );
                const FAST: [CFunction; 1] = [CFunction::new(fast_call as *const c_void, &INFO)];
                // What a guest panicked with is thrown, as only an ordinary function can, with
                // where it was.
                let fast = (fast && $name != PANIC).then_some(&FAST[..]);
                let made = function(scope, $name, data, slow_call, fast)?;
                match $owes {
                    true => owing.push(Owing {
                        module: $module,
                        name: $name,
                        parameters: vec![$(<$kind as Argument>::VALUE),*],
                        function: made,
                    }),
                    false => defined.define($module, $name, made.into()),
                }
            })*
            static AROUND: OnceLock<Module> = OnceLock::new();
            owing::define(scope, defined, data, owing, &AROUND)
        }
    };
}

macro_rules! bind_gpu {
    ($($imports:tt)*) => {
        bind! { define_gpu, Gpu: $($imports)* }
    };
}

macro_rules! bind_guest {
    ($($imports:tt)*) => {
        bind! { define_guest, State: $($imports)* }
    };
}

be_wasm_gpu_host::gpu_imports!(bind_gpu);
be_wasm_guest_host::guest_imports!(bind_guest);
