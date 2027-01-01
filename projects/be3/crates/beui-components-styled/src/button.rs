use crate::Action;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use beui_view::types::Overflow;
use beui_view::types::icons::{Glyph, ICON_CHEVRON_DOWN};

use crate::context_menu::MenuFace;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::material::{Material, Pane, unavailable};
use crate::place::{FIELD_INSET, Place, Placed, TOOL_GAP, WINDOW_RADIUS};
use crate::progress::{INLINE_PROGRESS_WIDTH, Progress};
use crate::text::{Icon, Text, TextColor, TextSize, Weight, use_icon_size, use_text_room};
use crate::theme::use_tap_room;
use crate::tokens::{CornerSet, Length, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ButtonHandle, MenuItem, Opens, PopupHandle};

use crate::picture::Picture;
use crate::popover::{PANEL_MAX_WIDTH, PopupFace};
use beui_view::primitives::Layers;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Align2;
use beui_view::types::Image;
use beui_view::types::TextAlign;
use beui_view::types::{Align, Direction, Justify};

mod split;

use split::{ArrowFace, MainFace, SplitFrame};

/// The dot of a marked button.
const DOT: Size = Size::Custom(8.0);
const GLYPH_SPACING: Space = Space::Sm;
/// Beside the label of a filled button in a bar, whose sides show.
const FILLED_IN_BAR: Space = Space::Lg;
const MIN_HIT: Size = Size::Custom(24.0);
/// How long along a phone's bar of tools one of them is: a bar holds as many as any other.
const TOOL_PIECE: Size = Size::Custom(Size::Toolbar.px() + TOOL_GAP.px());

/// How far within a piece of a phone's bar its focus ring starts. A piece is narrower than the bar's
/// round end is wide, so further out the ring's own, tighter curve would cross that of the end.
const CLEAR_OF_ROUND_END: f32 = 3.0;

/// How a button measures at each place.
impl Place {
    pub(crate) fn padding(self, icon_only: bool) -> Padding {
        let (horizontal, vertical) = match (self, icon_only) {
            (Place::Row, true) => (Space::Xs2, Space::Xs2),
            (Place::Title | Place::PageTitle | Place::Slab(_), true) => (Space::Xs2, Space::None),
            (Place::Title, false) => (Space::Sm, Space::None),
            (Place::Row, false) => (Space::Sm, Space::Xs2),
            (Place::Bar(_), true) => (Space::Xs, Space::Xs),
            (Place::Bar(_) | Place::PageTitle | Place::Slab(_), false) => (Space::Md, Space::None),
            (_, true) => (Space::Md, Space::Md),
            (_, false) => (Space::Xl, Space::Md),
        };
        Padding::symmetric(horizontal, vertical)
    }

    /// `row` is how high the controls of the line are there (`Placed::row`).
    pub(crate) fn width(self, icon_only: bool, row: Size) -> Length {
        match (self, icon_only) {
            (Place::Slab(Direction::Vertical), _) => Length::AtLeast(row),
            (_, false) => Length::INTRINSIC,
            (Place::Slab(Direction::Horizontal), true) => Length::AtLeast(TOOL_PIECE),
            (Place::Bar(Direction::Horizontal), true) => Length::AtLeast(Size::Toolbar),
            (Place::Row, true) => Length::AtLeast(MIN_HIT),
            (_, true) => Length::AtLeast(row),
        }
    }

    pub(crate) fn height(self, icon_only: bool, row: Size) -> Length {
        match (self, icon_only) {
            (Place::Slab(Direction::Vertical), _) => Length::AtLeast(TOOL_PIECE),
            (Place::Bar(Direction::Vertical), true) => Length::AtLeast(Size::Toolbar),
            (Place::Row, _) => Length::AtLeast(MIN_HIT),
            _ => Length::AtLeast(row),
        }
    }

    pub(crate) fn align(self) -> Align2 {
        match self {
            Place::Bar(_) | Place::Title | Place::PageTitle | Place::Slab(_) | Place::Field => {
                Align2::CENTER
            }
            _ => Align2::STRETCH,
        }
    }

    pub(crate) fn radius(self) -> Radius {
        match self {
            Place::Title | Place::PageTitle | Place::Slab(_) => Radius::None,
            Place::Field => Radius::Row,
            _ => Radius::Control,
        }
    }

    pub(crate) fn text(self, icon_only: bool) -> TextSize {
        match (self, icon_only) {
            (Place::Row | Place::Title, true) => TextSize::Small,
            (Place::Row | Place::Title, false) => TextSize::Detail,
            _ => TextSize::Body,
        }
    }

