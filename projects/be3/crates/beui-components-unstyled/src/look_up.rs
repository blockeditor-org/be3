//! Looking a selected word up in a dictionary, from the menu of a text: the dictionary whoever
//! shows the texts provides, and what the menu asked of it.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use be_lib_ui_types::Definitions;

use crate::menu_popup::{MenuRoot, OpenedFrom, Origin};
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::{Rect, Vec2};

type Answer = Pin<Box<dyn Future<Output = Result<Definitions, String>>>>;

#[derive(Clone)]
struct Dictionary(Rc<dyn Fn(String) -> Answer>);

/// Has every text built under here offer "Look Up" for a selected word, which `look_up` answers
/// from an English dictionary, or with why it can't.
pub fn provide_dictionary<F>(look_up: impl Fn(String) -> F + 'static)
where
    F: Future<Output = Result<Definitions, String>> + 'static,
{
    provide_context(Dictionary(Rc::new(move |text| Box::pin(look_up(text)))));
}

/// What was last looked up from the menu of one text, which its face shows while it is `open`.
/// Found through context by what is built in the menu.
#[derive(Clone, Copy)]
pub struct LookUp {
    dictionary: Stored<Option<Dictionary>>,
    open: Signal<bool>,
    text: Signal<String>,
    rect: Signal<Option<Rect>>,
}

impl LookUp {
    /// The most bytes of a selection that is looked up: more is no word, nor a few that are one.
    pub const LONGEST: usize = 60;

    /// For the menu of a text, provided to what is built in it.
    pub fn provide() -> Self {
        let look_up = Self {
            dictionary: store(use_context::<Dictionary>()),
            open: create_signal(false),
            text: create_signal(String::new()),
            rect: create_signal(None),
        };
        provide_context(look_up);
        look_up
    }

    pub fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a text's menu"))
    }

    /// Whether there is a dictionary to look anything up in.
    pub fn available(self) -> bool {
        self.dictionary.with(Option::is_some)
    }

    /// Whether `selected` may be looked up: some of one line, and no longer than a word may be.
    pub fn offers(self, selected: &str) -> bool {
        self.available()
            && selected.len() <= Self::LONGEST
            && selected.contains(char::is_alphanumeric)
            && !selected.contains(['\n', '\r'])
    }

    /// Looks `selected` up, which lies at `rect` of the window, where that is known.
    pub fn ask(self, selected: &str, rect: Option<Rect>) {
        batch(|| {
            self.text.set(selected.trim().to_owned());
            self.rect.set(rect);
            self.open.set(true);
        });
    }

    pub fn open(self) -> Signal<bool> {
        self.open
    }

    /// What was looked up.
    pub fn text(self) -> ReadSignal<String> {
        self.text.read_only()
    }

    /// Where its face opens, among what the menu builds: at the selection, which it follows, or
    /// else where the menu was opened.
    pub fn anchor(self) -> Memo<OverlayAnchor> {
        let menu = MenuRoot::of("LookUp");
        let node = menu.anchor;
        let pressed = move || match &menu.origin {
            Origin::Over(from) => match from.get_untracked() {
                OpenedFrom::Press(point) => Some(Rect::from_min_size(point, Vec2::ZERO)),
                _ => None,
            },
            Origin::Trigger(_) => None,
        };
        create_memo(move || {
            self.open.track();
            match self.rect.get().or_else(&pressed) {
                Some(rect) => OverlayAnchor::Pinned { node, rect },
                None => OverlayAnchor::Node(node),
            }
        })
    }

    /// What the dictionary says of `text`.
    pub fn definitions(self) -> AsyncMemo<Definitions> {
        create_async_memo(move || {
            let text = self.text.get();
            let asked = self
                .dictionary
                .with(|dictionary| dictionary.as_ref().map(|Dictionary(look_up)| look_up(text)));
            async move {
                let asked = asked.expect("nothing is looked up without a dictionary");
                asked.await.map_err(Pending::Failed)
            }
        })
    }
}
