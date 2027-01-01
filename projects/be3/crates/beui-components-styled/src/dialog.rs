use crate::frame::Frame;
use crate::material::{PanelFace, provide_panel, within_panel};
use crate::place::{AtPlace, Place};
use beui_view::types::LayerLevel;
use beui_view::types::icons::ICON_X;
use beui_view::types::text::Phrase;

use crate::backdrop::Backdrop;
use crate::button::{Button, ButtonRole};
use crate::scroll::Scroll;
use crate::sheet::{Detent, ModalSheet};
use crate::text::{Text, TextColor, TextStyle};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ActionRole, DialogAction, DialogAnchor, DialogContentHandle, DialogHandle, DialogKind,
    DialogLayout, DialogSize,
};
use beui_view::primitives::{KeepAlive, Kept, Spacer};
use beui_view::reactive::NodeId;

use crate::list::List;
use crate::tokens::{Length, Padding, Size, Space};
use beui_view::reactive::*;
use beui_view::types::{Align, Direction, Extent, Justify};

const PADDING: Padding = Padding::symmetric(Space::Xl2, Space::Xl);
const SPACING: Space = Space::Lg;
pub const MARGIN: Space = Space::Lg;
const ACTION_SPACING: Space = Space::Md;
const LARGE: Size = Size::Custom(480.0);

#[component]
pub fn Dialog(
    open: Prop<bool>,
    #[prop(default = DialogKind::Dialog)] kind: DialogKind,
    #[prop(default = Phrase::new())] title: Prop<Phrase>,
    #[prop(default = DialogSize::Small)] size: DialogSize,
    #[prop(default = DialogAnchor::None)] anchor: Prop<DialogAnchor>,
    #[prop(default = String::new())] id: Prop<String>,
    #[prop(default = Vec::new())] actions: Vec<DialogAction>,
    /// Its level (`unstyled::Dialog`'s).
    #[prop(default = LayerLevel::Normal)]
    level: Prop<LayerLevel>,
    /// Whether a press on the scrim dismisses it (`unstyled::Dialog`'s).
    #[prop(default = true)]
    dismiss_on_outside_press: Prop<bool>,
    on_dismiss: Callback<()>,
    #[prop(children)] content: BuildFn<Children<ListItem>>,
) -> NodeId {
    view! {
        <DialogFrame open kind size anchor dismiss_on_outside_press level on_dismiss={on_dismiss}>
            <DialogBody
                kind
                title={title.clone()}
                id={id.clone()}
                actions={actions.clone()}
                on_dismiss={on_dismiss}
            >
                {content.call()}
            </DialogBody>
        </DialogFrame>
    }
}

/// A dialog's outer part, a `Window` presented by the dialog's kind or a sheet.
/// It builds its content each time it opens, and moves it between window and
/// sheet with a `Portal` if the presentation changes while open. Anchored and
/// centred windows both escape a window that has a layer space; a centred one
/// is still centred on its window.
#[component]
pub fn DialogFrame(
    open: Prop<bool>,
    #[prop(default = DialogKind::Dialog)] kind: DialogKind,
    #[prop(default = DialogSize::Small)] size: DialogSize,
    #[prop(default = DialogAnchor::None)] anchor: Prop<DialogAnchor>,
    /// Whether a press on the scrim dismisses it (`unstyled::Dialog`'s).
    #[prop(default = true)]
    dismiss_on_outside_press: Prop<bool>,
    /// Its level (`unstyled::Dialog`'s).
    #[prop(default = LayerLevel::Normal)]
    level: Prop<LayerLevel>,
    on_dismiss: Callback<()>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    Place::Page.provide();
    // The body is built here, not in the face that shows it, so that it can move from one to another.
    let solid = within_panel();
    provide_panel(solid);
    view! {
        <unstyled::Dialog
            open
            kind
            size
            anchor
            dismiss_on_outside_press
            level
            on_dismiss={on_dismiss}
            body={content}
        >|dialog: DialogHandle| {
            let DialogHandle { sheet, open, close, outside, pointer, room, body } = dialog;
            let (width, detent) = match size {
                DialogSize::Small => (Size::Dialog, Detent::Fit),
                DialogSize::Large => (LARGE, Detent::Full),
            };
            match sheet {
                true => view! {
                    <ModalSheet open detent room solid on_dismiss={close} on_outside={outside}>|| {
                        body.call()
                    }</ModalSheet>
                },
                false => view! {
                    <Backdrop>
                        <Frame padding=MARGIN>
                            <PanelFace
                                pointer
                                width={Length::Extent(Extent::at_most(width.px()))}
                                solid
                            >
                                {body.call()}
                            </PanelFace>
                        </Frame>
                    </Backdrop>
                },
            }
        }</unstyled::Dialog>
    }
}

/// What a dialog or an alert says as a whole, in its body: the alert's question. It describes
/// the dialog to assistive technology, which reads it out as the dialog opens.
#[component]
pub fn DialogMessage(
    text: Prop<Phrase>,
    /// What went wrong, in the colour of an error.
    #[prop(default = false)]
    failed: Prop<bool>,
) -> NodeId {
    let color = failed.map(|failed| match failed {
        true => TextColor::Danger,
        false => TextColor::Muted,
    });
    view! {
        <unstyled::DialogDescription text>|text: Memo<Phrase>|
            <Text color>{text}</Text>
        </unstyled::DialogDescription>
    }
}