    /// Around each half of a button beside its arrow: the label's sides, the arrow's sides, and
    /// above and below both.
    fn split_padding(self) -> (Space, Space, Space) {
        match self {
            Place::Row | Place::Title => (Space::Xs, Space::Xs2, Space::None),
            Place::Page | Place::Line | Place::Field => (Space::Lg, Space::Xs, Space::Sm),
            Place::Bar(_) | Place::PageTitle | Place::Slab(_) => {
                (Space::Sm, Space::Xs2, Space::None)
            }
        }
    }

    /// A ring in a piece may be at any end of the bar, so it is as round as one there.
    pub fn ring_radius(self) -> Radius {
        match self {
            Place::Title => WINDOW_RADIUS,
            Place::PageTitle | Place::Slab(_) => Radius::Full,
            _ => self.radius(),
        }
    }

    pub fn ring_offset(self) -> Stroke {
        match self {
            Place::Row => Stroke::Hairline,
            // Inside its piece of the bar.
            Place::Title => Stroke::Custom(-Stroke::Focus.px()),
            Place::PageTitle | Place::Slab(_) => {
                Stroke::Custom(-Stroke::Focus.px() - CLEAR_OF_ROUND_END)
            }
            _ => Stroke::Focus,
        }
    }
}

/// How high a row of a title bar is, and a button in it, whose piece of the row it fills.
pub fn title_row() -> Memo<Size> {
    use_tap_room(Size::Row)
}

/// How high a phone's bar is, and what is in it.
pub fn slab_row() -> Memo<Size> {
    use_text_room(Size::Touch)
}

/// What pressing a button means, which decides how it looks with the [`Place`] it is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonRole {
    /// What its place is for: at most one there.
    Primary,
    #[default]
    Secondary,
    /// Takes something away for good.
    Destructive,
}

impl ButtonRole {
    pub(crate) fn fill(
        self,
        place: Place,
        disabled: bool,
        hovered: bool,
        active: bool,
    ) -> ColorRole {
        if disabled {
            return match self {
                ButtonRole::Primary => ColorRole::AccentSoft,
                ButtonRole::Destructive => ColorRole::DangerSoft,
                ButtonRole::Secondary if place.plain() => ColorRole::None,
                ButtonRole::Secondary => ColorRole::Control,
            };
        }
        match (self, hovered, active) {
            (ButtonRole::Primary, _, true) => ColorRole::State(StateShade::AccentFillActive),
            (ButtonRole::Primary, true, false) => ColorRole::State(StateShade::AccentFillHover),
            (ButtonRole::Primary, false, false) => ColorRole::AccentFill,
            (ButtonRole::Destructive, _, true) => ColorRole::State(StateShade::DangerFillActive),
            (ButtonRole::Destructive, true, false) => ColorRole::State(StateShade::DangerFillHover),
            (ButtonRole::Destructive, false, false) => ColorRole::DangerFill,
            (ButtonRole::Secondary, _, true) => ColorRole::State(StateShade::Pressed),
            (ButtonRole::Secondary, true, false) => ColorRole::State(StateShade::Hover),
            (ButtonRole::Secondary, false, false) => match place.plain() {
                true => ColorRole::None,
                false => ColorRole::Control,
            },
        }
    }

    /// Whether it is drawn as a button at `place` with nothing pointing at it.
    pub(crate) fn filled(self, place: Place) -> bool {
        self != ButtonRole::Secondary || !place.plain()
    }

    pub(crate) fn label(self) -> TextColor {
        match self {
            ButtonRole::Primary => TextColor::OnAccent,
            ButtonRole::Destructive => TextColor::OnDanger,
            ButtonRole::Secondary => TextColor::Default,
        }
    }
}

