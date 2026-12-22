use crate::card::Card;
use crate::frame::Frame;
use beui_view::types::LayerLevel;
use beui_view::types::icons::ICON_X;
use beui_view::types::text::Phrase;

use crate::backdrop::{Backdrop, Scrim};
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::scroll::{Bleed, Scroll};
use crate::sheet::{ModalSheet, SHEET_STOPS};
use crate::text::{Text, TextColor, TextStyle};
use crate::theme::POINTER_REACH;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ActionRole, DialogAction, DialogAnchor, DialogHandle, DialogKind, DialogLayout,
    DialogPanelHandle, DialogSize,
};
use beui_view::primitives::{KeepAlive, Kept, Spacer};
use beui_view::reactive::NodeId;

use crate::list::List;
use crate::tokens::{Padding, Size, Space};
use beui_view::reactive::*;
use beui_view::types::{Align, Direction, Justify};

pub(crate) const PADDING: Padding = Padding::symmetric(Space::Xl2, Space::Xl);
pub(crate) const SPACING: Space = Space::Lg;
pub const MARGIN: Space = Space::Lg;
const ACTION_SPACING: Space = Space::Md;
pub const DIALOG_WIDTH: Size = Size::Dialog;
pub const SHEET_BELOW: f32 = 400.0;

#[component]
pub fn Modal(
    open: Prop<bool>,
    #[prop(default = Scrim::Dim)] scrim: Scrim,
    #[prop(default = LayerLevel::Normal)] level: Prop<LayerLevel>,
    on_dismiss: Callback<()>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    view! {
        <unstyled::Modal open level on_dismiss={on_dismiss}>||
            <Backdrop scrim>{content.call()}</Backdrop>
        </unstyled::Modal>
    }
}

