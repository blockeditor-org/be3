//! Carrying out a dynamically linked app's Plan (be-wasm-dylink) on an isolate, as
//! projects/be3/crates/be-host/web/dylink.js does in the browser: the root library is instantiated first, the
//! memory grown to hold the rest, and each library and then the app instantiated against
//! `WebAssembly.Global`s for their addresses, the root's function table, and the functions
//! earlier modules export.

use std::sync::Arc;

use be_wasm_dylink::{
    APPLY_DATA_RELOCS, CONSTRUCTORS, Import, PAGE_SIZE, Plan, STACK_POINTER, TABLE,
};

use crate::engine::{self, Module};
use crate::instance::{self, Answers};

#[derive(Clone)]
pub(crate) enum Program {
    Whole(Module),
    Linked(Arc<[Module]>),
}

impl Program {
    pub(crate) fn first(&self) -> &Module {
        match self {
            Self::Whole(module) => module,
            Self::Linked(modules) => &modules[0],
        }
    }

    pub(crate) fn modules(&self) -> &[Module] {
        match self {
            Self::Whole(module) => std::slice::from_ref(module),
            Self::Linked(modules) => modules,
        }
    }
}

/// The plan of the module's link, made as it was built, or none for one linked to no libraries.
pub(crate) fn planned(module: &engine::Shape) -> Option<&Plan> {
    module.plan.as_deref()
}

fn exported_i32(
    scope: &mut v8::PinScope<'_, '_>,
    exports: v8::Local<v8::Object>,
    name: &str,
) -> Option<i32> {
    let global = engine::get(scope, exports, name)?;
    engine::global_value(scope, global)
}

fn table<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    root: v8::Local<v8::Object>,
) -> Result<v8::Local<'s, v8::Object>, String> {
    engine::get(scope, root, TABLE)
        .and_then(|table| table.to_object(scope))
        .ok_or_else(|| format!("the root library does not export {TABLE}"))
}

/// The plan the app carries, placed in `memory`, which grows to hold it.
pub(crate) fn place(
    scope: &mut v8::PinScope<'_, '_>,
    plan: &Plan,
    root: v8::Local<v8::Object>,
    memory: v8::Local<v8::Object>,
) -> Result<Plan, String> {
    let table = table(scope, root)?;
    let size = engine::get(scope, table, "length").and_then(|length| length.uint32_value(scope));
    if size.map(u64::from) != Some(plan.table_size) {
        return Err("the root library's table is not of the size the app is linked to".to_owned());
    }
    let placed =
        grow(scope, memory, plan.pages).ok_or("the memory could not grow to hold the app")?;
    let placed = placed
        .checked_mul(PAGE_SIZE)
        .ok_or("the app lies past a 32-bit address space")?;
    plan.clone().placed(placed)
}

/// Grows `memory` by `pages`, as `memory.grow` does, answering the pages it had, or
/// none if it could not.
pub(crate) fn grow(
    scope: &mut v8::PinScope<'_, '_>,
    memory: v8::Local<v8::Object>,
    pages: u32,
) -> Option<u32> {
    let pages = engine::number(scope, f64::from(pages));
    engine::call(scope, memory, "grow", &[pages]).and_then(|had| had.uint32_value(scope))
}

fn fill_slots(
    scope: &mut v8::PinScope<'_, '_>,
    table: v8::Local<v8::Object>,
    plan: &Plan,
    exports: v8::Local<v8::Object>,
    module: usize,
) -> Result<(), String> {
    for slot in plan.slots.iter().filter(|slot| slot.module == module) {
        let function = instance::function(scope, exports, &slot.name).ok_or_else(|| {
            format!(
                "the address of {} is taken, and nothing exports it",
                slot.name
            )
        })?;
        let index = engine::number(scope, slot.slot as f64);
        engine::call(scope, table, "set", &[index, function.into()])
            .ok_or_else(|| format!("{} could not be put in the function table", slot.name))?;
    }
    Ok(())
}

fn unexported(name: &str) -> String {
    format!("{name} is imported, and the module the plan names does not export it")
}

fn called(result: Option<Result<v8::Local<v8::Value>, ()>>, failure: &str) -> Result<(), String> {
    match result {
        None | Some(Ok(_)) => Ok(()),
        Some(Err(())) => Err(failure.to_owned()),
    }
}

/// Instantiates every module after the root against it, as the plan says, and answers the app's
/// exports.
pub(crate) fn link<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    answers: &Answers<'s>,
    modules: &[Module],
    plan: &Plan,
    root: v8::Local<'s, v8::Object>,
) -> Result<v8::Local<'s, v8::Object>, String> {
    let table = table(scope, root)?;
    let grown = engine::number(scope, f64::from(plan.table_grow as u32));
    engine::call(scope, table, "grow", &[grown])
        .ok_or("the function table could not grow for the app")?;
    fill_slots(scope, table, plan, root, 0)?;
    let stack_pointer = engine::get(scope, root, STACK_POINTER)
        .ok_or_else(|| format!("the root library does not export {STACK_POINTER}"))?;
    let mut instances = vec![root];
    for (index, module) in modules.iter().enumerate().skip(1) {
        let placed = &plan.modules[index];
        let mut imports = Vec::new();
        let mut own = Vec::new();
        for (import, resolution) in module.shape.imports.iter().zip(&placed.imports) {
            let name = import.name.as_str();
            let resolved: v8::Local<v8::Value> = match *resolution {
                Import::Table => table.into(),
                Import::StackPointer => stack_pointer,
                Import::MemoryBase => engine::global(scope, placed.memory_base as i32, false)?,
                Import::TableBase => engine::global(scope, placed.table_base as i32, false)?,
                Import::FunctionSlot(value) => engine::global(scope, value, true)?,
                Import::Function(definer) => engine::get(scope, instances[definer], name)
                    .filter(|export| export.is_function() || export.is_object())
                    .ok_or_else(|| unexported(name))?,
                Import::Address(definer) if definer < index => {
                    let value = exported_i32(scope, instances[definer], name)
                        .ok_or_else(|| unexported(name))?;
                    engine::global(scope, plan.address(definer, value)? as i32, true)?
                }
                Import::Address(_) => {
                    let entry = engine::global(scope, 0, true)?;
                    own.push((name.to_owned(), entry));
                    entry
                }
                Import::Elsewhere => answers.answer(scope, import)?,
            };
            imports.push((import, resolved));
        }
        let exports = instance::instantiate(scope, module, imports)?;
        for (name, entry) in own {
            let value = exported_i32(scope, exports, &name).ok_or_else(|| unexported(&name))?;
            engine::set_global_value(scope, entry, plan.address(index, value)? as i32)
                .ok_or_else(|| format!("{name} could not be relocated"))?;
        }
        fill_slots(scope, table, plan, exports, index)?;
        called(
            instance::call_export(scope, exports, APPLY_DATA_RELOCS, &[]),
            "the app's data could not be relocated",
        )?;
        called(
            instance::call_export(scope, exports, CONSTRUCTORS, &[]),
            "the app could not run its constructors",
        )?;
        instances.push(exports);
    }
    instances
        .pop()
        .ok_or_else(|| "there is no module to link".to_owned())
}
