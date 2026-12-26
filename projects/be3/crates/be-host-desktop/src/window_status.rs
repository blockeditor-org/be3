use be_sdk_api::{Picture, WindowEdge, WindowRequests};

use crate::known_window::KnownWindow;
use beui::Vec2;

use crate::naming::{program_name, window_name};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowStatus {
    pub name: String,
    pub title: String,
    pub icon: Option<Picture>,
    pub group: String,
    pub raised: u64,
    pub rung: u64,
    pub minimized: u64,
    pub fullscreen: bool,
    /// Its program stopped answering.
    pub unresponsive: bool,
    pub notice: Option<String>,
    pub menu: Option<(u64, Vec2)>,
    pub grab: Option<(u64, Option<WindowEdge>)>,
    pub size: Vec2,
    pub asks: WindowRequests,
}

impl WindowStatus {
    pub fn of(window: &KnownWindow, parent: Option<&KnownWindow>) -> Self {
        let group = match window.program_id.trim() {
            "" => parent.map(|parent| parent.program_id.clone()),
            _ => None,
        }
        .unwrap_or_else(|| window.program_id.clone());
        Self {
            name: program_name(window, parent),
            title: window_name(window, parent),
            icon: window.icon.clone(),
            group,
            raised: window.raised,
            rung: window.rung,
            minimized: window.minimized,
            fullscreen: window.fullscreen.is_some(),
            unresponsive: !window.responding,
            notice: window.note.clone(),
            menu: window.menu,
            grab: window.grab,
            size: window.size,
            asks: window.asks.clone(),
        }
    }

    pub fn intrinsic(&self) -> Option<Vec2> {
        (self.size.x >= 1.0 && self.size.y >= 1.0).then_some(self.size)
    }
}