/// A button, plain in a bar, a row or beside a field, which are full of them, and filled on its
/// own ([`Place`]). It may open a `menu` or, given children, a popover of them. One with an
/// `on_click` too shows an arrow beside its action that opens them, called `menu_label`; an
/// `icon_only` one has no room for it, and opens them as a context menu opens. Whether such a
/// button is `icon_only` does not change.
#[component]
pub fn Button(
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = ButtonRole::Secondary)] role: Prop<ButtonRole>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] busy: Prop<bool>,
    #[prop(default = false)] wide: Prop<bool>,
    /// As on `unstyled::Button`: takes the focus when it becomes true, and gives it up
    /// when it becomes false while the button holds it.
    #[prop(default = false)]
    focus_request: Prop<bool>,
    #[prop(default = true)] tab_stop: Prop<bool>,
    #[prop(default = false)] submit: bool,
    /// Shows the button held down while true, and says it is pressed, for a state owned
    /// elsewhere (a window chip for the focused window); a click only calls `on_click`. A
    /// button that flips its own state is a `ToggleButton`.
    toggled: Option<Prop<bool>>,
    /// A state read out after the name ("Not running"), as on `unstyled::Button`.
    #[prop(default = String::new())]
    status: Prop<String>,
    /// A picture in place of the glyph.
    #[prop(default = None)]
    image: Prop<Option<Image>>,
    /// Anything else in place of the glyph.
    leading: Option<Child>,
    /// Mutes the label, for a button standing in for something not there yet.
    #[prop(default = false)]
    placeholder: Prop<bool>,
    /// The widest label it shows, for one that changes as it is looked at: it keeps that width,
    /// so nothing beside it moves.
    widest: Option<Prop<String>>,
    action: Option<Action>,
    menu: Children<MenuItem>,
    #[prop(default = String::from("More options"))] menu_label: Prop<String>,
    #[prop(children)] popover: Option<RenderFn<PopupHandle, NodeId>>,
    #[prop(default = PANEL_MAX_WIDTH)] popover_width: Prop<Size>,
    /// Whether the menu or popover is open.
    #[prop(default = false)]
    open: Binding<bool>,
    on_click: Callback<()>,
    on_focus_change: Callback<bool>,
) -> NodeId {
    let place = Placed::here();
    let role = role.memo();
    let label = unstyled::action_label(action.as_ref(), label);
    let marked = action
        .as_ref()
        .map_or(Prop::Static(false), unstyled::Action::marked);
    let busy = busy.memo();
    let disabled = create_memo(move || disabled.get() || busy.get());
    let toggled = toggled.map(|toggled| create_memo(move || toggled.get()));
    let icon_only = icon_only.memo();
    let wide = wide.memo();
    let tab_stop = tab_stop.memo();
    let pressed = toggled.map_or(Prop::Static(false), IntoProp::into_prop);
    let opens = match (menu.is_empty(), &popover) {
        (true, None) => None,
        (false, None) => Some(Opens::Menu),
        (true, Some(_)) => Some(Opens::Popover),
        (false, Some(_)) => panic!("a `Button` opens a menu or a popover, not both"),
    };
    let acts = opens.is_some() && (action.is_some() || !on_click.is_empty());
    let split = acts && !icon_only.get_untracked();
    if acts {
        create_effect(move || {
            debug_assert_eq!(
                icon_only.get(),
                !split,
                "a `Button` with an action and an arrow is `icon_only` or not for good"
            );
        });
    }
    let arrow = match opens {
        Some(Opens::Menu) => Prop::dynamic(move || {
            (!icon_only.get() && role.get().filled(place.get())).then_some(ICON_CHEVRON_DOWN)
        }),
        _ => Prop::Static(None),
    };
    let named = label.clone();
    let button = Build::new(move || {
        view! {
            <unstyled::Button
                label
                description
                glyph
                icon_only={icon_only}
                action
                disabled={disabled}
                focus_request
                tab_stop={tab_stop}
                submit
                toggled={toggled.map(IntoProp::into_prop)}
                status
                opens={opens.filter(|_| !split)}
                on_click={on_click}
                on_focus_change={on_focus_change}
            >|handle: ButtonHandle| {
                match split {
                    true => view! {
                        <MainFace
                            handle
                            role
                            place
                            pressed
                            busy
                            wide
                            image
                            placeholder
                            widest
                            leading
                        />
                    },
                    false => view! {
                        <ButtonFace
                            handle
                            role={role}
                            trailing_glyph=arrow
                            image
                            pressed
                            busy={busy}
                            wide={wide}
                            placeholder
                            widest
                            leading
                            marked
                        />
                    },
                }
            }</unstyled::Button>
        }
    });
    let group = named.clone();
    let opening = move |trigger: Build<NodeId>| match opens {
        None => trigger.call(),
        Some(Opens::Menu) => view! {
            <unstyled::Menu items=menu open>||
                <List spacing=Space::None>
                    {trigger.call()}
                    <unstyled::MenuPopup>|popup: PopupHandle|
                        <MenuFace popup />
                    </unstyled::MenuPopup>
                </List>
            </unstyled::Menu>
        },
        Some(Opens::Popover) => {
            let content = popover.expect("a button opening a popover has one");
            let max_width = create_memo(move || Some(popover_width.get()));
            view! {
                <unstyled::Popover label=named disabled={disabled} open>||
                    <List spacing=Space::None>
                        {trigger.call()}
                        <unstyled::PopoverPopup>|popup: PopupHandle|
                            <PopupFace popup max_width={max_width}>||
                                <unstyled::PopoverContent>
                                    {content.call(popup)}
                                </unstyled::PopoverContent>
                            </PopupFace>
                        </unstyled::PopoverPopup>
                    </List>
                </unstyled::Popover>
            }
        }
    };
    if !split {
        return opening(button);
    }
    let arrow = Build::new(move || {
        view! {
            <unstyled::Button
                opens
                label={menu_label}
                icon_only=true
                disabled={disabled}
                tab_stop={tab_stop}
            >|handle: ButtonHandle|
                <ArrowFace handle role place />
            </unstyled::Button>
        }
    });
    view! {
        <SplitFrame
            label=group
            role
            place
            disabled
            wide
            main={button.call()}
            arrow={opening(arrow)}
        />
    }
}

