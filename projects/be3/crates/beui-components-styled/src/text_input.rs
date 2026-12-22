use crate::frame::{Border, ColorRole, Frame, Radius};
use beui_view::types::icons::Glyph;

use crate::context_menu::TextMenuParts;
use crate::text_area::text_area_geometry;
use crate::theme::{field_border, use_theme};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{InputKind, TextInputHandle, TextInputStyle};
use beui_view::reactive::NodeId;
use beui_view::types::icons::{ICON_COPY, ICON_X};

use crate::list::List;
use crate::tokens::{Padding, Size, Space, Stroke};
use beui_view::reactive::*;

use crate::button::{Button, ButtonSize};
use crate::text::{Icon, Text, TextColor, TextSize};
use beui_view::types::TextAlign;
use beui_view::types::{Align, Direction};

const HEIGHT: Size = Size::Field;
const MULTILINE_HEIGHT: Size = Size::Custom(104.0);
const PADDING_VERTICAL: Space = Space::Md;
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
    #[prop(default = false)] multiline: bool,
    on_submit: Callback<String>,
    on_focus_change: Callback<bool>,
    /// An image pasted into the field, which it takes only when this is given.
    on_image_paste: Callback<beui_view::types::PickedFile>,
) -> NodeId {
    let mut style = text_input_style();
    if multiline {
        style.padding_vertical = Prop::Static(PADDING_VERTICAL.px());
    }
    let plain = create_memo(move || plain.get());
    let glyph = create_memo(move || glyph.get());
    let clearable = create_memo(move || clearable.get());
    let copyable = create_memo(move || copyable.get());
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
            multiline
            style={style}
            on_submit={on_submit}
            on_focus_change={on_focus_change}
            on_image_paste={on_image_paste}
        >|handle|
            <TextInputFrame
                handle
                plain={plain}
                glyph={glyph}
                clearable={clearable}
                copyable={copyable}
                copy_label={copy_label}
                multiline
            />
        </unstyled::TextInput>
    }
}

#[component]
fn TextInputFrame(
    handle: TextInputHandle,
    plain: Memo<bool>,
    glyph: Memo<Option<Glyph>>,
    clearable: Memo<bool>,
    copyable: Memo<bool>,
    copy_label: Memo<String>,
    multiline: bool,
) -> NodeId {
    let TextInputHandle {
        field,
        hovered,
        focused,
        disabled,
        empty,
        clear,
        copy,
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
                height={match multiline {
                    true => MULTILINE_HEIGHT,
                    false => HEIGHT,
                }}
                fill={fill}
                border={border}
                radius=Radius::Md
            >
                <List
                    direction=Direction::Horizontal
                    align={match multiline {
                        true => Align::Stretch,
                        false => Align::Center,
                    }}
                    spacing=Space::None
                >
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
                            <Button
                                icon_only=true
                                glyph=ICON_X
                                label="Clear"
                                size=ButtonSize::Small
                                press_focus=false
                                capture_presses=true
                                on_click={clear}
                            />
                        </Frame>
                    </Show>
                    <Show value={copyable}>
                        <Frame padding={Padding::horizontal(CLEAR_PADDING)}>
                            <Button
                                icon_only=true
                                glyph=ICON_COPY
                                label={copy_label}
                                size=ButtonSize::Small
                                press_focus=false
                                capture_presses=true
                                on_click={copy}
                            />
                        </Frame>
                    </Show>
                </List>
            </Frame>
        </Frame>
    }
}

pub fn text_input_style() -> TextInputStyle {
    let theme = use_theme();
    TextInputStyle {
        font_size: Prop::Static(TextSize::Base.px()),
        color: theme.text.into_prop(),
        placeholder_color: theme.text_muted.into_prop(),
        selection_color: theme.accent_soft.into_prop(),
        caret_color: theme.accent.into_prop(),
        padding_horizontal: Prop::Static(PADDING_HORIZONTAL.px()),
        padding_vertical: Prop::Static(0.0),
        prose: Prop::Static(None),
        geometry: Prop::Static(text_area_geometry()),
        menu: Some(RenderFn::new(|(field, grow): (NodeId, f32)| {
            view! {
                <TextMenuParts field grow />
            }
        })),
    }
}