#[component]
pub fn Dialog(
    open: Prop<bool>,
    #[prop(default = DialogKind::Dialog)] kind: DialogKind,
    #[prop(default = Phrase::new())] title: Prop<Phrase>,
    #[prop(default = DIALOG_WIDTH)] width: Prop<Size>,
    #[prop(default = DialogSize::Small)] size: DialogSize,
    #[prop(default = DialogAnchor::None)] anchor: Prop<DialogAnchor>,
    #[prop(default = String::new())] id: Prop<String>,
    #[prop(default = Vec::new())] actions: Vec<DialogAction>,
    #[prop(default = true)] scrolls: bool,
    /// Whether a press on the scrim dismisses it (`unstyled::Dialog`'s).
    #[prop(default = true)]
    dismiss_on_outside_press: Prop<bool>,
    /// Its level (`unstyled::Dialog`'s).
    #[prop(default = LayerLevel::Normal)]
    level: Prop<LayerLevel>,
    on_dismiss: Callback<()>,
    #[prop(children)] content: BuildFn<Children<ListItem>>,
) -> NodeId {
    view! {
        <DialogFrame
            open
            kind
            width
            size
            anchor
            dismiss_on_outside_press
            level
            on_dismiss={on_dismiss}
        >
            <DialogBody
                kind
                title={title.clone()}
                id={id.clone()}
                actions={actions.clone()}
                scrolls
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
    #[prop(default = DIALOG_WIDTH)] width: Prop<Size>,
    #[prop(default = false)] narrow: Prop<bool>,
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
    view! {
        <unstyled::Dialog
            open
            kind
            sheet_below=SHEET_BELOW
            narrow
            size
            anchor
            beak=POINTER_REACH
            dismiss_on_outside_press
            level
            on_dismiss={on_dismiss}
            body={content}
        >|dialog: DialogHandle| {
            let DialogHandle { sheet, shown, close, outside, pointer, room, body } = dialog;
            let large = size == DialogSize::Large;
            let (rest, stops) = match large {
                true => (1.0, vec![1.0]),
                false => (SHEET_STOPS[2], SHEET_STOPS.to_vec()),
            };
            match sheet {
                true => view! {
                    <ModalSheet
                        open={shown}
                        rest
                        stops
                        fit={!large}
                        room
                        on_close={close}
                        on_outside={outside}
                    >|| {
                        body.call()
                    }</ModalSheet>
                },
                false => view! {
                    <Backdrop>
                        <Frame padding=MARGIN>
                            <Card padding=Space::None max_width={width.clone().map(Some)} pointer>
                                {body.call()}
                            </Card>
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
    #[prop(default = TextStyle::PARAGRAPH)] style: Prop<TextStyle>,
    /// Its own colour in place of the style's.
    color: Option<Prop<TextColor>>,
) -> NodeId {
    view! {
        <unstyled::DialogDescription text>|text: Memo<Phrase>|
            <Text style color={color}>{text}</Text>
        </unstyled::DialogDescription>
    }
}

#[component]
pub fn DialogBody(
    #[prop(default = DialogKind::Dialog)] kind: DialogKind,
    #[prop(default = Phrase::new())] title: Prop<Phrase>,
    #[prop(default = String::new())] id: Prop<String>,
    #[prop(default = Vec::new())] actions: Vec<DialogAction>,
    #[prop(default = true)] focuses: Prop<bool>,
    #[prop(default = true)] scrolls: bool,
    on_dismiss: Callback<()>,
    #[prop(children)] content: Build<Children<ListItem>>,
) -> NodeId {
    let id = create_memo(move || id.get());
    let layout = use_context::<DialogLayout>();
    let narrow = create_memo(move || layout.is_some_and(|layout| layout.narrow.get()));
    let inset = create_memo(move || layout.map_or(0.0, |layout| layout.bottom_inset.get()));
    view! {
        <unstyled::DialogPanel
            kind
            actions
            narrow
            focuses
            on_dismiss={on_dismiss}
        >|handle: DialogPanelHandle|
            <DialogBodyFace handle title id scrolls inset>{content.call()}</DialogBodyFace>
        </unstyled::DialogPanel>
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
    handle: DialogPanelHandle,
    title: Prop<Phrase>,
    id: Memo<String>,
    scrolls: bool,
    inset: Memo<f32>,
    children: Children<ListItem>,
) -> NodeId {
    let title = create_memo(move || title.get());
    let closable = handle.kind == DialogKind::Dialog;
    let titled = create_memo(move || !title.with(Phrase::is_empty));
    let footer = handle.footer;
    let footed = create_memo(move || !footer.with(unstyled::FooterOrder::is_empty));
    let bleed = create_memo(move || Bleed::dialog(titled.get(), footed.get()));
    let dismiss = handle.dismiss;
    let content = match scrolls {
        true => view! {
            <ListItem shrink=1.0>
                <Scroll fit=true bleed={bleed}>
                    <List spacing=SPACING>{children}</List>
                </Scroll>
            </ListItem>
        },
        false => view! {
            <ListItem grow=1.0>
                <List spacing=SPACING>{children}</List>
            </ListItem>
        },
    };
    let below = create_memo(move || Padding::ZERO.bottom(Space::Custom(inset.get())));
    view! {
        <Frame padding={below} @test_id={id}>
            <Frame padding=PADDING>
                <List spacing=SPACING>
                    <Show value={titled}>
                        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                            <ListItem grow=1.0>
                                <unstyled::DialogTitle text={title}>|title: Memo<Phrase>|
                                    <Text style=TextStyle::TITLE>{title}</Text>
                                </unstyled::DialogTitle>
                            </ListItem>
                            {closable.then(|| view! {
                                <Button
                                    icon_only=true
                                    glyph=ICON_X
                                    label="Close"
                                    variant=ButtonVariant::Ghost
                                    size=ButtonSize::Inline
                                    @test_id={named(id, "close")}
                                    on_click={dismiss}
                                />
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
fn DialogFooter(handle: DialogPanelHandle, id: Memo<String>) -> NodeId {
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

fn variant(role: ActionRole) -> ButtonVariant {
    match role {
        ActionRole::Primary => ButtonVariant::Primary,
        ActionRole::Destructive => ButtonVariant::Danger,
        ActionRole::Secondary | ActionRole::Cancel => ButtonVariant::Secondary,
    }
}

#[component]
fn ActionButton(handle: DialogPanelHandle, index: usize, id: Memo<String>) -> NodeId {
    let action = handle.action(index);
    let focus = handle.focus;
    let focused = create_memo(move || focus.get() == Some(index));
    let run = handle.run;
    let narrow = handle.narrow;
    view! {
        <Button
            label={action.label}
            wide={narrow}
            variant={variant(action.role)}
            disabled={action.disabled}
            busy={action.busy}
            focus_request={focused}
            @test_id={named(id, action.name)}
            on_click={move || run.call(index)}
        />
    }
}
