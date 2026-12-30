use std::collections::BTreeMap;

use be_lib_ui_types::{
    ImeEvent, Input, Keystroke,
    input::{Timed, decode},
};
use be_sdk_api::{AppInput, host::__args::HOST_INPUT};
use be_wasm_dylink::{PLAN_SECTION, Plan};
use be_wasm_ops::{FrameHead, MethodId, OpId, method_id, open::MethodNames};
use be_wasm_root_api::input::__args::{INPUT_DELIVER, InputDeliverArgs};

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
        let (head, carried) = match FrameHead::split(frame) {
            Ok(split) => split,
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
            FrameHead::Start {
                method: INPUT_DELIVER,
                ..
            } => format!("{method}, {size} B{}", delivered(carried)),
            FrameHead::Start { .. } => format!("{method}, {size} B"),
            FrameHead::Yield { .. } => {
                let said = match self.ops.get(&op) {
                    Some(&HOST_INPUT) => heard(carried),
                    _ => String::new(),
                };
                format!("an item of {method}, {size} B{said}")
            }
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

/// Each event a root was delivered with `args`, a line each.
fn delivered(args: &[u8]) -> String {
    let Some(InputDeliverArgs { scale, events, .. }) = be_wasm_ops::decode(args) else {
        return ", which cannot be read".to_owned();
    };
    match decode(&events) {
        Ok(events) => events
            .into_iter()
            .map(|Timed { input, time }| {
                let at = time.map_or_else(String::new, |time| {
                    format!(", sampled at {:.4} s", time as f64 / 1e9)
                });
                format!("\n           {}{at}", said(&input.scaled(1.0 / scale)))
            })
            .collect(),
        Err(why) => format!(", and {why}"),
    }
}

/// Each event an app was given with `item` of its input, a line each.
fn heard(item: &[u8]) -> String {
    let Some(inputs) = be_wasm_ops::decode::<Vec<AppInput>>(item) else {
        return ", which cannot be read".to_owned();
    };
    let events = inputs.iter().flat_map(|input| match input {
        AppInput::Batch(batch) => batch
            .events
            .iter()
            .map(|event| (batch.screen, event))
            .collect(),
        _ => Vec::new(),
    });
    events
        .map(|(screen, event)| {
            let over = event.over.map_or_else(String::new, |over| {
                let (screen, pos) = (over.screen, over.pos);
                format!(", over {screen:?} at {:.1}, {:.1}", pos.x, pos.y)
            });
            let at = event.time_micros.map_or_else(String::new, |time| {
                format!(", sampled at {:.4} s", time as f64 / 1e6)
            });
            format!("\n           {screen:?}: {}{over}{at}", said(&event.input))
        })
        .collect()
}

/// What `input` is, in points: of what was typed or pasted only how long it is, and of a key only
/// that it was pressed, as it may be a letter of a text.
fn said(input: &Input) -> String {
    let point = |pos: &beui_types::Pos2| format!("at {:.1}, {:.1}", pos.x, pos.y);
    match input {
        Input::Touch { id, phase, pos, .. } => {
            format!("finger {} {phase:?} {}", id.finger, point(pos))
        }
        Input::Pen { phase, pos, .. } => format!("pen {phase:?} {}", point(pos)),
        Input::PointerButton {
            pos,
            button,
            pressed,
        } => {
            let did = if *pressed { "pressed" } else { "released" };
            format!("pointer {button:?} {did} {}", point(pos))
        }
        Input::PointerMoved(pos) => format!("pointer moved {}", point(pos)),
        Input::PointerRested(pos) => format!("pointer rested {}", point(pos)),
        Input::Predicted(pos) => format!("predicted {}", point(pos)),
        Input::Key(Keystroke { pressed, .. }) | Input::InterceptedKey { pressed, .. } => {
            format!("a key {}", if *pressed { "pressed" } else { "released" })
        }
        Input::InterceptedTap(_) => "a key tapped".to_owned(),
        Input::Text(text) => format!("text of {} B", text.len()),
        Input::Paste(item) | Input::PastePiece(item) => {
            format!("a paste of {} B", item.data.len())
        }
        Input::Ime(
            ImeEvent::SetComposingText(text)
            | ImeEvent::CommitText(text)
            | ImeEvent::ReplaceText { text, .. },
        ) => format!("text of {} B from the input method", text.len()),
        // Named one by one: another that holds text has to be told apart here before it compiles.
        Input::Ime(
            ImeEvent::Enabled
            | ImeEvent::Disabled
            | ImeEvent::FinishComposing
            | ImeEvent::SetComposingRegion(_)
            | ImeEvent::DeleteSurrounding { .. }
            | ImeEvent::SetSelection { .. },
        )
        | Input::Focus(_)
        | Input::FocusVisible(_)
        | Input::Modifiers(_)
        | Input::PointerLeft
        | Input::PointersCancelled
        | Input::PointerMotion(_)
        | Input::PointerUnlocked
        | Input::ScrollStarted
        | Input::Scroll(_)
        | Input::ScrollEnded
        | Input::Zoom(_)
        | Input::Touchpad(_)
        | Input::FingerTap(_)
        | Input::Back(_) => format!("{input:?}"),
    }
}
