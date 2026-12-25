//! The WIT world both sides are generated from.

use std::path::Path;

use wit_parser::{Function, Resolve, Type, TypeDefKind, WorldId, WorldItem};

pub(crate) struct Wit {
    pub(crate) path: String,
    pub(crate) world: String,
}

impl Wit {
    pub(crate) fn read(&self, root: &Path) -> Result<(Resolve, WorldId), String> {
        let path = root.join(&self.path);
        let mut resolve = Resolve::new();
        let (package, _) = resolve
            .push_dir(&path)
            .map_err(|error| format!("{}: {error:#}", path.display()))?;
        let world = resolve
            .select_world(&[package], Some(&self.world))
            .map_err(|error| format!("{error:#}"))?;
        Ok((resolve, world))
    }
}

/// The functions of the interfaces `world` imports that wait, by the WIT's names.
pub(crate) fn waiting(resolve: &Resolve, world: WorldId) -> Vec<String> {
    let interfaces = resolve.worlds[world].imports.values();
    interfaces
        .filter_map(|item| match item {
            WorldItem::Interface { id, .. } => Some(&resolve.interfaces[*id].functions),
            _ => None,
        })
        .flat_map(|functions| functions.values())
        .filter(|function| waits(resolve, function))
        .map(|function| function.name.clone())
        .collect()
}

/// Whether a function is `async`, or takes or answers a future or a stream.
pub(crate) fn waits(resolve: &Resolve, function: &Function) -> bool {
    let streams = |ty: &Type| match ty {
        Type::Id(id) => matches!(
            resolve.types[*id].kind,
            TypeDefKind::Future(_) | TypeDefKind::Stream(_)
        ),
        _ => false,
    };
    function.kind.is_async()
        || function.params.iter().any(|param| streams(&param.ty))
        || function.result.iter().any(streams)
}