/// What a dialog says and asks: its title over its content, which asks the room it has with
/// `narrower_than`, over its actions.
#[component]
pub fn DialogBody(
    #[prop(default = DialogKind::Dialog)] kind: DialogKind,
    #[prop(default = Phrase::new())] title: Prop<Phrase>,
    #[prop(default = String::new())] id: Prop<String>,
    #[prop(default = Vec::new())] actions: Vec<DialogAction>,
    #[prop(default = true)] scrolls: bool,
    on_dismiss: Callback<()>,
    #[prop(children)] content: Build<Children<ListItem>>,
) -> NodeId {
    let id = id.memo();
    let layout = use_context::<DialogLayout>();
    let narrow = create_memo(move || layout.is_some_and(|layout| layout.narrow.get()));
    let inset = create_memo(move || layout.map_or(0.0, |layout| layout.bottom_inset.get()));
    view! {
        <unstyled::DialogContent
            kind
            actions
            narrow
            on_dismiss={on_dismiss}
        >|handle: DialogContentHandle|
            <DialogBodyFace handle title id scrolls inset content />
        </unstyled::DialogContent>
    }
}

fn named(id: Memo<String>, name: &'static str) -> Memo<String> {
    create_memo(move || match id.with(String::is_empty) {
        true => String::new(),
        false => format!("{}.{name}", id.get()),
    })
}

#[component]
fn DialogBodyFace(
    handle: DialogContentHandle,
    title: Prop<Phrase>,
    id: Memo<String>,
    scrolls: bool,
    inset: Memo<f32>,
    content: Build<Children<ListItem>>,
) -> NodeId {
    let title = title.memo();
    let closable = handle.kind == DialogKind::Dialog;
    let titled = create_memo(move || !title.with(Phrase::is_empty));
    let footer = handle.footer;
    let footed = create_memo(move || !footer.with(unstyled::FooterOrder::is_empty));
    let dismiss = handle.dismiss;
    // The gaps to the title and the actions are the body's own padding, so that what scrolls in it
    // goes up to them.
    let gap = |beside: bool| if beside { SPACING } else { Space::None };
    let gaps = create_memo(move || {
        Padding::ZERO
            .top(gap(titled.get()))
            .bottom(gap(footed.get()))
    });
    let body = view! {
        <Frame padding={gaps}>
            <unstyled::Container>|_size|
                <List spacing=SPACING>{content.call()}</List>
            </unstyled::Container>
        </Frame>
    };
    let content = match scrolls {
        true => view! {
            <ListItem shrink=1.0>
                <Scroll fit=true>{body}</Scroll>
            </ListItem>
        },
        false => view! {
            <ListItem grow=1.0>{body}</ListItem>
        },
    };
    let below = create_memo(move || Padding::ZERO.bottom(Space::Custom(inset.get())));
    view! {
        <Frame padding={below} @test_id={id}>
            <Frame padding=PADDING>
                <List spacing=Space::None>
                    <Show value={titled}>
                        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                            <ListItem grow=1.0>
                                <unstyled::DialogTitle text={title}>|title: Memo<Phrase>|
                                    <Text style=TextStyle::TITLE>{title}</Text>
                                </unstyled::DialogTitle>
                            </ListItem>
                            {closable.then(|| view! {
                                <AtPlace place=Place::Row>||
                                    <Button
                                        icon_only=true
                                        glyph=ICON_X
                                        label="Close"
                                        @test_id={named(id, "close")}
                                        on_click={dismiss}
                                    />
                                </AtPlace>
                            })}
                        </List>
                    </Show>
                    {content}
                    <KeepAlive>
                        <Show value={footed}>
                            <Kept>
                                <DialogFooter handle id />
                            </Kept>
                        </Show>
                    </KeepAlive>
                </List>
            </Frame>
        </Frame>
    }
}

#[component]
fn DialogFooter(handle: DialogContentHandle, id: Memo<String>) -> NodeId {
    let footer = handle.footer;
    let narrow = handle.narrow;
    let start = create_memo(move || footer.get().start);
    let end = create_memo(move || footer.get().end);
    view! {
        <List spacing=Space::None @test_id={named(id, "actions")}>
            <Show
                value={narrow}
                fallback={move || view! {
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        justify=Justify::End
                        wrap=true
                        spacing=ACTION_SPACING
                    >
                        <ForEach value={start}>|index: usize|
                            <ActionButton handle index id />
                        </ForEach>
                        <Show value={move || !start.with(Vec::is_empty)}>
                            <Spacer />
                        </Show>
                        <ForEach value={end}>|index: usize|
                            <ActionButton handle index id />
                        </ForEach>
                    </List>
                }}
            >
                <List spacing=ACTION_SPACING>
                    <ForEach value={end}>|index: usize|
                        <ActionButton handle index id />
                    </ForEach>
                </List>
            </Show>
        </List>
    }
}

fn button_role(role: ActionRole) -> ButtonRole {
    match role {
        ActionRole::Primary => ButtonRole::Primary,
        ActionRole::Destructive => ButtonRole::Destructive,
        ActionRole::Secondary | ActionRole::Cancel => ButtonRole::Secondary,
    }
}

#[component]
fn ActionButton(handle: DialogContentHandle, index: usize, id: Memo<String>) -> NodeId {
    let action = handle.action(index);
    let focus = handle.focus;
    let focused = create_memo(move || focus.get() == Some(index));
    let run = handle.run;
    let narrow = handle.narrow;
    view! {
        <Button
            label={action.label}
            wide={narrow}
            role={button_role(action.role)}
            disabled={action.disabled}
            busy={action.busy}
            focus_request={focused}
            @test_id={named(id, action.name)}
            on_click={move || run.call(index)}
        />
    }
}
