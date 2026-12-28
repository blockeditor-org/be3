use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::place::{AtPlace, Place};
use beui_view::primitives::Interactive;
use beui_view::types::icons::Glyph;

use crate::context_menu::TextMenuParts;
use crate::text_area::{FieldText, text_area_geometry};
use crate::theme::{field_border, use_theme};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{InputKind, TextAreaGeometry, TextInputHandle, TextRowHandle};
use beui_view::escape::beui_html::elements as html;
use beui_view::escape::{Escape, html_escape};
use beui_view::reactive::NodeId;
use beui_view::types::icons::{ICON_COPY, ICON_X};

use crate::list::List;
use crate::tokens::{Padding, Size, Space, Stroke};
use beui_view::reactive::*;

use crate::button::Button;
use crate::text::{Icon, Text, TextColor, TextSize, use_text_room};
use beui_view::types::TextAlign;
use beui_view::types::{Align, Direction};

const PADDING_HORIZONTAL: Space = Space::Md;
const CLEAR_PADDING: Space = Space::Sm;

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
    on_submit: Callback<String>,
    on_focus_change: Callback<bool>,
    /// An image pasted into the field, which it takes only when this is given.
    on_image_paste: Callback<beui_view::types::PickedFile>,
) -> NodeId {
    let plain = plain.memo();
    let glyph = glyph.memo();
    let clearable = clearable.memo();
    let copyable = copyable.memo();
    let named = label.clone();
    let copy_label = create_memo(move || match named.with(String::is_empty) {
        true => "Copy".to_owned(),
        false => format!("Copy {}", named.get()),
    });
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
            geometry={field_geometry()}
            text={|row: TextRowHandle| view! {
                <FieldText row />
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
    let border = create_memo(move || {
        raised
            .get()
            .then(|| Border::new(field_border(disabled.get(), focused.get(), hovered.get())))
    });
    let fill = create_memo(move || match (raised.get(), disabled.get()) {
        (false, _) => ColorRole::None,
        (true, true) => ColorRole::Surface,
        (true, false) => ColorRole::Control,
    });
    view! {
        <Frame
            border={move || focused.get().then_some(Border::FOCUS.offset(Stroke::Focus))}
            radius=Radius::Md
        >
            <Frame
                height={use_text_room(Size::Control)}
                fill={fill}
                border={border}
                radius=Radius::Md
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <Show value={move || glyph.with(Option::is_some)}>
                        <Frame padding={Padding::ZERO.left(PADDING_HORIZONTAL)}>
                            <Text color=TextColor::Muted align=TextAlign::Center>
                                <Icon glyph={glyph} />
                            </Text>
                        </Frame>
                    </Show>
                    <ListItem grow=1.0>{field}</ListItem>
                    <Show value={move || clearable.get() && !empty.get()}>
                        <Frame padding={Padding::horizontal(CLEAR_PADDING)}>
                            <Interactive capture_presses=true press_focus=false>
                                <AtPlace place=Place::Line>||
                                    <Button
                                        icon_only=true
                                        glyph=ICON_X
                                        label="Clear"
                                        on_click={clear}
                                    />
                                </AtPlace>
                            </Interactive>
                        </Frame>
                    </Show>
                    <Show value={copyable}>
                        <Frame padding={Padding::horizontal(CLEAR_PADDING)}>
                            <Interactive capture_presses=true press_focus=false>
                                <AtPlace place=Place::Line>||
                                    <Button
                                        icon_only=true
                                        glyph=ICON_COPY
                                        label={copy_label}
                                        on_click={copy}
                                    />
                                </AtPlace>
                            </Interactive>
                        </Frame>
                    </Show>
                </List>
            </Frame>
        </Frame>
    }
}

/// What a field of one line lays its text out in.
pub(crate) fn field_geometry() -> Memo<TextAreaGeometry> {
    text_area_geometry(TextSize::Base, Padding::horizontal(PADDING_HORIZONTAL))
}

/// The face of a field, with the menu of its text around it, or, where the field is the
/// browser's own, the colours the browser draws its text in.
#[component]
pub(crate) fn FieldFace(handle: TextInputHandle, children: Child) -> NodeId {
    match handle.browser {
        true => view! {
            <BrowserFieldColors>{children}</BrowserFieldColors>
        },
        false => view! {
            <TextMenuParts grow=0.0>{children}</TextMenuParts>
        },
    }
}

#[component]
fn BrowserFieldColors(children: Child) -> NodeId {
    let theme = use_theme();
    html_escape(move |escape| {
        escape.style("display", "grid".to_owned());
        escape.style(
            "grid-template",
            "minmax(0, 1fr) / minmax(0, 1fr)".to_owned(),
        );
        for (property, color) in [
            ("color", theme.text),
            ("caret-color", theme.accent),
            ("--beui-placeholder", theme.text_muted),
            ("--beui-selection", theme.accent_soft),
        ] {
            escape.style(
                property,
                Prop::dynamic(move || Some(Escape::color(color.get()))),
            );
        }
        let child = escape.embed(children);
        view! {
            <html::Div>{child}</html::Div>
        }
    })
}
