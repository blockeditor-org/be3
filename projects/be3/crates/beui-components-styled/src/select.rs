use crate::frame::{Border, ColorRole, Frame, Radius};
use beui_view::types::Overflow;

use crate::choice::{MARK_BOX, RadioMark};
use crate::form::in_form;
use crate::list::List;
use crate::material::PanelFace;
use crate::place::Placed;
use crate::scroll::Scroll;
use crate::search_list::{SearchField, highlight};
use crate::sheet::AnchoredSheet;
use crate::state_shade::StateShade;
use crate::text::{Icon, Text, TextColor, TextSize, TextStyle, provide_on_fill, use_text_room};
use crate::theme::{field_border, use_tap_height, use_theme};
use crate::tokens::{Length, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ChoiceItem, PopupHandle, SelectOptionHandle, SelectTriggerHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::TextAlign;
use beui_view::types::icons::ICON_CHEVRON_DOWN;
use beui_view::types::{Align, Align2, Direction, Extent};

const TRIGGER_MAX_WIDTH: f32 = 220.0;
const POPUP_WIDTH: Size = Size::Custom(220.0);
const POPUP_PADDING: Space = Space::Sm;
const OPTIONS_MAX_HEIGHT: Size = Size::Custom(240.0);
const PADDING_HORIZONTAL: Space = Space::Md;
const OPTION_PADDING_VERTICAL: Space = Space::Sm;
/// On both sides of the value in an upright bar.
const UPRIGHT_PADDING: Space = Space::Xs2;
const ARROW_SPACING: Space = Space::Xs;

fn default_width() -> Length {
    match in_form() {
        true => Length::FILL,
        false => Length::Extent(Extent::at_most(TRIGGER_MAX_WIDTH)),
    }
}

/// In an upright bar it is as wide as a tool, its value small over its arrow and cut short, which a
/// tooltip shows whole after its name; the list it opens is as wide as ever.
#[component]
pub fn Select<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::SelectApi<T>>,

    options: Children<ChoiceItem<T>>,
    selected: Binding<Option<T>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] placeholder: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = default_width())] width: Prop<Length>,
    #[prop(default = String::new())] name: Prop<String>,
) -> NodeId
where
    T: Clone + PartialEq + 'static,
{
    let placeholder = placeholder.memo();
    let align = upright_or(Placed::here(), Align::Center, Align::Stretch);
    view! {
        <unstyled::Select api options selected disabled label name>
            <List spacing=Space::None align>
                <unstyled::SelectTrigger>|handle: SelectTriggerHandle|
                    <TriggerFace handle placeholder width />
                </unstyled::SelectTrigger>
                <unstyled::SelectPopup>|popup: PopupHandle|
                    <SelectPanel popup />
                </unstyled::SelectPopup>
            </List>
        </unstyled::Select>
    }
}

fn upright_or<T: Clone + 'static>(place: Placed, upright: T, otherwise: T) -> Prop<T> {
    place.look(move |place| match place.upright() {
        true => upright.clone(),
        false => otherwise.clone(),
    })
}

