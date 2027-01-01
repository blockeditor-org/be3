use crate::unstyled as keyboard;
use crate::unstyled::{
    EMOJI_GROUPS, Face, KeyCapHandle, KeyboardHandle, Latch, Layer, Preview, Role, Slot, Value,
    composed_face, emojis_in, face,
};
use beui_components_styled::state_shade::StateShade;
use beui_components_unstyled as unstyled;
use beui_view::primitives::Layers;
use beui_view::reactive::*;
use beui_view::types::icons;
use beui_view::types::{Key, Overflow, Rect};

use beui_components_styled::List;
use beui_components_styled::border::Separator;
use beui_components_styled::button::Button;
use beui_components_styled::frame::{ColorRole, Frame, Radius};
use beui_components_styled::place::{AtPlace, Place};
use beui_components_styled::scroll::Scroll;
use beui_components_styled::text::{Icon, Text, TextColor, TextSize};
use beui_components_styled::theme::{control_border, use_theme};
use beui_components_styled::tokens::{Padding, Size, Space, Stroke};
use beui_view::types::{Align, Align2, Direction, Justify};

pub const BAR_HEIGHT: f32 = Size::Control.px();
pub const PADDING: Space = Space::Xs;
const GAP: Space = Space::Xs2;
const EMOJI_SIZE: f32 = 44.0;
// What is drawn on a key is as large as the key has room for, whatever the text around it is.
const LETTER: TextSize = TextSize::Custom(16.0);
const WORD: TextSize = TextSize::Custom(12.0);
const CORNER: TextSize = TextSize::Custom(10.0);

pub fn keys_area(keyboard: Rect) -> Rect {
    let inner = keyboard.shrink(PADDING.px());
    Rect::from_min_max(
        beui_view::types::pos2(
            inner.left(),
            inner.top() + Stroke::Hairline.px() + BAR_HEIGHT,
        ),
        inner.max,
    )
}

pub fn key_center(keyboard: Rect, layer: Layer, value: Value) -> Option<beui_view::types::Pos2> {
    let layout = crate::unstyled::layout::layout(layer);
    let at = layout.find(value)?;
    Some(layout.key_rect(keys_area(keyboard), at)?.center())
}

pub fn close_center(keyboard: Rect) -> beui_view::types::Pos2 {
    let inner = keyboard.shrink(PADDING.px());
    beui_view::types::pos2(
        inner.right() - Size::Control.px() / 2.0,
        inner.top() + Stroke::Hairline.px() + BAR_HEIGHT / 2.0,
    )
}

#[component]
pub fn SoftwareKeyboard() -> NodeId {
    view! {
        <List spacing=Space::None>
            <Separator />
            <ListItem grow=1.0>
                <Frame fill=ColorRole::Background padding=PADDING>
                    <List spacing=Space::None>
                        <ListItem length=BAR_HEIGHT>
                            <KeyboardBar />
                        </ListItem>
                        <ListItem grow=1.0>
                            <keyboard::SoftwareKeyboard
                                cap={|handle: KeyCapHandle| view! {
                                    <KeyCap handle />
                                }}
                                emoji={|keyboard: KeyboardHandle| view! {
                                    <EmojiPanel keyboard />
                                }}
                            />
                        </ListItem>
                    </List>
                </Frame>
            </ListItem>
        </List>
    }
}

#[component]
fn KeyboardBar() -> NodeId {
    view! {
        <List
            direction=Direction::Horizontal
            spacing=Space::None
            justify=Justify::End
            align=Align::Center
        >
            <AtPlace place=Place::Line>||
                <Button
                    icon_only=true
                    @test_id="keyboard.close"
                    glyph=icons::ICON_KEYBOARD_OFF
                    label="Close the keyboard"
                    on_click={close_keyboard}
                />
            </AtPlace>
        </List>
    }
}

fn key_fill(pressed: bool, latch: Latch, active: bool, faded: bool, role: Role) -> ColorRole {
    match (pressed, latch, active) {
        (true, Latch::Locked, _) => ColorRole::State(StateShade::AccentFillActive),
        (true, _, _) => ColorRole::State(StateShade::Pressed),
        _ if faded => ColorRole::None,
        (_, Latch::Locked, _) => ColorRole::AccentFill,
        (_, Latch::Latched, _) => ColorRole::AccentSoft,
        (_, _, true) => ColorRole::Picked,
        _ if role == Role::Normal => ColorRole::Control,
        _ => ColorRole::Surface,
    }
}

