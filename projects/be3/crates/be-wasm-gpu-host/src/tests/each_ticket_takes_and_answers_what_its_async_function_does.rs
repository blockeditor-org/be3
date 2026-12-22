use std::collections::{BTreeMap, BTreeSet};

use wit_parser::{Function, Handle, Resolve, Type, TypeDefKind};

const WEBGPU: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../be-wasm-gpu-abi/wit/deps/webgpu/webgpu.wit"
));
const TICKETS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../be-wasm-gpu-abi/wit/tickets.wit"
));

/// A type in words, the same whichever interface it is read from.
fn words(resolve: &Resolve, ty: &Type) -> String {
    let Type::Id(id) = ty else {
        return format!("{ty:?}").to_lowercase();
    };
    let of = |ty: &Option<Type>| ty.as_ref().map_or("_".to_owned(), |ty| words(resolve, ty));
    let definition = &resolve.types[*id];
    match &definition.kind {
        TypeDefKind::Type(ty) => words(resolve, ty),
        TypeDefKind::Handle(Handle::Borrow(id)) => {
            format!("borrow {}", words(resolve, &Type::Id(*id)))
        }
        TypeDefKind::Handle(Handle::Own(id)) => words(resolve, &Type::Id(*id)),
        TypeDefKind::Option(ty) => format!("option {}", words(resolve, ty)),
        TypeDefKind::Result(result) => format!("result {} {}", of(&result.ok), of(&result.err)),
        TypeDefKind::Future(ty) => of(ty),
        // Its next item, or its end.
        TypeDefKind::Stream(ty) => format!("option {}", of(ty)),
        _ => definition
            .name
            .clone()
            .expect("every other type has a name"),
    }
}

/// The functions of `interface`, each with what it takes.
fn functions<'a>(
    resolve: &'a Resolve,
    interface: &str,
    keep: impl Fn(&Function) -> bool,
) -> BTreeMap<String, (Vec<String>, &'a Function)> {
    let (_, interface) = resolve
        .interfaces
        .iter()
        .find(|(_, found)| found.name.as_deref() == Some(interface))
        .expect("the WIT has it");
    interface
        .functions
        .values()
        .filter(|function| keep(function))
        .map(|function| {
            let takes = function
                .params
                .iter()
                .map(|param| words(resolve, &param.ty));
            (function.item_name().to_owned(), (takes.collect(), function))
        })
        .collect()
}

/// `be3:gpu/tickets` stands in for the functions of the pinned wasi:webgpu that wait, each under its
/// own name: a later wasi:webgpu that adds one or changes what one takes or answers changes it too.
#[test]
fn each_ticket_takes_and_answers_what_its_async_function_does() {
    let mut resolve = Resolve::new();
    resolve.push_str("webgpu.wit", WEBGPU).unwrap();
    resolve.push_str("tickets.wit", TICKETS).unwrap();
    let streams = |ty: &Type| {
        matches!(ty, Type::Id(id) if matches!(
            resolve.types[*id].kind,
            TypeDefKind::Future(_) | TypeDefKind::Stream(_)
        ))
    };
    let waiting = functions(&resolve, "webgpu", |function| {
        function.kind.is_async() || function.result.iter().any(streams)
    });
    let tickets = functions(&resolve, "tickets", |function| function.name != "poll");
    let takes = |functions: &BTreeMap<String, (Vec<String>, &Function)>| -> BTreeMap<_, _> {
        functions
            .iter()
            .map(|(name, (takes, _))| (name.clone(), takes.clone()))
            .collect()
    };
    assert_eq!(takes(&tickets), takes(&waiting));

    let answer = resolve
        .types
        .iter()
        .find_map(|(_, ty)| match (&ty.kind, ty.name.as_deref()) {
            (TypeDefKind::Variant(answer), Some("answer")) => Some(answer),
            _ => None,
        })
        .expect("tickets settle with an answer");
    let settled: BTreeSet<String> = answer
        .cases
        .iter()
        .map(|case| {
            case.ty
                .as_ref()
                .map_or("_".to_owned(), |ty| words(&resolve, ty))
        })
        .collect();
    for (name, (_, function)) in &waiting {
        let result = function.result.as_ref();
        let result = result.map_or("_".to_owned(), |ty| words(&resolve, ty));
        assert!(
            settled.contains(&result),
            "{name} answers {result}, which no ticket settles with: {settled:?}"
        );
    }
}
