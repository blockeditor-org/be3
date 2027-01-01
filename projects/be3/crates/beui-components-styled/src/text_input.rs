use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::place::{AtPlace, Place};
use beui_view::primitives::Interactive;
use beui_view::types::icons::Glyph;

use crate::browser;
use crate::context_menu::TextMenuParts;
use crate::text_area::{FieldText, text_area_geometry};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{InputKind, TextAreaGeometry, TextInputHandle, TextRowHandle};
use beui_view::reactive::NodeId;
use beui_view::types::icons::{ICON_COPY, ICON_X};

use crate::list::List;
use crate::material::unavailable;
use crate::tokens::{Length, Padding, Size, Space, Stroke};
use beui_view::reactive::*;

use crate::button::Button;
use crate::state_shade::StateShade;
use crate::text::{Icon, Text, TextColor, TextSize, provide_on_fill, use_text_room};
use beui_view::types::TextAlign;
use beui_view::types::{Align, Align2, Direction};

const PADDING_HORIZONTAL: Space = Space::Md;

#[component]
pub fn TextInput(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::TextInputApi>,

    value: Binding<String>,
    #[prop(default = String::new())] placeholder: Prop<String>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = true)] keyboard_on_focus: bool,
    #[prop(default = InputKind::Text)] kind: Prop<InputKind>,
    #[prop(default = String::new())] name: Prop<String>,
    #[prop(default = String::new())] autocomplete: Prop<String>,
    #[prop(default = false)] plain: Prop<bool>,
    #[prop(default = false)] select_on_focus: Prop<bool>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] clearable: Prop<bool>,
    #[prop(default = false)] copyable: Prop<bool>,
    /// About how many lines it shows at most, several for a message: it grows with what is written,
    /// which from there on scrolls in it. Enter still calls `on_submit`; with Shift it starts a line.
    #[prop(default = 1)]
    lines: usize,
    /// Buttons in the field, before its text and after it.
    leading: Option<Build<NodeId>>,
    trailing: Option<Build<NodeId>>,
    on_submit: Callback<String>,
    on_focus_change: Callback<bool>,
    /// An image pasted into the field, which it takes only when this is given.
    on_image_paste: Callback<beui_view::types::PickedFile>,
) -> NodeId {
    let plain = plain.memo();
    let glyph = glyph.memo();
    let clearable = clearable.memo();
    let copyable = copyable.memo();
    let (named, off) = (label.clone(), disabled.clone());
    let copy_label = create_memo(move || match named.with(String::is_empty) {
        true => "Copy".to_owned(),
        false => format!("Copy {}", named.get()),
    });
    let several = lines > 1;
    let (scale, room) = (use_text_scale(), use_text_room(Size::Control));
    let line = create_memo(move || TextSize::Body.line(scale.get(), true).unwrap_or_default());
    let geometry = match several {
        // One line of it is as high as any other field.
        true => text_area_geometry(
            TextSize::Body,
            create_memo(move || {
                let above = (room.get().px() - line.get()).max(0.0) / 2.0;
                Padding::symmetric(PADDING_HORIZONTAL, Space::Custom(above))
            }),
        ),
        false => field_geometry(),
    };
    let grows_to = several
        .then(|| Prop::dynamic(move || room.get().px() + (lines - 1) as f32 * line.get()));
    view! {
        <unstyled::TextInput
            api
            value
            placeholder
            disabled
            focused
            keyboard_on_focus
            kind
            name
            autocomplete
            select_on_focus
            label
            geometry
            grows_to
            text={move |row: TextRowHandle| view! {
                <FieldText row disabled={off.clone()} />
            }}
            on_submit={on_submit}
            on_focus_change={on_focus_change}
            on_image_paste={on_image_paste}
        >|handle|
            <FieldFace handle>
                <TextInputFrame
                    handle
                    plain={plain}
                    glyph={glyph}
                    clearable={clearable}
                    copyable={copyable}
                    copy_label={copy_label}
                    several
                    leading
                    trailing
                />
            </FieldFace>
        </unstyled::TextInput>
    }
}