#[component]
fn KeyCap(handle: KeyCapHandle) -> NodeId {
    let KeyCapHandle {
        def,
        values,
        previews,
        pressed,
        latch,
        active,
        ..
    } = handle;
    let faded = create_memo(move || {
        let values = values.get();
        let previews = previews.get();
        values.iter().any(Option::is_some)
            && values
                .iter()
                .zip(previews)
                .all(|(value, preview)| value.is_none() || preview == Preview::Faded)
    });
    let fill = create_memo(move || {
        key_fill(
            pressed.with(Option::is_some),
            latch.get(),
            active.get(),
            faded.get(),
            def.role,
        )
    });
    let locked = create_memo(move || latch.get() == Latch::Locked);
    let line = control_border(&use_theme());
    let border = create_memo(move || {
        line.get().map(|line| match latch.get() {
            Latch::Latched => line.width(Stroke::Focus),
            _ => line,
        })
    });
    view! {
        <Frame padding=GAP>
            <Frame fill border radius=Radius::Inner>
                <Layers>
                    <Label handle slot=Slot::Center locked align=Align2::CENTER />
                    <Label
                        handle
                        slot=Slot::Nw
                        locked
                        align={Align2::new(Align::Start, Align::Start)}
                    />
                    <Label
                        handle
                        slot=Slot::N
                        locked
                        align={Align2::new(Align::Center, Align::Start)}
                    />
                    <Label
                        handle
                        slot=Slot::Ne
                        locked
                        align={Align2::new(Align::End, Align::Start)}
                    />
                    <Label
                        handle
                        slot=Slot::W
                        locked
                        align={Align2::new(Align::Start, Align::Center)}
                    />
                    <Label
                        handle
                        slot=Slot::E
                        locked
                        align={Align2::new(Align::End, Align::Center)}
                    />
                    <Label
                        handle
                        slot=Slot::Sw
                        locked
                        align={Align2::new(Align::Start, Align::End)}
                    />
                    <Label
                        handle
                        slot=Slot::S
                        locked
                        align={Align2::new(Align::Center, Align::End)}
                    />
                    <Label
                        handle
                        slot=Slot::Se
                        locked
                        align={Align2::new(Align::End, Align::End)}
                    />
                </Layers>
            </Frame>
        </Frame>
    }
}

#[component]
fn Label(handle: KeyCapHandle, slot: Slot, locked: Memo<bool>, align: Align2) -> NodeId {
    let KeyCapHandle {
        values,
        previews,
        pressed,
        ..
    } = handle;
    let center = slot == Slot::Center;
    let shown = create_memo(move || values.get()[slot.index()]);
    let preview = create_memo(move || previews.get()[slot.index()]);
    let label = create_memo(move || match preview.get() {
        Preview::Becomes(text) => composed_face(text),
        Preview::Same | Preview::Faded => shown.get().map(face).unwrap_or_default(),
    });
    let glyph = create_memo(move || label.with(|face: &Face| face.glyph.to_owned()));
    let text = create_memo(move || label.with(|face: &Face| face.text.clone()));
    let after = create_memo(move || label.with(|face: &Face| face.after.clone()));
    let chosen =
        create_memo(move || !center && shown.get().is_some() && pressed.get() == Some(shown.get()));
    let color = create_memo(move || match (locked.get(), chosen.get(), center) {
        _ if preview.get() == Preview::Faded => TextColor::Faint,
        (true, _, true) => TextColor::OnAccent,
        (_, true, _) => TextColor::Accent,
        (_, _, true) => TextColor::Default,
        _ => TextColor::Muted,
    });
    let size = create_memo(
        move || match (center, text.with(|text| text.chars().count() > 2)) {
            (true, false) => LETTER,
            (true, true) => WORD,
            (false, _) => CORNER,
        },
    );
    let padding = match center {
        true => Padding::ZERO,
        false => Padding::symmetric(Space::Xs, Space::Xs2),
    };
    view! {
        <Frame align padding>
            <Text size color overflow=Overflow::Ellipsis>
                {text}
                <Icon glyph={glyph} size color />
                {after}
            </Text>
        </Frame>
    }
}

