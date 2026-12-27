use std::collections::BTreeMap;

use be_host_recorder::{Replay, Step};
use be_sdk_api::debug::paintings as of_an_app;
use be_wasm_ops::{Carried, Connection, FrameHead, Frames, Method, OpId, OpKind, Side, Started};
use be_wasm_root_api::paintings as of_the_root;
use be_wasm_sandbox_api::sandbox::embed::Call;
use beui_paint_format::ScreenPaintings;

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
    fn sent(&mut self, frame: &[u8]) -> Option<(OpId, Frames)> {
        let Ok((
            FrameHead::Start {
                op, parent, method, ..
            },
            args,
        )) = FrameHead::split(frame)
        else {
            return None;
        };
        let started = Started::new(op, parent, method, args.to_vec());
        if !Call::accepts(&started) {
            return None;
        }
        match Call::accept(&mut Connection::new(Side::Host), started)? {
            Call::InstanceNext { this, .. } => {
                self.0.insert(this.op(), op);
                None
            }
            Call::InstanceSend { this, frames, .. } => Some((this.op(), frames)),
            _ => None,
        }
    }

    /// What tells the guest that `instance` sent `frames`.
    fn says(&mut self, instance: OpId, frames: Frames) -> Option<Vec<u8>> {
        let op = self.0.remove(&instance)?;
        let said: Result<Frames, String> = Ok(frames);
        Some(FrameHead::Complete { op, error: None }.frame(&Carried::of(&said)))
    }
}

fn method(of: &'static [Method], name: &str) -> Method {
    let named = of.iter().find(|method| method.name.ends_with(name));
    *named.expect("the interface has the method")
}

/// What `guest` paints where its replay stands, which ends it: every screen of an app; of the root
/// the surfaces it draws itself, as none of the instances it spawned is there to answer it.
pub fn painted(
    replay: &mut Replay,
    root: bool,
    instances: &mut Instances,
) -> Result<ScreenPaintings, String> {
    let of_an_app = method(of_an_app::METHODS, "#paintings");
    let asks = match root {
        true => method(of_the_root::METHODS, "#paintings"),
        false => of_an_app,
    };
    let start = FrameHead::Start {
        op: ASKED,
        parent: None,
        method: asks.id,
        kind: OpKind::Awaited,
    };
    let mut frames = vec![start.frame(&Carried::default())];
    for _ in 0..ROUNDS {
        for frame in replay.ask(std::mem::take(&mut frames))? {
            if let (FrameHead::Complete { op: ASKED, error }, painted) =
                FrameHead::split(&frame).map_err(|why| why.to_string())?
            {
                if let Some(error) = error {
                    return Err(format!("it did not say what it paints: {error:?}"));
                }
                let painted: Vec<u8> =
                    be_wasm_ops::decode(painted).ok_or("what it paints cannot be read")?;
                return match painted.is_empty() {
                    true => Ok(ScreenPaintings::default()),
                    false => ScreenPaintings::decode(&painted),
                };
            }
            let Some((instance, handed)) = instances.sent(&frame) else {
                continue;
            };
            let asked = handed
                .0
                .iter()
                .filter_map(|frame| match FrameHead::of(frame) {
                    Ok(FrameHead::Start { op, method, .. }) if method == of_an_app.id => {
                        let head = FrameHead::Complete { op, error: None };
                        let nothing = ScreenPaintings::default().encode();
                        Some(head.frame(&Carried::of(&nothing)))
                    }
                    _ => None,
                });
            let answers: Vec<Vec<u8>> = asked.collect();
            if !answers.is_empty() {
                frames.extend(instances.says(instance, Frames(answers)));
            }
        }
    }
    Err("it did not say what it paints".to_owned())
}