#[component]
pub fn ButtonFace(
    handle: ButtonHandle,
    #[prop(default = ButtonRole::Secondary)] role: Prop<ButtonRole>,
    #[prop(default = None)] trailing_glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] image: Prop<Option<Image>>,
    #[prop(default = false)] pressed: Prop<bool>,
    #[prop(default = false)] busy: Prop<bool>,
    #[prop(default = false)] wide: Prop<bool>,
    #[prop(default = false)] placeholder: Prop<bool>,
    widest: Option<Prop<String>>,
    leading: Option<Child>,
    /// Shows a dot at the corner of its glyph.
    #[prop(default = false)]
    marked: Prop<bool>,
) -> NodeId {
    let ButtonHandle {
        hovered,
        held,
        focused,
        disabled,
        icon_only,
        tooltip,
        ..
    } = handle;
    let place = Placed::here();
    let role = role.memo();
    let pressed = pressed.memo();
    let held = create_memo(move || held.get() || pressed.get());
    let fill = create_memo(move || match place.get().in_pieces() {
        true => ColorRole::None,
        false => role
            .get()
            .fill(place.get(), disabled.get(), hovered.get(), held.get()),
    });
    let material = Prop::dynamic(move || match place.get().in_pieces() {
        true => piece_material(role.get(), disabled.get(), hovered.get(), held.get()),
        false => Material::None,
    });
    let justify = create_memo(move || match wide.get() || icon_only.get() {
        true => Justify::Center,
        false => Justify::Start,
    });
    let padding = create_memo(move || match (place.get(), icon_only.get()) {
        (place @ Place::Bar(_), false) if role.get().filled(place) => {
            Padding::symmetric(FILLED_IN_BAR, Space::None)
        }
        (place, icon_only) => place.padding(icon_only),
    });
    let row = place.row();
    let width = create_memo(move || place.get().width(icon_only.get(), row.get()));
    let height = create_memo(move || place.get().height(icon_only.get(), row.get()));
    let content = view! {
        <ButtonContent
            handle
            role
            text={move || place.get().text(icon_only.get())}
            trailing_glyph
            image
            busy
            justify={justify}
            placeholder
            widest
            leading
            marked
        />
    };
    let face = view! {
        <Face place material fill hovered focused width height padding>{content}</Face>
    };
    view! {
        <Tooltip label={tooltip}>
            {match place {
                Placed::Fixed(Place::Field) => view! {
                    <Frame padding=FIELD_INSET>{face}</Frame>
                },
                _ => face,
            }}
        </Tooltip>
    }
}

/// What the piece of a bar that a button is, is made of.
pub(crate) fn piece_material(
    role: ButtonRole,
    disabled: bool,
    hovered: bool,
    held: bool,
) -> Material {
    match (held, role, hovered) {
        // One that is chosen says so while nothing can be done with it.
        (true, ..) => Material::Active,
        _ if disabled => Material::None,
        (_, ButtonRole::Primary, _) => Material::Active,
        (_, ButtonRole::Destructive, _) => Material::Danger,
        (false, ButtonRole::Secondary, true) => Material::Chrome,
        (false, ButtonRole::Secondary, false) => Material::None,
    }
}

/// The box a button's content is in: rounded and filled with `fill`, the focus ring around it, or
/// in a bar of pieces one of them, of `material`, which the bar clips to its corners.
#[component]
pub(crate) fn Face(
    place: Placed,
    material: Prop<Material>,
    fill: Memo<ColorRole>,
    #[prop(default = None)] border: Prop<Option<Border>>,
    hovered: ReadSignal<bool>,
    focused: ReadSignal<bool>,
    width: Memo<Length>,
    height: Memo<Length>,
    padding: Memo<Padding>,
    children: Child,
) -> NodeId {
    let (ring_radius, ring_offset) = (
        place.look(Place::ring_radius),
        place.look(Place::ring_offset),
    );
    if place.never_pieces() {
        return view! {
            <FocusRing focused radius={ring_radius} offset={ring_offset}>
                <Frame
                    fill
                    border
                    radius={place.look(Place::radius)}
                    width
                    height
                    align={place.look(Place::align)}
                    padding
                >
                    {children}
                </Frame>
            </FocusRing>
        };
    }
    let pane = view! {
        <Pane
            material
            fill
            border
            hovered
            width
            height
            align={place.look(Place::align)}
            padding
            radius={place.look(Place::radius)}
            corners=CornerSet::ALL
        >
            {children}
        </Pane>
    };
    view! {
        <FocusRing focused radius={ring_radius} offset={ring_offset}>{pane}</FocusRing>
    }
}