#[component]
fn EmojiPanel(keyboard: KeyboardHandle) -> NodeId {
    let group = create_signal(0usize);
    let scale = pixels_per_point();
    let shown = create_memo(move || {
        let scale = scale.get();
        emojis_in(group.get())
            .into_iter()
            .filter(|emoji| drawn(emoji, scale))
            .collect::<Vec<_>>()
    });
    let groups: Vec<usize> = (0..EMOJI_GROUPS.len()).collect();
    view! {
        <List spacing=Space::None>
            <ListItem length=EMOJI_SIZE>
                <List
                    direction=Direction::Horizontal
                    spacing=Space::None
                    justify=Justify::SpaceEvenly
                >
                    <ForEach value={groups}>|index: usize| {
                        {
                            let (_, emoji, label) = EMOJI_GROUPS[index];
                            let selected = create_memo(move || group.get() == index);
                            view! {
                                <EmojiTab
                                    emoji
                                    label
                                    selected
                                    on_click={move || group.set(index)}
                                />
                            }
                        }
                    }</ForEach>
                </List>
            </ListItem>
            <ListItem grow=1.0>
                <Scroll>
                    <List direction=Direction::Horizontal wrap=true spacing=Space::None>
                        <ForEach value={shown}>|emoji: &'static str|
                            <EmojiKey emoji keyboard />
                        </ForEach>
                    </List>
                </Scroll>
            </ListItem>
            <ListItem length=EMOJI_SIZE>
                <List direction=Direction::Horizontal spacing=Space::None>
                    <ListItem grow=1.5>
                        <PanelKey keyboard value={Value::Layer(Layer::Text)} />
                    </ListItem>
                    <ListItem grow=7.0>
                        <PanelKey keyboard value={Value::Char(' ')} />
                    </ListItem>
                    <ListItem grow=1.5>
                        <PanelKey keyboard value={Value::Key(Key::Backspace)} />
                    </ListItem>
                </List>
            </ListItem>
        </List>
    }
}

fn drawn(text: &str, scale: f32) -> bool {
    lay_out_text(
        &[beui_view::types::TextRun::new(
            text,
            beui_view::types::FontId::proportional(TextSize::Title.px()),
        )],
        beui_view::types::TextLayout::DEFAULT,
        scale,
    )
    .is_none_or(|block| block.has_every_glyph())
}

#[component]
fn EmojiTab(
    emoji: &'static str,
    label: &'static str,
    selected: Memo<bool>,
    on_click: Callback<()>,
) -> NodeId {
    view! {
        <unstyled::Button
            label
            press_focus=false
            tab_stop=false
            on_click={on_click}
            face={move |button: unstyled::ButtonHandle| {
                view! {
                    <Frame
                        fill={move || match (selected.get(), button.hovered.get()) {
                            (true, _) => ColorRole::Picked,
                            (false, true) => ColorRole::State(StateShade::Hover),
                            (false, false) => ColorRole::None,
                        }}
                        radius=Radius::Inner
                        padding=Space::Sm
                    >
                        <Text size=TextSize::Name>{emoji}</Text>
                    </Frame>
                }
            }}
        />
    }
}

#[component]
fn EmojiKey(emoji: &'static str, keyboard: KeyboardHandle) -> NodeId {
    view! {
        <unstyled::Button
            label=emoji
            press_focus=false
            tab_stop=false
            on_click={move || keyboard.type_text(emoji)}
            face={move |button: unstyled::ButtonHandle| {
                view! {
                    <Frame
                        width={Size::Custom(EMOJI_SIZE)}
                        height={Size::Custom(EMOJI_SIZE)}
                        align=Align2::CENTER
                        fill={move || match button.active.get() {
                            true => ColorRole::State(StateShade::Pressed),
                            false => ColorRole::None,
                        }}
                        radius=Radius::Inner
                    >
                        <Text size=TextSize::Title>{emoji}</Text>
                    </Frame>
                }
            }}
        />
    }
}

#[component]
fn PanelKey(keyboard: KeyboardHandle, value: Value) -> NodeId {
    let shown = face(value);
    view! {
        <unstyled::Button
            label={crate::unstyled::description(value)}
            press_focus=false
            tab_stop=false
            on_click={move || keyboard.tap(value)}
            face={move |button: unstyled::ButtonHandle| {
                let Face { glyph, text, .. } = shown.clone();
                view! {
                    <Frame padding=GAP>
                        <Frame
                            fill={move || match button.active.get() {
                                true => ColorRole::State(StateShade::Pressed),
                                false => ColorRole::Surface,
                            }}
                            radius=Radius::Inner
                            align=Align2::CENTER
                        >
                            <Text size=TextSize::Name>
                                {text}
                                <Icon glyph size=TextSize::Name />
                            </Text>
                        </Frame>
                    </Frame>
                }
            }}
        />
    }
}
