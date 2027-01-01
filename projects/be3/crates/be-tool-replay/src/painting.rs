use std::collections::BTreeMap;

use be_host_recorder::Step;
use be_sdk_api::debug::paintings as of_an_app;
use be_wasm_ops::{Carried, Connection, FrameHead, Frames, Method, OpId, OpKind, Side, Started};
use be_wasm_root_api::paintings::{self as of_the_root, WholeWindow};
use be_wasm_sandbox_api::sandbox::{self, embed::Call};
use be_wasm_schema::Decode;
use beui_paint_format::ScreenPaintings;

use crate::Played;

/// The op a guest is asked by, which no host came to.
const ASKED: OpId = 1 << 62;
/// How many times over a guest is given what it asked for before it answers.
const ROUNDS: usize = 16;

/// The calls a guest has open that say what an instance it spawned sent (`Instance.next`), by that
/// instance.
#[derive(Default)]
pub struct Instances(BTreeMap<OpId, OpId>);

impl Instances {
    pub fn went(&mut self, step: &Step) {
        for frame in &step.delivered {
            if let Ok(FrameHead::Complete { op, .. }) = FrameHead::of(frame) {
                self.0.retain(|_, next| *next != op);
            }
        }
        for frame in &step.sent {
            self.sent(frame);
        }
    }

    /// Notes `frame`, and answers what it hands an instance, if it does, and which.
    pub fn sent(&mut self, frame: &[u8]) -> Option<(OpId, Frames)> {
        let Ok((
            FrameHead::Start {
                op, parent, method, ..
            },
            args,
        )) = FrameHead::split(frame)
        else {
            return None;
        };
        // By its head alone: one that was open as the recording begins is without its arguments
        // (`Replay::open`), which no call accepts.
        if method == named(sandbox::METHODS, "#instance.next").id {
            self.0.insert(parent?, op);
            return None;
        }
        let started = Started::new(op, parent, method, args.to_vec());
        if !Call::accepts(&started) {
            return None;
        }
        match Call::accept(&mut Connection::new(Side::Host), started)? {
            Call::InstanceSend { this, frames, .. } => Some((this.op(), frames)),
            _ => None,
        }
    }

    /// What tells the guest that `instance` sent `frames`.
    pub(crate) fn says(&mut self, instance: OpId, frames: Frames) -> Option<Vec<u8>> {
        let op = self.0.remove(&instance)?;
        let said: Result<Frames, String> = Ok(frames);
        Some(FrameHead::Complete { op, error: None }.frame(&Carried::of(&said)))
    }
}

pub(crate) fn named(of: &'static [Method], name: &str) -> Method {
    let named = of.iter().find(|method| method.name.ends_with(name));
    *named.expect("the interface has the method")
}

/// What a guest paints where its replay stands, which ends it. The root asks its apps, each of which
/// `app` answers for, by its instance.
pub fn painted(
    guest: &mut Played,
    app: impl FnMut(OpId) -> Option<ScreenPaintings>,
) -> Result<ScreenPaintings, String> {
    let asks = match guest.root {
        true => of_the_root::METHODS,
        false => of_an_app::METHODS,
    };
    let painted: Vec<u8> = asked(guest, named(asks, "#paintings"), app)?;
    match painted.is_empty() {
        true => Ok(ScreenPaintings::default()),
        false => ScreenPaintings::decode(&painted),
    }
}

/// What the root says its window is where its replay stands, which ends it.
pub fn window(root: &mut Played) -> Result<WholeWindow, String> {
    let window: Option<WholeWindow> =
        asked(root, named(of_the_root::METHODS, "#window"), |_| None)?;
    window.ok_or_else(|| "the root had drawn no frame".to_owned())
}

/// What a guest answers `asks`, a call without arguments.
fn asked<T: for<'any> Decode<'any>>(
    guest: &mut Played,
    asks: Method,
    mut app: impl FnMut(OpId) -> Option<ScreenPaintings>,
) -> Result<T, String> {
    let of_an_app = named(of_an_app::METHODS, "#paintings");
    let start = FrameHead::Start {
        op: ASKED,
        parent: None,
        method: asks.id,
        kind: OpKind::Awaited,
    };
    let mut frames = vec![start.frame(&Carried::of(&()))];
    // The instances it asked in turn, and whether each was heard to answer.
    let mut heard = Vec::new();
    for _ in 0..ROUNDS {
        for frame in guest.replay.ask(std::mem::take(&mut frames))? {
            if let (FrameHead::Complete { op: ASKED, error }, answer) =
                FrameHead::split(&frame).map_err(|why| why.to_string())?
            {
                return match error {
                    Some(error) => Err(format!("it did not answer {}: {error:?}", asks.name)),
                    None => be_wasm_ops::decode(answer)
                        .ok_or_else(|| format!("what it answers {} cannot be read", asks.name)),
                };
            }
            let Some((instance, handed)) = guest.instances.sent(&frame) else {
                continue;
            };
            let asked = handed
                .0
                .iter()
                .filter_map(|frame| match FrameHead::of(frame) {
                    Ok(FrameHead::Start { op, method, .. }) if method == of_an_app.id => {
                        let head = FrameHead::Complete { op, error: None };
                        let painted = app(instance).unwrap_or_default().encode();
                        Some(head.frame(&Carried::of(&painted)))
                    }
                    _ => None,
                });
            let answers: Vec<Vec<u8>> = asked.collect();
            if !answers.is_empty() {
                let told = guest.instances.says(instance, Frames(answers));
                heard.push((instance, told.is_some()));
                frames.extend(told);
            }
        }
    }
    Err(format!(
        "it did not answer {}, having asked {heard:?} (each instance, and whether it listened for \
         its answer)",
        asks.name
    ))
}
