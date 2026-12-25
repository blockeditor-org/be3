use std::convert::Infallible;

use crate::{Command, GameHelper, GameScreen};
use bindings::tabletop::game::host;

/// The game's side of the boundary, `tabletop:game` (wit/game.wit), which tabletop-host answers.
#[doc(hidden)]
pub mod bindings {
    be_wasm_canonical_bindgen::guest!(path: "wit", world: "game");
}

pub(crate) fn next() -> Command {
    be_wasm_schema::decode(&host::next()).expect("the host encodes the commands it sends")
}

pub(crate) fn present(screen: &GameScreen) {
    host::present(&be_wasm_schema::encode(screen).expect("a screen is always encodable"));
}

pub fn play(game: fn(GameHelper<'_>) -> Result<Infallible, GameScreen>) {
    let screen = match game(GameHelper::hosted()) {
        Ok(never) => match never {},
        Err(screen) => screen,
    };
    loop {
        if let Command::Show(_) = next() {
            present(&screen);
        }
    }
}

#[macro_export]
macro_rules! game {
    ($name:expr, $play:path) => {
        const _: () = {
            struct Exports;

            impl $crate::guest::bindings::exports::tabletop::game::program::Guest for Exports {
                fn name() -> String {
                    $name.to_owned()
                }

                fn play() {
                    $crate::guest::play($play);
                }
            }

    $crate::guest::bindings::export!(Exports with_types_in $crate::guest::bindings);
        };
    };
}
