use std::collections::BTreeMap;

use be_wasm_dylink::{PLAN_SECTION, Plan};
use be_wasm_ops::{FrameHead, MethodId, OpId, method_id, open::MethodNames};

/// The libraries `module` links, each by its SHA-256.
pub fn libraries(module: &[u8]) -> Result<Vec<String>, String> {
    let sections = wasmparser::Parser::new(0).parse_all(module).flatten();
    let plan = sections.into_iter().find_map(|section| match section {
        wasmparser::Payload::CustomSection(section) if section.name() == PLAN_SECTION => {
            Some(Plan::read(section.data()))
        }
        _ => None,
    });
    Ok(plan
        .transpose()?
        .map_or_else(Vec::new, |plan| plan.libraries))
}

/// What a guest's frames and calls are named by, and the ops they are of.
pub struct Names {
    methods: MethodNames,
    imports: BTreeMap<MethodId, String>,
    ops: BTreeMap<OpId, MethodId>,
}

impl Names {
    /// Those of a guest that is of `modules`: its own and the libraries it links.
    pub fn of<'a>(modules: impl IntoIterator<Item = &'a [u8]>) -> Self {
        let sections = modules
            .into_iter()
            .flat_map(|module| wasmparser::Parser::new(0).parse_all(module));
        let mut imports = BTreeMap::new();
        for section in sections {
            let Ok(wasmparser::Payload::ImportSection(section)) = section else {
                continue;
            };
            for import in section.into_imports().flatten() {
                let name = format!("{}#{}", import.module, import.name);
                imports.insert(method_id(&name), name);
            }
        }
        Self {
            methods: MethodNames::of(be_host_base::ops::interfaces()),
            imports,
            ops: BTreeMap::new(),
        }
    }

    pub fn import(&self, import: MethodId) -> String {
        let name = self.imports.get(&import).cloned();
        name.unwrap_or_else(|| self.methods.named(import))
    }

    /// What `frame` is, in the order they went.
    pub fn frame(&mut self, frame: &[u8]) -> String {
        let head = match FrameHead::of(frame) {
            Ok(head) => head,
            Err(why) => return format!("a frame that cannot be read: {why}"),
        };
        if let FrameHead::Start { op, method, .. } = head {
            self.ops.insert(op, method);
        }
        let op = head.op();
        let method = match self.ops.get(&op) {
            Some(method) => self.methods.named(*method),
            None => format!("op {op:#x}"),
        };
        let size = frame.len();
        match head {
            FrameHead::Start { .. } => format!("{method}, {size} B"),
            FrameHead::Yield { .. } => format!("an item of {method}, {size} B"),
            FrameHead::Complete { error, .. } => {
                self.ops.remove(&op);
                match error {
                    None => format!("the answer of {method}, {size} B"),
                    Some(error) => format!("{method} failed: {error:?}"),
                }
            }
            FrameHead::Cancel { .. } => format!("{method} canceled"),
            FrameHead::Credit { items, .. } => format!("{items} more items of {method} asked"),
        }
    }
}
