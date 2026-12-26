use accesskit::Role;

use crate as unstyled;
use crate::button::ButtonHandle;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

pub struct DisclosureTriggerHandle {
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub open: Binding<bool>,
}

#[derive(Clone, Copy)]
struct DisclosureRoot {
    open: Binding<bool>,
}

impl DisclosureRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `Disclosure`"))
    }
}

/// Content its header shows and hides: the caller places a [`DisclosureTrigger`] and a
/// [`DisclosureContent`].
#[component]
pub fn Disclosure(
    #[prop(default = ComponentRef::new())] api: ComponentRef<DisclosureApi>,
    open: Binding<bool>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let state = DisclosureRoot { open };
    api.fill(DisclosureApi(state));
    provide_context(state);
    content.call()
}

/// The header a press or the keyboard opens and closes the [`Disclosure`] it is placed in with.
#[component]
pub fn DisclosureTrigger(
    #[prop(children)] face: Render<DisclosureTriggerHandle, NodeId>,
) -> NodeId {
    let DisclosureRoot { open } = DisclosureRoot::of("DisclosureTrigger");
    view! {
        <unstyled::Button
            role=Role::DisclosureTriangle
            expanded={open}
            on_click={move || {
                open.update(|open| *open = !*open);
            }}
        >|handle: ButtonHandle| {
            face.call(DisclosureTriggerHandle {
                hovered: handle.hovered,
                active: handle.active,
                focused: handle.focused,
                open,
            })
        }</unstyled::Button>
    }
}

/// What the [`Disclosure`] it is placed in shows while open, and keeps while closed.
#[component]
pub fn DisclosureContent(children: NodeId) -> DynamicSegment<ListItem> {
    let DisclosureRoot { open } = DisclosureRoot::of("DisclosureContent");
    view! {
        <KeepAlive>
            <Show value={open}>
                <Kept>{children}</Kept>
            </Show>
        </KeepAlive>
    }
}

#[derive(Clone, Copy)]
pub struct DisclosureApi(DisclosureRoot);

impl DisclosureApi {
    pub fn open(&self) -> bool {
        self.0.open.get()
    }
}
