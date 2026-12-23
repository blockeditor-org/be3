use crate::Action;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use beui_view::types::Overflow;
use beui_view::types::icons::{Glyph, ICON_CHEVRON_DOWN};

use crate::context_menu::MenuFace;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::progress::{INLINE_PROGRESS_WIDTH, Progress};
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::tokens::{Length, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ButtonHandle, MenuItem, Opens, PopupHandle};

use crate::picture::Picture;
use crate::popover::{PANEL_MAX_WIDTH, PopupFace};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Align2;
use beui_view::types::Image;
use beui_view::types::TextAlign;
use beui_view::types::{Align, Direction, Justify};

mod split;

use split::{ArrowFace, MainFace, SplitFrame};

const GLYPH_SPACING: Space = Space::Sm;
const MIN_HIT: Size = Size::Custom(24.0);

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum ButtonSize {
    Inline,
    Small,
    Compact,
    #[default]
    Regular,
    Toolbar,
}

impl ButtonSize {
    fn padding(self, icon_only: bool) -> Padding {
        let (horizontal, vertical) = match (self, icon_only) {
            (ButtonSize::Inline | ButtonSize::Small, true) => (Space::Xs2, Space::Xs2),
            (ButtonSize::Inline | ButtonSize::Small, false) => (Space::Sm, Space::Xs2),
            (ButtonSize::Compact, true) => (Space::Sm, Space::Sm),
            (ButtonSize::Compact, false) => (Space::Lg, Space::Sm),
            (ButtonSize::Regular, true) => (Space::Md, Space::Md),
            (ButtonSize::Regular, false) => (Space::Xl, Space::Md),
            (ButtonSize::Toolbar, true) => (Space::None, Space::None),
            (ButtonSize::Toolbar, false) => (Space::Md, Space::None),
        };
        Padding::symmetric(horizontal, vertical)
    }

    fn width(self, icon_only: bool) -> Length {
        match (self, icon_only) {
            (ButtonSize::Toolbar, true) => Length::Size(Size::Toolbar),
            (ButtonSize::Inline, _) => Length::INTRINSIC,
            (_, true) => Length::AtLeast(MIN_HIT),
            (_, false) => Length::INTRINSIC,
        }
    }

    fn height(self, icon_only: bool) -> Length {
        match (self, icon_only) {
            (ButtonSize::Toolbar, _) => Length::Size(Size::Toolbar),
            (ButtonSize::Inline, _) => Length::INTRINSIC,
            (_, true) => Length::AtLeast(MIN_HIT),
            (_, false) => Length::INTRINSIC,
        }
    }

    fn align(self) -> Align2 {
        match self {
            ButtonSize::Toolbar => Align2::CENTER,
            _ => Align2::STRETCH,
        }
    }

    fn radius(self) -> Radius {
        match self {
            ButtonSize::Inline | ButtonSize::Small | ButtonSize::Regular => Radius::Md,
            ButtonSize::Compact | ButtonSize::Toolbar => Radius::Tab,
        }
    }

    fn text(self) -> TextSize {
        match self {
            ButtonSize::Inline | ButtonSize::Small => TextSize::Xs,
            _ => TextSize::Base,
        }
    }

    /// Around each half of a button beside its arrow: the label's sides, the arrow's sides, and
    /// above and below both.
    fn split_padding(self) -> (Space, Space, Space) {
        match self {
            ButtonSize::Inline | ButtonSize::Small => (Space::Xs, Space::Xs2, Space::None),
            ButtonSize::Compact => (Space::Md, Space::Xs, Space::Xs),
            ButtonSize::Regular => (Space::Lg, Space::Xs, Space::Sm),
            ButtonSize::Toolbar => (Space::Sm, Space::Xs2, Space::None),
        }
    }

    fn focus_ring_offset(self) -> Stroke {
        match self {
            ButtonSize::Inline | ButtonSize::Small => Stroke::Hairline,
            _ => Stroke::Focus,
        }
    }
}

