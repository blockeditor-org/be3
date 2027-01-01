//! The field something is named in where its name stands.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use beui_view::reactive::*;
use beui_view::types::{BackGesture, Key, KeyPhase};

use crate::layer_stack::on_back;
use crate::{TextAreaGeometry, TextInput, TextInputApi, TextInputHandle, TextRowHandle};

/// How a [`NameField`] was left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameEnd {
    Enter(String),
    /// The keyboard went elsewhere.
    Left(String),
    /// Escape, or back: what was typed is not wanted.
    Escaped,
}

impl NameEnd {
    /// The name typed for what is called `name`, if it is another and not empty.
    pub fn renames(self, name: &str) -> Option<String> {
        let typed = match self {
            Self::Enter(typed) | Self::Left(typed) => typed.trim().to_owned(),
            Self::Escaped => return None,
        };
        (!typed.is_empty() && typed != name).then_some(typed)
    }
}

/// A field for the name of what is called `name`, in the place of that name. It opens focused, with
/// everything selected unless it begins with what was typed already (`select`), and tells `on_end` once how it was left; the caller then takes it away.
#[component]
pub fn NameField(
    #[prop(default = ComponentRef::new())] api: ComponentRef<TextInputApi>,
    name: String,
    #[prop(default = String::from("Name"))] label: Prop<String>,
    #[prop(default = true)] select: bool,
    geometry: Prop<TextAreaGeometry>,
    text: RenderFn<TextRowHandle, NodeId>,
    on_focus: Callback<()>,
    on_end: Callback<NameEnd>,
    #[prop(children)] face: Render<TextInputHandle, NodeId>,
) -> NodeId {
    let typed = Rc::new(RefCell::new(name.clone()));
    let done = Rc::new(Cell::new(false));
    let once = move |end: NameEnd| {
        if !done.replace(true) {
            on_end.call(end);
        }
    };
    let field = NodeRef::new();
    let escape = once.clone();
    on_key(
        KeyAt::Node(field),
        KeyPhase::Capture,
        KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            if escaped {
                escape(NameEnd::Escaped);
            }
            escaped
        },
    );
    let back = once.clone();
    on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            back(NameEnd::Escaped);
        }
    });
    let keyboard = use_document_keyboard();
    let held = Cell::new(keyboard.get_untracked());
    let (away, left) = (once.clone(), typed.clone());
    create_effect(move || {
        let now = keyboard.get();
        if held.replace(now) && !now {
            away(NameEnd::Left(left.borrow().clone()));
        }
    });
    let (submit, leave, changed) = (once.clone(), once, typed.clone());
    let built = view! {
        <TextInput
            @node_ref=&field
            api
            value={Binding::new(name, move |text: String| *changed.borrow_mut() = text)}
            placeholder={String::new()}
            label
            focused=true
            select_on_focus=select
            geometry
            text
            face
            on_submit={move |text: String| submit(NameEnd::Enter(text))}
            on_focus_change={move |focused: bool| {
                match focused {
                    true => on_focus.call(()),
                    false => leave(NameEnd::Left(typed.borrow().clone())),
                }
            }}
        />
    };
    let measured = measure(field.get());
    let placed = create_memo(move || measured.with(Option::is_some));
    create_effect(move || {
        if placed.get() {
            field.get().reveal();
        }
    });
    built
}
