//! The gpu and transport imports, one host function each, generated from the ABI's own lists
//! (`gpu_imports!`, `transport_functions!`) as the browser's are. The gpu's lift and lower the
//! canonical ABI (be-wasm-canonical). An import whose result may hold lists cannot write one
//! itself, since that calls the guest, which a fast-API function may not: it answers whether it
//! owes the guest one, and the guest is given a wasm function around it that calls `pay`, an
//! ordinary function, when it does (owing.rs).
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

use be_wasm_gpu_host::transport;
use v8::fast_api::{CFunction, CFunctionInfo, FastApiCallbackOptions, Int64Representation, Type};
use wasm_encoder::ValType;

use crate::engine::Defined;
use crate::owing::{self, Owing};
use crate::state::{Guest, State, View, state_of};

/// A wasm value as a fast-API call and an ordinary call each carry it.
pub(crate) trait Wasm: Sized {
    const TYPE: Type;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self;
    fn give(self, scope: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>);
}

impl Wasm for () {
    const TYPE: Type = Type::Void;
    fn from_value(_: &mut v8::PinScope<'_, '_>, _: v8::Local<v8::Value>) -> Self {}
    fn give(self, _: &mut v8::PinScope<'_, '_>, _: &mut v8::ReturnValue<v8::Value>) {}
}

impl Wasm for i32 {
    const TYPE: Type = Type::Int32;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        value.int32_value(scope).unwrap_or(0)
    }
    fn give(self, _: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set_int32(self);
    }
}

impl Wasm for u32 {
    const TYPE: Type = Type::Uint32;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        value.uint32_value(scope).unwrap_or(0)
    }
    fn give(self, _: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set_int32(self as i32);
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
}

impl Wasm for u64 {
    const TYPE: Type = Type::Uint64;
    fn from_value(_: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        v8::Local::<v8::BigInt>::try_from(value).map_or(0, |value| value.u64_value().0)
    }
    fn give(self, scope: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set(v8::BigInt::new_from_i64(scope, self as i64).into());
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
}

impl Wasm for f64 {
    const TYPE: Type = Type::Float64;
    fn from_value(scope: &mut v8::PinScope<'_, '_>, value: v8::Local<v8::Value>) -> Self {
        value.number_value(scope).unwrap_or(0.0)
    }
    fn give(self, _: &mut v8::PinScope<'_, '_>, returned: &mut v8::ReturnValue<v8::Value>) {
        returned.set_double(self);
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

arguments! { i32: I32, u32: I32, i64: I64, u64: I64, f32: F32, f64: F64, }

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

/// Runs a host call's body for the guest, leaving in its State why it must stop, if it must.
fn answered<R: Default>(
    state: &mut State,
    view: View,
    call: impl FnOnce(&mut Guest<'_>) -> Result<R, String>,
) -> R {
    // It stopped in a fast call, which its code runs on from until V8 next looks.
    if state.fatal.is_some() {
        return R::default();
    }
    let result = match state.reallocating {
        true => Err("the app called its host from cabi_realloc".to_owned()),
        false => contained(|| call(&mut Guest::new(&mut *state, view))).flatten(),
    };
    result.unwrap_or_else(|trap| {
        state.fatal.get_or_insert(trap);
        R::default()
    })
}

/// As `answered`, whether the guest is owed the result's lists.
fn owed(
    state: &mut State,
    view: View,
    call: impl FnOnce(&mut Guest<'_>) -> Result<(), String>,
) -> i32 {
    answered(state, view, call);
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

/// A function making a host function of each `call`, which takes the guest and the import's own
/// arguments, fast-API when asked.
macro_rules! bind {
    ($define:ident: $($call:path, $module:expr, $name:expr, $owes:tt,
        ($($argument:ident: $kind:ty),*) $(-> $result:ty)?;)*) => {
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
                    let result = answers!($owes)(state, view, |guest| $call(guest, $($argument),*));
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
                    let result = answers!($owes)(state, view, |guest| $call(guest, $($argument),*));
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
                let fast = fast.then_some(&FAST[..]);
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
            owing::define(scope, defined, data, owing)
        }
    };
}

macro_rules! bind_gpu {
    ($($glue:path, $module:literal, $name:literal, $export:literal, $owes:tt,
        ($($argument:ident: $kind:ty),*) $(-> $result:ty)?;)*) => {
        bind! { define_gpu: $($glue, $module, $name, $owes, ($($argument: $kind),*) $(-> $result)?;)* }
    };
}

macro_rules! bind_transport {
    ($(fn $name:ident($($argument:ident: $kind:ty),* $(,)?) $(-> $result:ty)?;)+) => {
        bind! {
            define_transport: $(
                transport::$name, be_wasm_guest_abi::HOST_MODULE, stringify!($name), false,
                ($($argument: $kind),*) $(-> $result)?;
            )*
        }
    };
}

be_wasm_gpu_host::gpu_imports!(bind_gpu);
be_wasm_guest_abi::transport_functions!(bind_transport);

/// Every gpu and transport import of an app: fast-API where memories stay put.
pub(crate) fn define_app<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    defined: &mut Defined<'s>,
    data: v8::Local<'s, v8::Value>,
    fast: bool,
) -> Result<(), String> {
    define_gpu(scope, defined, data, fast)?;
    define_transport(scope, defined, data, fast)
}