/// What a button holds: its picture, label and arrow.
#[component]
fn ButtonContent(
    handle: ButtonHandle,
    role: Memo<ButtonRole>,
    text: Prop<TextSize>,
    #[prop(default = None)] trailing_glyph: Prop<Option<Glyph>>,
    image: Prop<Option<Image>>,
    busy: Prop<bool>,
    #[prop(default = Justify::Start)] justify: Prop<Justify>,
    placeholder: Prop<bool>,
    widest: Option<Prop<String>>,
    leading: Option<Child>,
    #[prop(default = false)] marked: Prop<bool>,
) -> NodeId {
    let ButtonHandle {
        disabled,
        label,
        glyph,
        icon_only,
        ..
    } = handle;
    // What a piece of a bar is for shows in the piece, not in its text.
    let place = Placed::here();
    let (label_color, strength) = unavailable(disabled, move || {
        match (placeholder.get(), place.get().in_pieces()) {
            (true, _) => TextColor::Muted,
            (false, true) => TextColor::Default,
            (false, false) => role.get().label(),
        }
    });
    // The Copy handles the closures below share.
    let image = image.memo();
    let trailing_glyph = trailing_glyph.memo();
    let pictured = create_memo(move || image.with(Option::is_some));
    let has_leading = leading.is_some();
    let widest = widest.map(|widest| create_memo(move || widest.get()));
    let text = text.memo();
    let justify = justify.memo();
    let picture = use_icon_size(text);
    let dot = use_text_room(DOT);
    view! {
        <Frame opacity={strength}>
            <List direction=Direction::Horizontal align=Align::Center justify spacing=GLYPH_SPACING>
                <Show value={busy}>
                    <Progress width=INLINE_PROGRESS_WIDTH />
                </Show>
                {leading}
                <Show value={pictured}>
                    <Frame width={picture} height={picture}>
                        <Picture image />
                    </Frame>
                </Show>
                <Show
                    value={move || !has_leading && !pictured.get() && glyph.with(Option::is_some)}
                >
                    <Layers>
                        <Text size={text} color={label_color} align=TextAlign::Center>
                            <Icon glyph={glyph} />
                        </Text>
                        <Show value={marked}>
                            <Frame align={Align2::new(Align::End, Align::Start)}>
                                <Frame
                                    width={dot}
                                    height={dot}
                                    fill=ColorRole::Accent
                                    radius=Radius::Full
                                />
                            </Frame>
                        </Show>
                    </Layers>
                </Show>
                <Show value={move || !icon_only.get()}>
                    <ListItem shrink=1.0>
                        <ButtonLabel size={text} color={label_color} label={label} justify widest />
                    </ListItem>
                </Show>
                <Show value={move || trailing_glyph.with(Option::is_some)}>
                    <Text size={text} color={label_color} align=TextAlign::Center>
                        <Icon glyph={trailing_glyph} />
                    </Text>
                </Show>
            </List>
        </Frame>
    }
}

/// A button's label, in a column as wide as `widest` where one is given.
#[component]
fn ButtonLabel(
    size: Memo<TextSize>,
    color: Memo<TextColor>,
    label: Memo<String>,
    justify: Memo<Justify>,
    widest: Option<Memo<String>>,
) -> NodeId {
    let centered = widest.is_some();
    // Cut short, it starts where a whole one does.
    let align = create_memo(move || match centered || justify.get() == Justify::Center {
        true => TextAlign::Center,
        false => TextAlign::Start,
    });
    let shown = view! {
        <Text size={size} weight=Weight::Medium color={color} align overflow=Overflow::Ellipsis>
            {label}
        </Text>
    };
    let Some(widest) = widest else {
        return shown;
    };
    view! {
        <List spacing=Space::None>
            <Frame height={Size::Custom(0.0)} opacity=0.0 inert=true>
                <Text size={size} weight=Weight::Medium>{widest}</Text>
            </Frame>
            {shown}
        </List>
    }
}
