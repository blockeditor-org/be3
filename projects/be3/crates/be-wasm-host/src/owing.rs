//! The gpu's imports whose results may hold lists, each a wasm function around the host's own: it
//! calls that one, which answers whether it owes the guest a list, and `pay` only when it does. So a
//! call that owes nothing, as `set-bind-group` does unless it fails, costs what a fast-API call does.

use std::sync::OnceLock;

use be_wasm_canonical::Realloc;
use wasm_encoder::{
    BlockType, CodeSection, EntityType, ExportKind, ExportSection, Function, FunctionSection,
    ImportSection, TypeSection, ValType,
};

use crate::engine::{self, Defined, Module};
use crate::gpu::{contained, stop};
use crate::instance;
use crate::state::{View, state_of};

/// An import's host function, answering whether the guest is owed its result.
pub(crate) struct Owing<'s> {
    pub(crate) module: &'static str,
    pub(crate) name: &'static str,
    pub(crate) parameters: Vec<ValType>,
    pub(crate) function: v8::Local<'s, v8::Function>,
}

/// The functions around the gpu's imports, compiled once for every guest: the list is one, that of
/// the ABI.
static AROUND: OnceLock<Module> = OnceLock::new();

/// Defines each import as the wasm function around it.
pub(crate) fn define<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    defined: &mut Defined<'s>,
    data: v8::Local<'s, v8::Value>,
    owing: Vec<Owing<'s>>,
) -> Result<(), String> {
    if owing.is_empty() {
        return Ok(());
    }
    let module = match AROUND.get() {
        Some(module) => module,
        None => {
            let compiled = engine::compile_uncached(scope, &around(&owing))?;
            AROUND.get_or_init(|| compiled)
        }
    };
    let pay = v8::Function::builder(pay)
        .data(data)
        .build(scope)
        .ok_or("the gpu's pay could not be made")?;
    let functions = std::iter::once(pay).chain(owing.iter().map(|owing| owing.function));
    let imports = module.shape.imports.iter().zip(functions.map(Into::into));
    let exports = instance::instantiate(scope, module, imports)?;
    for (index, Owing { module, name, .. }) in owing.iter().enumerate() {
        let function = instance::function(scope, exports, &index.to_string())
            .ok_or_else(|| format!("{module}.{name} could not be wrapped"))?;
        defined.define(module, name, function.into());
    }
    Ok(())
}

/// A module that imports `pay` and then each import's own function, and exports the function around
/// each by its place in `owing`.
fn around(owing: &[Owing<'_>]) -> Vec<u8> {
    let mut types = TypeSection::new();
    let mut imports = ImportSection::new();
    let mut functions = FunctionSection::new();
    let mut exports = ExportSection::new();
    let mut code = CodeSection::new();
    types.ty().function([], []);
    imports.import("host", "pay", EntityType::Function(0));
    let count = owing.len() as u32;
    for (import, index) in owing.iter().zip(0u32..) {
        let parameters = || import.parameters.iter().copied();
        types.ty().function(parameters(), [ValType::I32]);
        types.ty().function(parameters(), []);
        let own = 1 + 2 * index;
        imports.import(import.module, import.name, EntityType::Function(own));
        functions.function(own + 1);
        exports.export(&index.to_string(), ExportKind::Func, 1 + count + index);
        let mut body = Function::new([]);
        let mut instructions = body.instructions();
        for parameter in 0..import.parameters.len() as u32 {
            instructions.local_get(parameter);
        }
        instructions.call(1 + index);
        instructions.if_(BlockType::Empty).call(0).end().end();
        code.function(&body);
    }
    let mut module = wasm_encoder::Module::new();
    module
        .section(&types)
        .section(&imports)
        .section(&functions)
        .section(&exports)
        .section(&code);
    module.finish()
}

/// The guest while a result's lists are written into it, which its `cabi_realloc` finds room for.
struct Paid<'a, 's, 'i> {
    scope: &'a mut v8::PinScope<'s, 'i>,
    /// The State, held only between calls into the guest.
    data: v8::Local<'s, v8::Value>,
    view: View,
    /// Whether the guest stopped in `cabi_realloc`, which V8 passes on to its caller.
    stopped: bool,
}

impl be_wasm_canonical::Memory for Paid<'_, '_, '_> {
    fn size(&mut self) -> u64 {
        self.view.size() as u64
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        self.view.read_into(at, into);
    }

    fn write(&mut self, at: u32, bytes: &[u8]) {
        self.view.write_from(at, bytes);
    }
}

impl Realloc for Paid<'_, '_, '_> {
    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, String> {
        // the function's data is its State (state_of), let go of before the guest runs.
        // unsafe(memory)
        let state = unsafe { state_of(self.data) };
        let realloc = state
            .realloc
            .as_ref()
            .ok_or("the app exports no cabi_realloc")?;
        let realloc = v8::Local::new(self.scope, realloc);
        state.reallocating = true;
        let receiver = v8::undefined(self.scope).into();
        let arguments = [0, 0, align, size]
            .map(|argument| v8::Integer::new_from_unsigned(self.scope, argument).into());
        let place = realloc.call(self.scope, receiver, &arguments);
        // as above.
        // unsafe(memory)
        let state = unsafe { state_of(self.data) };
        state.reallocating = false;
        let Some(place) = place else {
            // Its exception is on its way to the guest, and V8 is asked nothing more meanwhile.
            self.stopped = true;
            return Err("the app stopped in cabi_realloc".to_owned());
        };
        self.view = state.view_in(self.scope);
        place
            .int32_value(self.scope)
            .map(|place| place as u32)
            .ok_or_else(|| "cabi_realloc answered no pointer".to_owned())
    }
}

/// Writes what the last call owes the guest that made it, and throws where the guest must stop.
fn pay<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    arguments: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<v8::Value>,
) {
    let data = arguments.data();
    // as in Paid.
    // unsafe(memory)
    let state = unsafe { state_of(data) };
    let view = state.view_in(scope);
    if let Some(owed) = state.owed.take() {
        let mut guest = Paid {
            scope: &mut *scope,
            data,
            view,
            stopped: false,
        };
        let paid = contained(|| owed.pay(&mut guest)).flatten();
        if guest.stopped {
            return;
        }
        if let Err(trap) = paid {
            // as above.
            // unsafe(memory)
            unsafe { state_of(data) }.fatal.get_or_insert(trap);
        }
    }
    stop(scope, data);
}