/// What pressing a button means, which decides how it looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonRole {
    /// What its place is for: at most one there.
    Primary,
    #[default]
    Secondary,
    /// Takes something away for good.
    Destructive,
    /// One of many beside what they act on, drawn as its label alone until pointed at.
    Quiet,
}

impl ButtonRole {
    pub(crate) fn fill(self, disabled: bool, hovered: bool, active: bool) -> ColorRole {
        if disabled {
            return match self {
                ButtonRole::Primary => ColorRole::AccentSoft,
                ButtonRole::Destructive => ColorRole::DangerSoft,
                ButtonRole::Secondary | ButtonRole::Quiet => ColorRole::None,
            };
        }
        match (self, hovered, active) {
            (ButtonRole::Primary, _, true) => ColorRole::State(StateShade::AccentActive),
            (ButtonRole::Primary, true, false) => ColorRole::State(StateShade::AccentHover),
            (ButtonRole::Primary, false, false) => ColorRole::Accent,
            (ButtonRole::Destructive, _, true) => ColorRole::State(StateShade::DangerFillActive),
            (ButtonRole::Destructive, true, false) => ColorRole::State(StateShade::DangerFillHover),
            (ButtonRole::Destructive, false, false) => ColorRole::DangerFill,
            (ButtonRole::Secondary, _, true) => ColorRole::State(StateShade::Pressed),
            (ButtonRole::Secondary, true, false) => ColorRole::State(StateShade::Hover),
            (ButtonRole::Secondary, false, false) => ColorRole::Surface,
            (ButtonRole::Quiet, _, true) => ColorRole::State(StateShade::Pressed),
            (ButtonRole::Quiet, true, false) => ColorRole::State(StateShade::Hover),
            (ButtonRole::Quiet, false, false) => ColorRole::None,
        }
    }

    pub fn label(self, disabled: bool) -> TextColor {
        if disabled {
            return TextColor::Muted;
        }
        match self {
            ButtonRole::Primary => TextColor::OnAccent,
            ButtonRole::Destructive => TextColor::OnDanger,
            ButtonRole::Secondary | ButtonRole::Quiet => TextColor::Default,
        }
    }
}

