use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::browser;

#[derive(Clone, Copy)]
struct FormRoot {
    submit: Callback<()>,
}

pub(crate) fn form_submit() -> Option<Callback<()>> {
    use_context::<FormRoot>().map(|form| form.submit)
}

/// On the HTML core, `content` with a hidden input that posts `value` under `name`
/// to the `Form` around it, and nothing while `value` is `None` (an unchecked box) or
/// the field is `disabled`, as HTML posts no disabled control; natively, or without a
/// `name`, just `content`. For a field beui draws itself, which has no `<input>` of its
/// own to post. With a `name` the wrapper is the field's node on HTML, so a test id or
/// node ref given to the field lands on it.
#[component]
pub(crate) fn Posted(
    name: Prop<String>,
    value: Memo<Option<String>>,
    disabled: Memo<bool>,
    content: NodeId,
) -> NodeId {
    match &name {
        Prop::Static(name) if name.is_empty() => content,
        _ => view! {
            <browser::Post name value disabled>{content}</browser::Post>
        },
    }
}

/// On the HTML core a `<form method="post" novalidate>` with the `hidden` inputs,
/// so a server-rendered page posts before wasm loads, and `on_submit` once it
/// runs. Natively it is no node: Enter in a field inside it and its submit buttons
/// call `on_submit`; without one, Enter is left to what is around the form (a dialog's
/// confirm).
#[component]
pub fn Form(
    #[prop(default = String::new())] action: Prop<String>,
    #[prop(default = Vec::new())] hidden: Vec<(&'static str, String)>,
    on_submit: Callback<()>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    if !on_submit.is_empty() {
        provide_context(FormRoot { submit: on_submit });
    }
    let content = content.call();
    view! {
        <browser::Form action hidden on_submit>{content}</browser::Form>
    }
}
