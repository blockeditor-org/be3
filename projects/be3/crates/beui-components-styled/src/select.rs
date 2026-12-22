use crate::frame::{Border, ColorRole, Frame, Radius};
use beui_view::types::Overflow;

use crate::form::in_form;
use crate::list::List;
use crate::scroll::Scroll;
use crate::sheet::AnchoredSheet;
use crate::text::{Icon, Text, TextColor};
use crate::text_area::FieldText;
use crate::text_input::{FieldFace, field_geometry};
use crate::theme::field_border;
use crate::tokens::{Length, Padding, Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ChoiceOption, PopupContent, SelectOptionHandle, SelectTriggerHandle, TextInputHandle, TextRow,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::TextAlign;
use beui_view::types::icons::ICON_CHEVRON_DOWN;
use beui_view::types::{Align, Direction, Extent};
use beui_view::types::{Placement, Pos2, Rect};

const TRIGGER_MAX_WIDTH: f32 = 220.0;
const POPUP_WIDTH: Size = Size::Custom(220.0);
const POPUP_PADDING: Space = Space::Sm;
const OPTIONS_MAX_HEIGHT: Size = Size::Custom(240.0);
const HEIGHT: Size = Size::Field;
const PADDING_HORIZONTAL: Space = Space::Md;
const OPTION_PADDING_VERTICAL: Space = Space::Sm;
const ARROW_SPACING: Space = Space::Xs;

fn default_width() -> Length {
    match in_form() {
        true => Length::FILL,
        false => Length::Extent(Extent::at_most(TRIGGER_MAX_WIDTH)),
    }
}

#[component]
pub fn Select<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::SelectApi<T>>,

    options: Children<ChoiceOption<T>>,
    selected: Binding<Option<T>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] placeholder: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = default_width())] width: Prop<Length>,
    #[prop(default = String::new())] name: Prop<String>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Binding<Option<Pos2>>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
) -> NodeId
where
    T: Clone + PartialEq + 'static,
{
    let options = options.into_run();
    let placeholder = create_memo(move || placeholder.get());
    view! {
        <unstyled::Select
            api
            options
            selected
            disabled
            label
            name
            open
            at
            placement
            bounds
            search_placeholder="Search"
            search_content={|handle| view! {
                <SearchField handle />
            }}
            search_geometry={field_geometry()}
            search_text={|row: TextRow| view! {
                <FieldText row />
            }}
            scroll={|rows: NodeId| view! {
                <Scroll fit=true>{rows}</Scroll>
            }}
            list_height={OPTIONS_MAX_HEIGHT.px()}
            spacing={POPUP_PADDING.px()}
            trigger={move |handle| view! {
                <SelectTrigger handle placeholder={placeholder} width={width} />
            }}
            option={|handle| view! {
                <SelectOption handle />
            }}
            popup={|handle: PopupContent| view! {
                <SelectPopup handle />
            }}
        />
    }
}

#[component]
fn SelectTrigger(
    handle: SelectTriggerHandle,
    placeholder: Memo<String>,
    width: Prop<Length>,
) -> NodeId {
    let SelectTriggerHandle {
        label,
        hovered,
        focused,
        disabled,
        ..
    } = handle;
    let empty = create_memo(move || label.with(Option::is_none));
    let label_text = create_memo(move || {
        label.get().unwrap_or_else(|| match placeholder.get() {
            placeholder if placeholder.is_empty() => "Select...".to_owned(),
            placeholder => placeholder,
        })
    });
    let border = create_memo(move || {
        Some(Border::new(field_border(
            disabled.get(),
            focused.get(),
            hovered.get(),
        )))
    });
    let fill = create_memo(move || match disabled.get() {
        true => ColorRole::Surface,
        false => ColorRole::Control,
    });
    let text_color = create_memo(move || match disabled.get() || empty.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    let arrow_color = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    view! {
        <Frame width={width} focus={focused} focus_offset=Stroke::Focus radius=Radius::Md>
            <Frame
                height=HEIGHT
                fill={fill}
                border={border}
                radius=Radius::Md
                padding={Padding::horizontal(PADDING_HORIZONTAL)}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=ARROW_SPACING>
                    <ListItem grow=1.0>
                        <Text color={text_color} align=TextAlign::Start overflow=Overflow::Ellipsis>
                            {label_text}
                        </Text>
                    </ListItem>
                    <Text color={arrow_color} align=TextAlign::Center>
                        <Icon glyph=ICON_CHEVRON_DOWN />
                    </Text>
                </List>
            </Frame>
        </Frame>
    }
}

#[component]
fn SearchField(handle: TextInputHandle) -> NodeId {
    let TextInputHandle {
        field,
        hovered,
        focused,
        ..
    } = handle;
    let border = create_memo(move || {
        Some(Border::new(field_border(
            false,
            focused.get(),
            hovered.get(),
        )))
    });
    view! {
        <FieldFace handle>
            <Frame height=HEIGHT fill=ColorRole::Surface border={border} radius=Radius::Md>
                {field}
            </Frame>
        </FieldFace>
    }
}

#[component]
fn SelectOption<T>(handle: SelectOptionHandle<T>) -> NodeId
where
    T: 'static,
{
    let SelectOptionHandle {
        label,
        highlighted,
        hovered,
        ..
    } = handle;
    let fill_color = create_memo(move || option_background(highlighted.get(), hovered.get()));
    view! {
        <Frame
            fill={fill_color}
            radius=Radius::Md
            padding={Padding::symmetric(PADDING_HORIZONTAL, OPTION_PADDING_VERTICAL)}
        >
            <Text overflow=Overflow::Ellipsis align=TextAlign::Start>{label}</Text>
        </Frame>
    }
}

/// The options in a panel at least `POPUP_WIDTH` wide, and as wide as the trigger where that is
/// wider, or in a sheet.
#[component]
fn SelectPopup(handle: PopupContent) -> NodeId {
    let PopupContent { popup, content } = handle;
    if popup.sheet {
        return view! {
            <AnchoredSheet popup padding=POPUP_PADDING content />
        };
    }
    let width = popup.width(POPUP_WIDTH.px());
    view! {
        <Frame
            @test_id="select.list"
            width={move || Length::Size(Size::Custom(width.get()))}
            fill=ColorRole::Surface
            border={Border::DEFAULT}
            radius=Radius::Md
            padding=POPUP_PADDING
        >
            {content.call()}
        </Frame>
    }
}

fn option_background(highlighted: bool, hovered: bool) -> ColorRole {
    match (highlighted, hovered) {
        (true, _) => ColorRole::AccentSoft,
        (false, true) => ColorRole::Surface,
        (false, false) => ColorRole::None,
    }
}