#[component]
fn TriggerFace(
    handle: SelectTriggerHandle,
    placeholder: Memo<String>,
    width: Prop<Length>,
) -> NodeId {
    let SelectTriggerHandle {
        title,
        label,
        hovered,
        focused,
        disabled,
        ..
    } = handle;
    provide_on_fill(|| true);
    let empty = create_memo(move || label.with(Option::is_none));
    let label_text = create_memo(move || {
        label.get().unwrap_or_else(|| match placeholder.get() {
            placeholder if placeholder.is_empty() => "Select...".to_owned(),
            placeholder => placeholder,
        })
    });
    let whole = create_memo(move || match title.get() {
        title if title.is_empty() => label_text.get(),
        title => format!("{title}: {}", label_text.get()),
    });
    let theme = use_theme();
    let border = create_memo(move || {
        Some(Border::new(field_border(
            &theme,
            disabled.get(),
            focused.get(),
            hovered.get(),
        )))
    });
    let fill = create_memo(move || match disabled.get() {
        true => ColorRole::State(StateShade::Unavailable),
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
    let place = Placed::here();
    let height = use_text_room(Size::Control);
    let width = match place.never_upright() {
        true => width,
        false => {
            let width = width.memo();
            Prop::dynamic(move || match place.get().upright() {
                true => Length::Size(height.get()),
                false => width.get(),
            })
        }
    };
    let direction = upright_or(place, Direction::Vertical, Direction::Horizontal);
    let spacing = upright_or(place, Space::None, ARROW_SPACING);
    let padding = upright_or(
        place,
        Padding::horizontal(UPRIGHT_PADDING),
        Padding::horizontal(PADDING_HORIZONTAL),
    );
    let inner = upright_or(
        place,
        Align2::new(Align::Stretch, Align::Center),
        Align2::STRETCH,
    );
    let style = upright_or(
        place,
        TextStyle::new().size(TextSize::Small),
        TextStyle::new(),
    );
    let text_align = upright_or(place, Some(TextAlign::Center), Some(TextAlign::Start));
    // As wide as the field over its arrow too, which cuts it short.
    let across = upright_or(place, Some(Align::Stretch), None);
    let grow = upright_or(place, 0.0, 1.0);
    let field = view! {
        <Frame width={width} focus={focused} focus_offset=Stroke::Focus radius=Radius::Control>
            <Frame height align={inner} fill={fill} border={border} radius=Radius::Control padding>
                <List direction align=Align::Center spacing>
                    <ListItem grow align={across}>
                        <Text
                            style
                            color={text_color}
                            align={text_align}
                            overflow=Overflow::Ellipsis
                        >
                            {label_text}
                        </Text>
                    </ListItem>
                    <Text color={arrow_color} align=TextAlign::Center>
                        <Icon glyph=ICON_CHEVRON_DOWN />
                    </Text>
                </List>
            </Frame>
        </Frame>
    };
    if place.never_upright() {
        return field;
    }
    view! {
        <Tooltip label={whole} disabled={move || !place.get().upright()}>{field}</Tooltip>
    }
}

#[component]
fn SelectOption(key: u64) -> NodeId {
    view! {
        <unstyled::SelectOption key>|option: SelectOptionHandle| {
            let SelectOptionHandle { label, highlighted, chosen } = option;
            view! {
                <Frame
                    fill={move || highlight(highlighted.get())}
                    radius=Radius::Row
                    height={use_tap_height()}
                    align={Align2::new(Align::Stretch, Align::Center)}
                    padding={Padding::symmetric(PADDING_HORIZONTAL, OPTION_PADDING_VERTICAL)}
                >
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=PADDING_HORIZONTAL
                    >
                        <ListItem grow=1.0>
                            <Text overflow=Overflow::Ellipsis align=TextAlign::Start>{label}</Text>
                        </ListItem>
                        // As tall as the one chosen.
                        <Show
                            value={chosen}
                            fallback={|| view! {
                                <Frame height={use_text_room(MARK_BOX)} />
                            }}
                        >
                            <RadioMark checked=true />
                        </Show>
                    </List>
                </Frame>
            }
        }</unstyled::SelectOption>
    }
}

#[component]
fn SelectList(popup: PopupHandle) -> NodeId {
    view! {
        <unstyled::SelectList popup>|shown: Memo<Vec<u64>>|
            <List spacing=POPUP_PADDING>
                <SearchField placeholder="Search" />
                <ListItem max={OPTIONS_MAX_HEIGHT.px()} shrink=1.0>
                    <Scroll fit=true>
                        <unstyled::SearchListOptions>
                            <List spacing=Space::None>
                                <ForEach value={shown}>|key: u64|
                                    <SelectOption key />
                                </ForEach>
                            </List>
                        </unstyled::SearchListOptions>
                    </Scroll>
                </ListItem>
            </List>
        </unstyled::SelectList>
    }
}

/// The options in a panel at least `POPUP_WIDTH` wide, and as wide as the trigger where that is
/// wider, or in a sheet.
#[component]
fn SelectPanel(popup: PopupHandle) -> NodeId {
    if popup.sheet {
        return view! {
            <AnchoredSheet
                popup
                padding=POPUP_PADDING
                content={BuildFn::new(move || view! {
                    <SelectList popup />
                })}
            />
        };
    }
    let width = popup.width(POPUP_WIDTH.px());
    view! {
        <PanelFace
            @test_id="select.list"
            width={move || Length::Size(Size::Custom(width.get()))}
            radius=Radius::Card
            padding=POPUP_PADDING
        >
            <SelectList popup />
        </PanelFace>
    }
}
