use std::collections::{HashMap, HashSet};

use wasmparser::{ElementItems, ExternalKind, Operator, Parser, Payload, TypeRef};

use super::what_a_host_records_of_its_guests_replays_in_a_process_of_its_own::staged_modules;

/// What of `bytes`, a module, a replay or a guest's memory put back would miss
/// (projects/be3/guides/apps/runtime.md, Recording a guest): arithmetic that differs by machine,
/// and a change of anything but the memory once it is linked.
fn broken_rules(bytes: &[u8]) -> wasmparser::Result<Vec<String>> {
    let (mut functions, mut globals) = (0, 0);
    // A module that imports no stack pointer has it as its first global.
    let mut stack_pointer = 0;
    // The functions run only as the module is linked, and those anything else may call.
    let (mut linking, mut reached) = (HashSet::new(), HashSet::new());
    let mut changing: Vec<(u32, String)> = Vec::new();
    let mut callers: HashMap<u32, HashSet<u32>> = HashMap::new();
    let mut broken = Vec::new();
    for payload in Parser::new(0).parse_all(bytes) {
        match payload? {
            Payload::ImportSection(imports) => {
                for import in imports.into_imports() {
                    let import = import?;
                    match import.ty {
                        TypeRef::Func(_) | TypeRef::FuncExact(_) => functions += 1,
                        TypeRef::Global(_) => {
                            if import.name == be_wasm_dylink::STACK_POINTER {
                                stack_pointer = globals;
                            }
                            globals += 1;
                        }
                        _ => {}
                    }
                }
            }
            Payload::ExportSection(exports) => {
                for export in exports {
                    let export = export?;
                    if export.kind == ExternalKind::Func {
                        // The functions the linker makes, all of them for that.
                        match export.name.starts_with("__wasm_") {
                            true => linking.insert(export.index),
                            false => reached.insert(export.index),
                        };
                    }
                }
            }
            // What the table holds, anything may call through it.
            Payload::ElementSection(elements) => {
                for element in elements {
                    if let ElementItems::Functions(held) = element?.items {
                        for function in held {
                            reached.insert(function?);
                        }
                    }
                }
            }
            Payload::StartSection { func, .. } => {
                linking.insert(func);
            }
            Payload::CodeSectionEntry(body) => {
                let index = functions;
                functions += 1;
                for operator in body.get_operators_reader()? {
                    let operator = operator?;
                    match &operator {
                        Operator::Call { function_index } => {
                            callers.entry(*function_index).or_default().insert(index);
                        }
                        Operator::RefFunc { function_index } => {
                            reached.insert(*function_index);
                        }
                        Operator::GlobalSet { global_index } if *global_index == stack_pointer => {}
                        Operator::GlobalSet { .. }
                        | Operator::TableSet { .. }
                        | Operator::TableGrow { .. }
                        | Operator::TableFill { .. }
                        | Operator::TableCopy { .. }
                        | Operator::TableInit { .. }
                        | Operator::ElemDrop { .. }
                        | Operator::MemoryInit { .. }
                        | Operator::DataDrop { .. } => {
                            changing.push((index, format!("{operator:?} in function {index}")));
                        }
                        Operator::I8x16RelaxedSwizzle
                        | Operator::I32x4RelaxedTruncF32x4S
                        | Operator::I32x4RelaxedTruncF32x4U
                        | Operator::I32x4RelaxedTruncF64x2SZero
                        | Operator::I32x4RelaxedTruncF64x2UZero
                        | Operator::F32x4RelaxedMadd
                        | Operator::F32x4RelaxedNmadd
                        | Operator::F64x2RelaxedMadd
                        | Operator::F64x2RelaxedNmadd
                        | Operator::I8x16RelaxedLaneselect
                        | Operator::I16x8RelaxedLaneselect
                        | Operator::I32x4RelaxedLaneselect
                        | Operator::I64x2RelaxedLaneselect
                        | Operator::F32x4RelaxedMin
                        | Operator::F32x4RelaxedMax
                        | Operator::F64x2RelaxedMin
                        | Operator::F64x2RelaxedMax
                        | Operator::I16x8RelaxedQ15mulrS
                        | Operator::I16x8RelaxedDotI8x16I7x16S
                        | Operator::I32x4RelaxedDotI8x16I7x16AddS => {
                            broken.push(format!("{operator:?} in function {index}"));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    broken.extend(changing.into_iter().filter_map(|(index, change)| {
        // lld has the constructors call a function of its own that sets the globals.
        let links = linking.contains(&index)
            || !reached.contains(&index)
                && (callers.get(&index)).is_some_and(|callers| callers.is_subset(&linking));
        (!links).then_some(change)
    }));
    Ok(broken)
}

#[test]
fn a_shipped_module_changes_nothing_but_its_memory_and_does_no_relaxed_simd() {
    let module = wat::parse_str(
        "(module (table 1 funcref) (elem (i32.const 0) $both) (memory 1) (data $list \"list\")
            (global (mut i32) (i32.const 0)) (global (mut i32) (i32.const 0))
            (func $sets (global.set 1 (i32.const 1)))
            (func $both (global.set 1 (i32.const 2)))
            (func (export \"__wasm_call_ctors\")
                (call $sets)
                (call $both)
                (memory.init $list (i32.const 0) (i32.const 0) (i32.const 4)))
            (func (param v128 v128 v128) (result v128)
                (global.set 0 (i32.const 1))
                (global.set 1 (i32.const 1))
                (table.set (i32.const 0) (ref.null func))
                (f32x4.relaxed_madd (local.get 0) (local.get 1) (local.get 2))))",
    )
    .expect("the module is one");
    let broken = broken_rules(&module).expect("the module reads");
    assert_eq!(
        broken.len(),
        4,
        "the relaxed SIMD, the global and the table, and of its constructors the one the table \
         holds: {broken:?}"
    );

    let modules = staged_modules();
    assert!(modules.len() > 40, "every app is staged: {modules:?}");
    // Reading them all takes most of a minute of an unoptimised reader.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let read = || {
        let mut broken = Vec::new();
        while let Some(path) = modules.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
        {
            let bytes = std::fs::read(path).expect("a module is readable");
            let rules = broken_rules(&bytes).expect("a module reads");
            if !rules.is_empty() {
                let shown = &rules[..rules.len().min(5)];
                broken.push(format!(
                    "{}: {} times, {shown:?}",
                    path.display(),
                    rules.len()
                ));
            }
        }
        broken
    };
    let broken: Vec<String> = std::thread::scope(|scope| {
        let readers: Vec<_> = (0..4).map(|_| scope.spawn(read)).collect();
        (readers.into_iter())
            .flat_map(|reader| reader.join().expect("a reader finishes"))
            .collect()
    });
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}