/// A button, which may open a `menu` or, given children, a popover of them. One with an
/// `on_click` too shows an arrow beside its action that opens them, called `menu_label`; an
/// `icon_only` one has no room for it, and opens them as a context menu opens. Whether such a
/// button is `icon_only` does not change.
#[component]
pub fn Button(
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = ButtonRole::Secondary)] role: Prop<ButtonRole>,
    #[prop(default = ButtonSize::Regular)] size: ButtonSize,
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
    let role = create_memo(move || role.get());
    let label = unstyled::action_label(action.as_ref(), label);
    let busy = create_memo(move || busy.get());
    let disabled = create_memo(move || disabled.get() || busy.get());
    let toggled = toggled.map(|toggled| create_memo(move || toggled.get()));
    let icon_only = create_memo(move || icon_only.get());
    let wide = create_memo(move || wide.get());
    let tab_stop = create_memo(move || tab_stop.get());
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
            (!icon_only.get() && role.get() != ButtonRole::Quiet).then_some(ICON_CHEVRON_DOWN)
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
                        <MainFace handle role size pressed busy wide image placeholder leading />
                    },
                    false => view! {
                        <ButtonFace
                            handle
                            role={role}
                            size
                            trailing_glyph=arrow
                            image
                            pressed
                            busy={busy}
                            wide={wide}
                            placeholder
                            leading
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
                <ArrowFace handle role size />
            </unstyled::Button>
        }
    });
    view! {
        <SplitFrame
            label=group
            role
            size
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
    #[prop(default = ButtonSize::Regular)] size: ButtonSize,
    #[prop(default = None)] trailing_glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] image: Prop<Option<Image>>,
    #[prop(default = false)] pressed: Prop<bool>,
    #[prop(default = false)] busy: Prop<bool>,
    #[prop(default = false)] wide: Prop<bool>,
    #[prop(default = false)] placeholder: Prop<bool>,
    leading: Option<Child>,
) -> NodeId {
    let ButtonHandle {
        hovered,
        active,
        focused,
        disabled,
        icon_only,
        tooltip,
        ..
    } = handle;
    let role = create_memo(move || role.get());
    let fill_color = create_memo(move || {
        let held = active.get() || pressed.get() || handle.is_open();
        role.get().fill(disabled.get(), hovered.get(), held)
    });
    let border =
        create_memo(move || (role.get() == ButtonRole::Secondary).then_some(Border::DEFAULT));
    let justify = create_memo(move || match wide.get() || icon_only.get() {
        true => Justify::Center,
        false => Justify::Start,
    });
    let padding = create_memo(move || size.padding(icon_only.get()));
    let width = create_memo(move || size.width(icon_only.get()));
    let height = create_memo(move || size.height(icon_only.get()));
    view! {
        <Tooltip label={tooltip}>
            <FocusRing focused radius={size.radius()} offset={size.focus_ring_offset()}>
                <Frame
                    fill={fill_color}
                    border={border}
                    radius={size.radius()}
                    width={width}
                    height={height}
                    align={size.align()}
                    padding={padding}
                >
                    <ButtonContent
                        handle
                        role
                        text={size.text()}
                        trailing_glyph
                        image
                        busy
                        justify={justify}
                        placeholder
                        leading
                    />
                </Frame>
            </FocusRing>
        </Tooltip>
    }
}

/// What a button holds: its picture, label and arrow.
#[component]
fn ButtonContent(
    handle: ButtonHandle,
    role: Memo<ButtonRole>,
    #[prop(default = TextSize::Base)] text: TextSize,
    #[prop(default = None)] trailing_glyph: Prop<Option<Glyph>>,
    image: Prop<Option<Image>>,
    busy: Prop<bool>,
    #[prop(default = Justify::Start)] justify: Prop<Justify>,
    placeholder: Prop<bool>,
    leading: Option<Child>,
) -> NodeId {
    let ButtonHandle {
        disabled,
        label,
        glyph,
        icon_only,
        ..
    } = handle;
    let label_color = create_memo(move || match placeholder.get() {
        true => TextColor::Muted,
        false => role.get().label(disabled.get()),
    });
    // The Copy handles the closures below share.
    let image = create_memo(move || image.get());
    let trailing_glyph = create_memo(move || trailing_glyph.get());
    let pictured = create_memo(move || image.with(Option::is_some));
    let has_leading = leading.is_some();
    let picture = Size::Custom(text.icon_px());
    view! {
        <List direction=Direction::Horizontal align=Align::Center justify spacing=GLYPH_SPACING>
            <Show value={busy}>
                <Progress width=INLINE_PROGRESS_WIDTH />
            </Show>
            {leading}
            <Show value={pictured}>
                <Frame width=picture height=picture>
                    <Picture image />
                </Frame>
            </Show>
            <Show value={move || !has_leading && !pictured.get() && glyph.with(Option::is_some)}>
                <Text size=text color={label_color} align=TextAlign::Center>
                    <Icon glyph={glyph} />
                </Text>
            </Show>
            <Show value={move || !icon_only.get()}>
                <ListItem shrink=1.0>
                    <Text
                        size=text
                        color={label_color}
                        align=TextAlign::Center
                        overflow=Overflow::Ellipsis
                    >
                        {label}
                    </Text>
                </ListItem>
            </Show>
            <Show value={move || trailing_glyph.with(Option::is_some)}>
                <Text size=text color={label_color} align=TextAlign::Center>
                    <Icon glyph={trailing_glyph} />
                </Text>
            </Show>
        </List>
    }
}
