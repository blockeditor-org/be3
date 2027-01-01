use be_host_recorder::Replay;
use be_sdk_api::debug::paintings as of_an_app;
use be_wasm_ops::{Carried, FrameHead, Method, OpId, OpKind};
use be_wasm_root_api::paintings::{self as of_the_root, WholeWindow};
use be_wasm_schema::Decode;
use beui_paint_format::ScreenPaintings;

/// The op a guest is asked by, which no host came to.
const ASKED: OpId = 1 << 62;

fn named(of: &'static [Method], name: &str) -> Method {
    let named = of.iter().find(|method| method.name.ends_with(name));
    *named.expect("the interface has the method")
}

/// What an app paints where its replay stands, which ends it.
pub fn painted(app: &mut Replay) -> Result<ScreenPaintings, String> {
    let painted: Vec<u8> = asked(app, named(of_an_app::METHODS, "#paintings"))?;
    match painted.is_empty() {
        true => Ok(ScreenPaintings::default()),
        false => ScreenPaintings::decode(&painted),
    }
}

/// What the root says its window is where its replay stands, which ends it.
pub fn window(root: &mut Replay) -> Result<WholeWindow, String> {
    let window: Option<WholeWindow> = asked(root, named(of_the_root::METHODS, "#window"))?;
    window.ok_or_else(|| "the root had drawn no frame".to_owned())
}

/// What a guest answers `asks`, a call without arguments, at once.
fn asked<T: for<'any> Decode<'any>>(guest: &mut Replay, asks: Method) -> Result<T, String> {
    let start = FrameHead::Start {
        op: ASKED,
        parent: None,
        method: asks.id,
        kind: OpKind::Awaited,
    };
    for frame in guest.ask(vec![start.frame(&Carried::of(&()))])? {
        if let (FrameHead::Complete { op: ASKED, error }, answer) =
            FrameHead::split(&frame).map_err(|why| why.to_string())?
        {
            return match error {
                Some(error) => Err(format!("it did not answer {}: {error:?}", asks.name)),
                None => be_wasm_ops::decode(answer)
                    .ok_or_else(|| format!("what it answers {} cannot be read", asks.name)),
            };
        }
    }
    Err(format!("it did not answer {}", asks.name))
}