#[component]
pub(crate) fn TextInputFrame(
    handle: TextInputHandle,
    plain: Memo<bool>,
    glyph: Memo<Option<Glyph>>,
    clearable: Memo<bool>,
    copyable: Memo<bool>,
    copy_label: Memo<String>,
    /// Whether it grows with its lines.
    #[prop(default = false)]
    several: bool,
    leading: Option<Build<NodeId>>,
    trailing: Option<Build<NodeId>>,
) -> NodeId {
    let TextInputHandle {
        field,
        hovered,
        focused,
        disabled,
        empty,
        clear,
        copy,
        ..
    } = handle;
    // As its caret, it looks focused only while what is typed would go to it.
    let keyboard = use_document_keyboard();
    let focused = create_memo(move || focused.get() && keyboard.get());
    let raised = create_memo(move || !plain.get() || focused.get() || hovered.get());
    provide_on_fill(move || raised.get());
    let fill = create_memo(move || match raised.get() {
        true => field_fill(disabled.get(), focused.get(), hovered.get()),
        false => ColorRole::None,
    });
    let (_, strength) = unavailable(disabled, || TextColor::Default);
    let room = use_text_room(Size::Control);
    let height = create_memo(move || match several {
        true => Length::AtLeast(room.get()),
        false => Length::Size(room.get()),
    });
    // Its buttons stand beside the last of several lines, and a single one in the field's middle.
    let (align, field) = match several {
        true => (
            Align::End,
            view! {
                <Frame height align={Align2::new(Align::Stretch, Align::Center)}>{field}</Frame>
            },
        ),
        false => (Align::Center, field),
    };
    view! {
        <Frame
            border={move || focused.get().then_some(Border::FOCUS.offset(Stroke::Focus))}
            radius=Radius::Control
        >
            <Frame height fill={fill} radius=Radius::Control>
                <Frame opacity={strength}>
                    <List direction=Direction::Horizontal align spacing=Space::None>
                        {leading.map(|button| view! {
                            <InField>{button.call()}</InField>
                        })}
                        <Show value={move || glyph.with(Option::is_some)}>
                            <Frame padding={Padding::ZERO.left(PADDING_HORIZONTAL)}>
                                <Text color=TextColor::Muted align=TextAlign::Center>
                                    <Icon glyph={glyph} />
                                </Text>
                            </Frame>
                        </Show>
                        <ListItem grow=1.0>{field}</ListItem>
                        <Show value={move || clearable.get() && !empty.get()}>
                            <InField>||
                                <Button
                                    icon_only=true
                                    glyph=ICON_X
                                    label="Clear"
                                    on_click={clear}
                                />
                            </InField>
                        </Show>
                        <Show value={copyable}>
                            <InField>||
                                <Button
                                    icon_only=true
                                    glyph=ICON_COPY
                                    label={copy_label}
                                    on_click={copy}
                                />
                            </InField>
                        </Show>
                        {trailing.map(|button| view! {
                            <InField>{button.call()}</InField>
                        })}
                    </List>
                </Frame>
            </Frame>
        </Frame>
    }
}

/// A button in a field, whose press leaves the focus in what is typed.
#[component]
fn InField(#[prop(children)] button: Build<NodeId>) -> NodeId {
    view! {
        <Interactive capture_presses=true press_focus=false>
            <AtPlace place=Place::Field>{button.call()}</AtPlace>
        </Interactive>
    }
}

/// What a field is filled with. The focus ring is around one that is `focused`.
pub(crate) fn field_fill(disabled: bool, focused: bool, hovered: bool) -> ColorRole {
    match hovered && !focused && !disabled {
        true => ColorRole::State(StateShade::Hover),
        false => ColorRole::Control,
    }
}

/// What a field of one line lays its text out in.
pub(crate) fn field_geometry() -> Memo<TextAreaGeometry> {
    text_area_geometry(TextSize::Body, Padding::horizontal(PADDING_HORIZONTAL))
}

/// The face of a field, with the menu of its text around it, or, where the field is the
/// browser's own, the colours the browser draws its text in.
#[component]
pub(crate) fn FieldFace(handle: TextInputHandle, children: Child) -> NodeId {
    match handle.browser {
        true => view! {
            <browser::FieldColors>{children}</browser::FieldColors>
        },
        false => view! {
            <TextMenuParts grow=0.0>{children}</TextMenuParts>
        },
    }
}
