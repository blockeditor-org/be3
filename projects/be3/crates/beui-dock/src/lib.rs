mod controls;
mod declare;
mod docking;
mod documents;
mod link;
pub mod styled;

pub use beui_dock_state::*;
pub use controls::{
    BarAutoHide, BarDrawn, DockBarControl, DockBarDriver, DockMenus, DockOpenings, DockPageTops,
    DockPaneControl, DockTabControl, DockTabDriver, DockTabMenu, DockTabOpening, DockTabPageTop,
    bar_menu, dock_menu, dock_menu_items, dock_opening, dock_page_top, dock_shows_through,
    provide_dock_shows_through, use_dock_bar, use_dock_pane, use_dock_tab,
};
pub use declare::{
    DockBar, DockClosedTab, DockDialog, DockEntry, DockGroup, DockId, DockKey, DockLiftedTab,
    DockNode, DockPane, DockSplit, DockTab, DockWindow,
};
pub use docking::{
    AnyDockingLayout, DockChrome, Docking, DockingLayout, DockingSnapshot, OwnedDockingLayout,
    provide_dock_chrome,
};
pub use documents::{
    DockDocument, DockDocumentBody, DockDocumentTabs, DockDocuments, DockOpened, DockSlot,
};
pub use link::{
    DockBarMove, DockBodies, DockDeclaration, DockDeclaredBar, DockDeclaredClosed,
    DockDeclaredDialog, DockDeclaredGroup, DockDeclaredHost, DockDeclaredLifted, DockDeclaredTab,
    DockDragStage, DockHostEvent, DockHostLink, DockHostSlot, DockHosted, DockHostedArea, DockJoin,
    DockKeeper, DockKept, DockPathPlace, DockRequest, DockSnap, DockWindowPlace, use_dock_join,
};
