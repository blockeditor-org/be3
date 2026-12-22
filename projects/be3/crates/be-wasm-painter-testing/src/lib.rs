//! A guest that draws one surface as an app draws its screens, on its host's device. Asked
//! once, it fills `SURFACE` with `COLOR` and presents it; asked again, it lets it go, so a root's tests see
//! what its host keeps of it. It echoes each ask.

use be_sdk_root::OwnSurface;
use be_wasm_guest_abi::{Flow, Guest, Waker};

/// Its id and its entry point, as its manifest names them.
pub const APP_ID: &str = "be3.painter";
pub const ENTRY: &str = "painter.wasm";

/// The surface it presents, its size in pixels, and what fills it.
pub const SURFACE: u32 = 7;
pub const SIZE: (u32, u32) = (40, 30);
pub const COLOR: [u8; 4] = [0, 128, 255, 255];

pub enum Painter {
    Unpainted,
    Shown(OwnSurface),
    LetGo,
}

impl Guest for Painter {
    fn start(_waker: Waker, _outbound: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self::Unpainted)
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _woken: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        for asked in inbound {
            match self {
                Self::Unpainted => {
                    let surface = OwnSurface::new(SURFACE, SIZE);
                    surface.fill(COLOR.map(|channel| f64::from(channel) / 255.0))?;
                    *self = Self::Shown(surface);
                }
                Self::Shown(_) => *self = Self::LetGo,
                Self::LetGo => {}
            }
            outbound.push(asked);
        }
        Ok(Flow::Running)
    }
}

#[cfg(feature = "module")]
be_wasm_guest_abi::guest!(Painter);
