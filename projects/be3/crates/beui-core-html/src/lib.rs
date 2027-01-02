mod aria;
pub mod automate;
pub mod back;
pub mod canvas;
pub mod colors;
pub mod css;
pub mod document;
pub mod dom;
pub mod drags;
pub mod drawing;
pub mod files;
pub mod focus;
pub mod fonts;
pub mod frame;
pub mod ime;
pub mod insets;
pub mod interactive;
pub mod jump;
pub mod keys;
pub mod measure;
pub mod node;
pub mod nodes;
pub mod overlay;
pub mod page;
pub mod paste;
pub mod portal;
mod raise;
pub mod replica;
pub mod rows;
pub mod run;
pub mod scroll;
pub mod text;
pub mod text_block;
pub mod tree;
pub mod typing;

pub use beui_html;
pub use node::{NodeId, NodeRef};

fn global_signal<T: 'static>(value: T) -> beui_reactive::Signal<T> {
    let owned = beui_reactive::OwnedSignal::new(value);
    let handle = owned.handle();
    std::mem::forget(owned);
    handle
}

fn global_trigger() -> beui_reactive::Trigger {
    let owned = beui_reactive::OwnedTrigger::new();
    let handle = owned.handle();
    std::mem::forget(owned);
    handle
}
