use super::*;
use beui::Align;
use beui::Color;
use beui::Justify;
use beui::Rect;
use beui::ScrollPosition;
use beui::accesskit::Role;
use beui::canvas::Interactive;
use beui::drag;
use beui::primitives::{self, Backdrop};
use beui::text::Phrase;
use beui::text::TextMark;
use beui::unstyled::gestures::scroll_drag;
use beui::unstyled::{BackSlideApi, Beside, LinkHandle};
use beui::unstyled::{
    ButtonHandle, ChoiceKind, ChoiceOptionHandle, DisclosureTriggerHandle, MenuRowHandle, Opens,
    PopupHandle, ScrollHandle, ScrollOverscrollHandle, ScrollbarHandle, SheetWhen, SliderHandle,
    TextAreaScrollHandle, TextAreaState, TextGutterHandle, TextInputHandle, TextLeafHandle,
    TextLineHandle, TextRowHandle, TextRuns, TextTone, ToggleHandle, TooltipHandle,
};
use beui::unstyled::{
    CollectionEntriesHandle, CollectionEntryHandle, CollectionRevealHandle,
    CollectionTreeToggleHandle,
};
use beui::unstyled::{ColorAreaHandle, ColorPickerArea, ColorPickerHue, ColorPickerSwatches};
use beui::unstyled::{
    ColorPickerState, CompletionMenu, CompletionRowHandle, DateTimePickerCalendarHandle,
    DateTimePickerContentHandle, DateTimePickerFieldHandle, DateTimePickerSegmentHandle, HexText,
    ModalSheetHandle, NumberInputFieldHandle, NumberInputScrubberHandle, SheetGripHandle,
};
use beui::unstyled::{
    CompositeEntry, CompositeEntryHandle, Navigation, Roving, RovingLayout, RovingOptions,
};
use beui::unstyled::{DialogAction, DialogContentHandle, DialogHandle, DialogKind};
use beui::{DragGesture, FingerClaim, KeyPress, PointerPress, Pos2, Vec2};
use beui_components_styled::state_shade::StateShade;

const FACE_PADDING_HORIZONTAL: Space = Space::Xl;
const FACE_PADDING_VERTICAL: Space = Space::Md;
const PILL_RADIUS: Radius = Radius::Full;
const BOX_SIZE: Size = Size::Sm;
const MARK_SIZE: Size = Size::Custom(10.0);
const METER_HEIGHT: Size = Size::Custom(28.0);
const UNDERLINE: Size = Size::Custom(2.0);
const PANEL_WIDTH: Size = Size::Custom(240.0);
const BIN_HEIGHT: Size = Size::Custom(180.0);
const SCROLL_HEIGHT: f32 = 200.0;
const SCROLL_LINES: usize = 40;
const BAR_WIDTH: f32 = 6.0;
const SHEET_SCRIM: Color32 = Color32::from_rgba_unmultiplied(0, 0, 0, 120);
const NUMBER_WIDTH: Size = Size::Custom(120.0);
const SWATCH_SIZE: Size = Size::Lg;
const TREE_HEIGHT: Size = Size::Custom(180.0);
const NOTE_HEIGHT: Size = Size::Custom(120.0);
const PAD_HEIGHT: Size = Size::Custom(96.0);
const DOT_SIZE: Size = Size::Sm;
const LETTERS: [char; 9] = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I'];
const GRID_COLUMNS: usize = 3;
const CELL_SIZE: Size = Size::Custom(36.0);
const GRID_WIDTH: Size = Size::Custom(124.0);
const SWATCHES: [Color32; 4] = [
    Color32::from_rgb(0xE5, 0x48, 0x4D),
    Color32::from_rgb(0xFF, 0xC5, 0x3D),
    Color32::from_rgb(0x30, 0xA4, 0x6C),
    Color32::from_rgb(0x00, 0x90, 0xFF),
];
const BINS: [&str; 2] = ["Basket", "Crate"];
const PRODUCE: [&str; 6] = ["Apple", "Banana", "Cherry", "Leek", "Onion", "Potato"];

#[component]
pub(crate) fn PressingPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Pressable" code={vec![PressCounter::SOURCE]}>
                <PressCounter />
            </Sample>
            <Sample title="Pointer over" code={vec![HeldList::SOURCE]}>
                <HeldList />
            </Sample>
            <Sample title="Drag" code={vec![DragMeter::SOURCE]}>
                <DragMeter />
            </Sample>
            <Sample title="Button" code={vec![PillButton::SOURCE, PillFace::SOURCE]}>
                <PillButton />
            </Sample>
            <Sample title="Toggle" code={vec![SquareCheckbox::SOURCE, SquareCheckboxFace::SOURCE]}>
                <SquareCheckbox />
            </Sample>
            <Sample title="Link" code={vec![PlainLink::SOURCE, PlainLinkFace::SOURCE]}>
                <PlainLink />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn PressCounter() -> NodeId {
    let presses = create_signal(0u32);
    let label = create_memo(move || format!("Pressed {} times", presses.get()));
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <unstyled::Button
                on_click={move || presses.update(|count| *count += 1)}
            >|handle: ButtonHandle| {
                let fill = create_memo(move || match (handle.active.get(), handle.hovered.get()) {
                    (true, _) => ColorRole::State(StateShade::Pressed),
                    (false, true) => ColorRole::State(StateShade::Hover),
                    (false, false) => ColorRole::Control,
                });
                view! {
                    <Frame
                        fill={fill}
                        radius=Radius::Control
                        padding={Padding::symmetric(FACE_PADDING_HORIZONTAL, FACE_PADDING_VERTICAL)}
                    >
                        <Text>{label}</Text>
                    </Frame>
                }
            }</unstyled::Button>
        </List>
    }
}

/// What moves by itself keeps still under a pointer: `PointerOver` tells of a mouse over what it
/// holds and of a finger pressing on it, and takes no press from the button inside.
#[sample]
#[component]
fn HeldList() -> NodeId {
    let over = create_signal(false);
    let state = create_memo(move || {
        match over.get() {
            true => "Held: a pointer is over the rows",
            false => "Free: no pointer is over the rows",
        }
        .to_owned()
    });
    view! {
        <List spacing=SECTION_SPACING>
            <unstyled::PointerOver over>
                <List spacing=Space::Xs>
                    <Button label="Newest first" />
                    <Button label="Oldest first" />
                </List>
            </unstyled::PointerOver>
            <Text color=TextColor::Muted>{state}</Text>
        </List>
    }
}

/// `Press` and `Drag` on a plain `Interactive`: a press past the drag threshold drags, and its
/// end says how fast it was let go (a fling).
#[sample]
#[component]
fn DragMeter() -> NodeId {
    let from = create_signal(Pos2::ZERO);
    let said = create_signal("Drag the box".to_owned());
    let drag = beui::styled::Drag::new()
        .on_drag(move |press: PointerPress| {
            let moved = press.pos - from.get_untracked();
            said.set(format!("Dragged {:.0}, {:.0}", moved.x, moved.y));
        })
        .on_drag_end(move |end: beui::styled::DragEnd| {
            said.set(match end.cancelled {
                true => "Called off".to_owned(),
                false => format!("Let go at {:.0} points a second", end.velocity.length()),
            });
        })
        .press(beui::styled::Press::new().on_press(move |press: PointerPress| from.set(press.pos)));
    view! {
        <List direction=Direction::Horizontal spacing=SECTION_SPACING>
            <Interactive
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
                cursor=beui::CursorIcon::Grab
            >
                <Frame
                    fill=ColorRole::Control
                    radius=Radius::Control
                    width=Size::Lg
                    height=Size::Lg
                />
            </Interactive>
            <Text color=TextColor::Muted>{said}</Text>
        </List>
    }
}

#[sample]
#[component]
fn PillButton() -> NodeId {
    let launched = create_signal("Not launched".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=Space::None>
                <unstyled::Button
                    on_click={move || launched.set("Launched".to_owned())}
                >|handle: ButtonHandle|
                    <PillFace handle label="Launch" />
                </unstyled::Button>
            </List>
            <Text color=TextColor::Muted>{launched}</Text>
        </List>
    }
}

#[sample]
#[component]
fn PillFace(handle: ButtonHandle, label: &'static str) -> NodeId {
    let ButtonHandle {
        hovered,
        active,
        focused,
        ..
    } = handle;
    let fill = create_memo(move || match (active.get(), hovered.get()) {
        (true, _) => ColorRole::State(StateShade::AccentFillActive),
        (false, true) => ColorRole::State(StateShade::AccentFillHover),
        (false, false) => ColorRole::AccentFill,
    });
    view! {
        <Frame
            fill={fill}
            radius=PILL_RADIUS
            focus={focused}
            focus_offset=Stroke::Focus
            padding={Padding::symmetric(FACE_PADDING_HORIZONTAL, FACE_PADDING_VERTICAL)}
        >
            <Text color=TextColor::OnAccent weight=Weight::Semibold>{label.to_owned()}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn SquareCheckbox() -> NodeId {
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <unstyled::Toggle checked=false>|handle: ToggleHandle|
                <SquareCheckboxFace handle label="Remember me" />
            </unstyled::Toggle>
        </List>
    }
}

#[sample]
#[component]
fn SquareCheckboxFace(handle: ToggleHandle, label: &'static str) -> NodeId {
    let ToggleHandle {
        checked,
        hovered,
        focused,
        ..
    } = handle;
    view! {
        <Frame focus={focused} focus_offset=Stroke::Focus radius=Radius::Control>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Frame
                    width=BOX_SIZE
                    height=BOX_SIZE
                    border={move || {
                        let color = match hovered.get() {
                            true => ColorRole::Accent,
                            false => ColorRole::TextMuted,
                        };
                        Some(Border::new(color).width(Stroke::Focus))
                    }}
                    align=Align::Center
                >
                    <Show
                        value={checked}
                        fallback={|| view! {
                            <Frame />
                        }}
                    >
                        <Frame width=MARK_SIZE height=MARK_SIZE fill=ColorRole::Accent />
                    </Show>
                </Frame>
                <Text>{label.to_owned()}</Text>
            </List>
        </Frame>
    }
}

#[component]
pub(crate) fn ValuesPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Slider" code={vec![VolumeMeter::SOURCE, MeterFace::SOURCE]}>
                <VolumeMeter />
            </Sample>
            <Sample
                title="Text input"
                code={vec![UnderlinedInput::SOURCE, UnderlinedField::SOURCE, PlainText::SOURCE]}
            >
                <UnderlinedInput />
            </Sample>
            <Sample title="Prose text input" code={vec![ProseNote::SOURCE]}>
                <ProseNote />
            </Sample>
            <Sample
                title="Number input"
                code={vec![
                    ScrubbedNumber::SOURCE,
                    NumberFace::SOURCE,
                    NumberField::SOURCE,
                    UnderlinedField::SOURCE,
                ]}
            >
                <ScrubbedNumber />
            </Sample>
            <Sample
                title="Color picker state and hex text"
                code={vec![
                    HueAndHex::SOURCE,
                    PadFace::SOURCE,
                    MeterFace::SOURCE,
                    SwatchDot::SOURCE,
                    UnderlinedField::SOURCE,
                ]}
            >
                <HueAndHex />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn VolumeMeter() -> NodeId {
    let volume = create_signal(0.3f32);
    let volume_text = create_memo(move || format!("Volume {}%", (volume.get() * 100.0).round()));
    view! {
        <List spacing=SECTION_SPACING>
            <unstyled::Slider value={volume}>|handle: SliderHandle|
                <MeterFace handle />
            </unstyled::Slider>
            <Text color=TextColor::Muted>{volume_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn MeterFace(handle: SliderHandle) -> NodeId {
    let SliderHandle {
        fraction, focused, ..
    } = handle;
    let rest = create_memo(move || 1.0 - fraction.get());
    view! {
        <Frame
            height=METER_HEIGHT
            fill=ColorRole::Track
            radius=Radius::Control
            focus={focused}
            focus_offset=Stroke::Focus
        >
            <List direction=Direction::Horizontal spacing=Space::None>
                <ListItem grow=fraction>
                    <Frame height=METER_HEIGHT fill=ColorRole::Accent radius=Radius::Control />
                </ListItem>
                <Spacer grow=rest />
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn UnderlinedInput() -> NodeId {
    let submitted = create_signal("Press Enter to submit".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <unstyled::TextInput
                value=String::new()
                placeholder="Search the docs"
                geometry={text_area_geometry(TextSize::Name, Padding::ZERO)}
                text={|row: TextRowHandle| view! {
                    <PlainText row />
                }}
                on_submit={move |value: String| submitted.set(format!("Searched for {value}"))}
            >|handle: TextInputHandle|
                <UnderlinedField handle />
            </unstyled::TextInput>
            <Text color=TextColor::Muted>{submitted}</Text>
        </List>
    }
}

#[sample]
#[component]
fn ProseNote() -> NodeId {
    let document = Arc::new(TextBuffer::new(
        b"A centered, bold title\nthat wraps inside its box",
    )) as Arc<dyn beui_text_editor_core::Document>;
    let state = TextAreaState::new(document);
    view! {
        <Frame
            height={Size::Custom(120.0)}
            border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
            radius=Radius::Control
        >
            <unstyled::TextArea
                state
                geometry={text_area_geometry(TextSize::Custom(20.0), Padding::horizontal(Space::Md))}
                prose={Some(Prose {
                    weight: Weight::Bold,
                    align: TextAlign::Center,
                    vertical_align: TextAlign::Center,
                    line_padding: (4.0, 4.0),
                    wrap: true,
                })}
                text={|row: TextRowHandle| view! {
                    <PlainText row />
                }}
            />
        </Frame>
    }
}

/// A row of text in one colour, its placeholder muted.
#[sample]
#[component]
fn PlainText(row: TextRowHandle) -> NodeId {
    let theme = use_theme();
    let marks = create_memo(move || {
        let color = theme.selection.get();
        let selections = row.selections.get().into_iter();
        selections
            .map(|selected| TextMark::new(selected.range, color))
            .collect::<Vec<_>>()
    });
    let carets = create_memo(move || {
        let color = theme.accent.get();
        row.carets
            .get()
            .into_iter()
            .map(|caret| caret.drawn(color))
            .collect::<Vec<_>>()
    });
    view! {
        <primitives::Text
            font={row.font}
            color={theme.text}
            overflow={row.overflow}
            align={row.align}
            line_padding={row.line_padding}
            hang={row.hang}
            marks
            carets
        >
            <TextRuns
                row
                run={move |leaf: TextLeafHandle| {
                    let color = match leaf.style.tone {
                        TextTone::Placeholder => theme.text_muted,
                        _ => theme.text,
                    };
                    view! {
                        <primitives::Span color={move || Some(color.get())}>
                            {leaf.text}
                        </primitives::Span>
                    }
                }}
            />
        </primitives::Text>
    }
}

#[sample]
#[component]
fn UnderlinedField(handle: TextInputHandle) -> NodeId {
    let TextInputHandle {
        field,
        hovered,
        focused,
        ..
    } = handle;
    let line = create_memo(move || match focused.get() || hovered.get() {
        true => ColorRole::Accent,
        false => ColorRole::Border,
    });
    view! {
        <List spacing=Space::Sm>
            {field}
            <Frame height=UNDERLINE fill={line} />
        </List>
    }
}

#[component]
pub(crate) fn SelectingPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Choice as tabs"
                code={vec![SegmentedControl::SOURCE, SegmentButton::SOURCE, SegmentFace::SOURCE]}
            >
                <SegmentedControl />
            </Sample>
            <Sample
                title="Choice as a radio group"
                code={vec![SizeRadios::SOURCE, RadioButton::SOURCE, RadioFace::SOURCE]}
            >
                <SizeRadios />
            </Sample>
            <Sample title="Disclosure" code={vec![DetailsDisclosure::SOURCE]}>
                <DetailsDisclosure />
            </Sample>
            <Sample
                title="Tree"
                code={vec![FolderTree::SOURCE, FolderRow::SOURCE, PillFace::SOURCE]}
            >
                <FolderTree />
            </Sample>
            <Sample
                title="Text menu and completions"
                code={vec![
                    PlainNote::SOURCE,
                    ToolbarKey::SOURCE,
                    ToolbarStrip::SOURCE,
                    CompletionRow::SOURCE,
                    MenuCard::SOURCE,
                    MenuRow::SOURCE,
                    PopupPanel::SOURCE,
                ]}
            >
                <PlainNote />
            </Sample>
            <Sample title="Composite items" code={vec![LetterGrid::SOURCE, LetterFace::SOURCE]}>
                <LetterGrid />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn SegmentedControl() -> NodeId {
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Frame fill=ColorRole::Control radius=PILL_RADIUS padding=Space::Xs>
                <unstyled::Choice
                    values={vec!["list", "board", "calendar"]}
                    selected=Some("list")
                    kind=ChoiceKind::Tabs
                >
                    <List direction=Direction::Horizontal spacing=Space::Custom(6.0)>
                        <SegmentButton value="list" label="List" />
                        <SegmentButton value="board" label="Board" />
                        <SegmentButton value="calendar" label="Calendar" />
                    </List>
                </unstyled::Choice>
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn SegmentButton(value: &'static str, label: &'static str) -> NodeId {
    view! {
        <unstyled::ChoiceOption value label>|handle: ChoiceOptionHandle|
            <SegmentFace handle />
        </unstyled::ChoiceOption>
    }
}

#[sample]
#[component]
fn SegmentFace(handle: ChoiceOptionHandle) -> NodeId {
    let ChoiceOptionHandle {
        label,
        selected,
        hovered,
        focused,
        ..
    } = handle;
    let fill = create_memo(move || match (selected.get(), hovered.get()) {
        (true, _) => ColorRole::AccentFill,
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    });
    let ink = create_memo(move || match selected.get() {
        true => TextColor::OnAccent,
        false => TextColor::Default,
    });
    view! {
        <Frame
            fill={fill}
            radius=PILL_RADIUS
            focus={focused}
            padding={Padding::symmetric(Space::Lg, Space::Sm)}
        >
            <Text color={ink}>{label}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn SizeRadios() -> NodeId {
    let size = create_signal(Some("Medium"));
    let chosen = create_memo(move || size.get().unwrap_or_default().to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <unstyled::Choice
                values={vec!["Small", "Medium", "Large"]}
                selected={size}
                kind=ChoiceKind::Radio
            >
                <List spacing=Space::Custom(6.0)>
                    <RadioButton value="Small" />
                    <RadioButton value="Medium" />
                    <RadioButton value="Large" />
                </List>
            </unstyled::Choice>
            <Text color=TextColor::Muted>{chosen}</Text>
        </List>
    }
}

#[sample]
#[component]
fn RadioButton(value: &'static str) -> NodeId {
    view! {
        <unstyled::ChoiceOption value label=value>|handle: ChoiceOptionHandle|
            <RadioFace handle />
        </unstyled::ChoiceOption>
    }
}

#[sample]
#[component]
fn RadioFace(handle: ChoiceOptionHandle) -> NodeId {
    let ChoiceOptionHandle {
        label,
        selected,
        focused,
        ..
    } = handle;
    view! {
        <Frame focus={focused} radius=Radius::Control padding=Space::Xs>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Frame
                    width=BOX_SIZE
                    height=BOX_SIZE
                    radius=Radius::Card
                    border={Border::new(ColorRole::TextMuted).width(Stroke::Focus)}
                    align=Align::Center
                >
                    <Show
                        value={selected}
                        fallback={|| view! {
                            <Frame />
                        }}
                    >
                        <Frame
                            width=MARK_SIZE
                            height=MARK_SIZE
                            radius=Radius::Inner
                            fill=ColorRole::Accent
                        />
                    </Show>
                </Frame>
                <Text>{label}</Text>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn LetterGrid() -> NodeId {
    let letters = create_memo(|| LETTERS.to_vec());
    let picked = create_signal(Some('B'));
    let roving = Roving::new(
        letters,
        create_memo(move || picked.get()),
        RovingOptions {
            // Vowels are taken: the arrows and Tab skip them.
            disabled: Some(Func::new(|letter: char| "AEIOU".contains(letter))),
            ..RovingOptions::default()
        },
    );
    let chosen = create_memo(move || match picked.get() {
        Some(letter) => format!("Picked {letter}"),
        None => "Nothing picked".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Frame width=GRID_WIDTH>
                <List direction=Direction::Horizontal wrap=true spacing=Space::Xs>
                    <ForEach value={letters}>|letter: char| {
                        let selected = create_memo(move || picked.get() == Some(letter));
                        view! {
                            <CompositeEntry
                                roving
                                item_key=letter
                                role=Role::GridCell
                                label={letter.to_string()}
                                selected={move || Some(selected.get())}
                                on_click={move || picked.set(Some(letter))}
                                on_key={move |press: KeyPress| {
                                    roving.navigate(
                                        &letter,
                                        &press,
                                        Navigation::new(RovingLayout::Columns(GRID_COLUMNS)),
                                    )
                                }}
                            >|handle: CompositeEntryHandle|
                                <LetterFace handle selected letter />
                            </CompositeEntry>
                        }
                    }</ForEach>
                </List>
            </Frame>
            <Text color=TextColor::Muted>{chosen}</Text>
        </List>
    }
}

#[sample]
#[component]
fn LetterFace(handle: CompositeEntryHandle, selected: Memo<bool>, letter: char) -> NodeId {
    let CompositeEntryHandle {
        hovered,
        focused,
        disabled,
        ..
    } = handle;
    let fill = create_memo(
        move || match (selected.get(), hovered.get(), disabled.get()) {
            (true, _, _) => ColorRole::AccentFill,
            (false, _, true) => ColorRole::None,
            (false, true, false) => ColorRole::State(StateShade::Hover),
            (false, false, false) => ColorRole::Control,
        },
    );
    let ink = create_memo(move || match (selected.get(), disabled.get()) {
        (true, _) => TextColor::OnAccent,
        (false, true) => TextColor::Muted,
        (false, false) => TextColor::Default,
    });
    view! {
        <Frame
            width=CELL_SIZE
            height=CELL_SIZE
            fill={fill}
            radius=Radius::Control
            focus={focused}
            align=Align::Center
        >
            <Text color={ink}>{letter.to_string()}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn DetailsDisclosure() -> NodeId {
    let body = TextColor::Muted;
    view! {
        <unstyled::Disclosure open=false>||
            <List spacing=Space::None>
                <unstyled::DisclosureTrigger>|handle: DisclosureTriggerHandle| {
                    let DisclosureTriggerHandle { open, hovered, .. } = handle;
                    let title = create_memo(move || match open.get() {
                        true => "Hide the details".to_owned(),
                        false => "Show the details".to_owned(),
                    });
                    let ink = create_memo(move || match hovered.get() {
                        true => TextColor::State(StateShade::AccentHover),
                        false => TextColor::Accent,
                    });
                    view! {
                        <Text color={ink} underline=true>{title}</Text>
                    }
                }</unstyled::DisclosureTrigger>
                <unstyled::DisclosureContent>
                    <Frame padding={Padding::ZERO.top(Space::Md)}>
                        <Text color={body}>
                            "A disclosure only knows whether it is open. The header and the body are \
                 whatever you give it."
                        </Text>
                    </Frame>
                </unstyled::DisclosureContent>
            </List>
        </unstyled::Disclosure>
    }
}

#[component]
pub(crate) fn PopupsPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Popover"
                code={vec![InfoPopover::SOURCE, PillFace::SOURCE, PopupBody::SOURCE, PopupPanel::SOURCE]}
            >
                <InfoPopover />
            </Sample>
            <Sample title="Tooltip" code={vec![HintTooltip::SOURCE, PopupPanel::SOURCE]}>
                <HintTooltip />
            </Sample>
            <Sample
                title="Menu button"
                code={vec![ExportMenu::SOURCE, PillFace::SOURCE, MenuCard::SOURCE, MenuRow::SOURCE, PopupPanel::SOURCE]}
            >
                <ExportMenu />
            </Sample>
            <Sample
                title="Split button"
                code={vec![RunSplit::SOURCE, PillFace::SOURCE, MenuCard::SOURCE, MenuRow::SOURCE, PopupPanel::SOURCE]}
            >
                <RunSplit />
            </Sample>
            <Sample
                title="Alert"
                code={vec![DeleteAlert::SOURCE, AlertPanel::SOURCE, AlertButton::SOURCE, RaisedSheet::SOURCE, GripLine::SOURCE, PillFace::SOURCE]}
            >
                <DeleteAlert />
            </Sample>
            <Sample
                title="Sheet"
                code={vec![PullUpSheet::SOURCE, RaisedSheet::SOURCE, SheetNote::SOURCE, GripLine::SOURCE, PillFace::SOURCE]}
            >
                <PullUpSheet />
            </Sample>
            <Sample title="Back slide" code={vec![FolderPages::SOURCE, PillFace::SOURCE]}>
                <FolderPages />
            </Sample>
            <Sample
                title="Date picker"
                code={vec![
                    DeadlinePicker::SOURCE,
                    DateSegmentFace::SOURCE,
                    DateBox::SOURCE,
                    DatePresets::SOURCE,
                    PillFace::SOURCE,
                    PopupBody::SOURCE,
                    PopupPanel::SOURCE,
                ]}
            >
                <DeadlinePicker />
            </Sample>
        </ScrollPage>
    }
}

/// The panel beside what a popup opened from, or the styled sheet where a finger opened it.
#[sample]
#[component]
fn PopupBody(popup: PopupHandle, #[prop(children)] content: BuildFn<NodeId>) -> NodeId {
    match popup.sheet {
        true => view! {
            <beui::styled::ModalSheet
                open={popup.open}
                detent=Detent::Fit
                on_dismiss={popup.close}
            >||
                <Frame padding=Space::Lg>{content.call()}</Frame>
            </beui::styled::ModalSheet>
        },
        false => view! {
            <PopupPanel>{content.call()}</PopupPanel>
        },
    }
}

#[sample]
#[component]
fn PopupPanel(children: Child) -> NodeId {
    view! {
        <Frame
            width=PANEL_WIDTH
            fill=ColorRole::Surface
            border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
            radius=Radius::Card
            padding=Space::Lg
        >
            {children}
        </Frame>
    }
}

#[sample]
#[component]
fn InfoPopover() -> NodeId {
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <unstyled::Popover label="About">||
                <List spacing=Space::None>
                    <unstyled::Button opens=Opens::Popover label="About">|handle: ButtonHandle|
                        <PillFace handle label="About" />
                    </unstyled::Button>
                    <unstyled::PopoverPopup>|popup: PopupHandle| {
                        let close = popup.close;
                        view! {
                            <PopupBody popup>||
                                <unstyled::PopoverContent>
                                    <List spacing=SECTION_SPACING>
                                        <Text>
                                            "A popover places its content below the trigger, or in a sheet when a finger opened it, and closes on Escape or a click outside."
                                        </Text>
                                        <unstyled::Button
                                            on_click={move || close.call(())}
                                        >|handle: ButtonHandle|
                                            <PillFace handle label="Got it" />
                                        </unstyled::Button>
                                    </List>
                                </unstyled::PopoverContent>
                            </PopupBody>
                        }
                    }</unstyled::PopoverPopup>
                </List>
            </unstyled::Popover>
        </List>
    }
}

#[sample]
#[component]
fn HintTooltip() -> NodeId {
    let ink = TextColor::Default;
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <unstyled::Tooltip
                label="Saved two minutes ago"
                face={move |handle: TooltipHandle| view! {
                    <Frame padding={Padding::vertical(Space::Xs)}>
                        <PopupPanel>
                            <Text color={ink}>{handle.label}</Text>
                        </PopupPanel>
                    </Frame>
                }}
            >
                <Frame
                    fill=ColorRole::Control
                    radius=Radius::Control
                    padding={Padding::symmetric(FACE_PADDING_HORIZONTAL, FACE_PADDING_VERTICAL)}
                >
                    <Text>"Hover me"</Text>
                </Frame>
            </unstyled::Tooltip>
        </List>
    }
}

#[sample]
#[component]
fn ExportMenu() -> NodeId {
    let exported = create_signal("Nothing exported".to_owned());
    let formats = ["PDF", "PNG", "Markdown"];
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=Space::None>
                <unstyled::Menu
                    items={view! {
                        <ForEach value={(0..formats.len()).collect::<Vec<_>>()}>|index: usize|
                            <unstyled::MenuItem
                                label={formats[index]}
                                on_click={move || exported.set(format!("Exported as {}", formats[index]))}
                            />
                        </ForEach>
                    }}
                >||
                    <List spacing=Space::None>
                        <unstyled::Button opens=Opens::Menu>|handle: ButtonHandle|
                            <PillFace handle label="Export" />
                        </unstyled::Button>
                        <unstyled::MenuPopup sheet=SheetWhen::Never>|_: PopupHandle|
                            <MenuCard />
                        </unstyled::MenuPopup>
                    </List>
                </unstyled::Menu>
            </List>
            <Text color=TextColor::Muted>{exported}</Text>
        </List>
    }
}

#[sample]
#[component]
fn RunSplit() -> NodeId {
    let ran = create_signal("Nothing run".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=Space::None>
                <unstyled::Button
                    label="Run"
                    on_click={move || ran.set("Ran".to_owned())}
                >|handle: ButtonHandle|
                    <PillFace handle label="Run" />
                </unstyled::Button>
                <unstyled::Menu
                    items={view! {
                        <unstyled::MenuItem
                            label="Run with fresh data"
                            on_click={move || ran.set("Ran option 1".to_owned())}
                        />
                        <unstyled::MenuItem
                            label="Run in the background"
                            on_click={move || ran.set("Ran option 2".to_owned())}
                        />
                    }}
                >||
                    <List spacing=Space::None>
                        <unstyled::Button
                            opens=Opens::Menu
                            label="More ways to run"
                        >|handle: ButtonHandle|
                            <PillFace handle label="More" />
                        </unstyled::Button>
                        <unstyled::MenuPopup sheet=SheetWhen::Never>|_: PopupHandle|
                            <MenuCard />
                        </unstyled::MenuPopup>
                    </List>
                </unstyled::Menu>
            </List>
            <Text color=TextColor::Muted>{ran}</Text>
        </List>
    }
}

/// A menu's rows in a panel, whose submenus open in panels like it.
#[sample]
#[component]
fn MenuCard() -> NodeId {
    view! {
        <PopupPanel>
            <unstyled::MenuContent>||
                <List spacing=Space::Xs2>
                    <unstyled::MenuItems
                        sub={BuildFn::new(|| view! {
                            <MenuCard />
                        })}
                    >|handle: MenuRowHandle|
                        <MenuRow handle />
                    </unstyled::MenuItems>
                </List>
            </unstyled::MenuContent>
        </PopupPanel>
    }
}

#[sample]
#[component]
fn MenuRow(handle: MenuRowHandle) -> NodeId {
    let MenuRowHandle {
        label, highlighted, ..
    } = handle;
    let fill = create_memo(move || match highlighted.get() {
        true => ColorRole::State(StateShade::Hover),
        false => ColorRole::None,
    });
    view! {
        <Frame
            fill={fill}
            radius=Radius::Control
            padding={Padding::symmetric(Space::Md, Space::Sm)}
        >
            <Text>{label}</Text>
        </Frame>
    }
}

#[component]
pub(crate) fn DraggingPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Fruit carried between two bins"
                code={vec![FruitBins::SOURCE, FruitBin::SOURCE, FruitChip::SOURCE]}
            >
                <FruitBins />
            </Sample>
            <Sample
                title="A list whose rows are dragged to places"
                code={vec![PlacesList::SOURCE, FruitChip::SOURCE]}
            >
                <PlacesList />
            </Sample>
            <Sample
                title="Free placing that snaps to slots"
                code={vec![SnapArea::SOURCE, SnapSlot::SOURCE]}
            >
                <SnapArea />
            </Sample>
            <Sample title="A switch dragged between its states" code={vec![DragSwitch::SOURCE]}>
                <DragSwitch />
            </Sample>
            <Sample
                title="Thumbs lifted at the press, two at once"
                code={vec![PressedThumbs::SOURCE, PressedThumb::SOURCE]}
            >
                <PressedThumbs />
            </Sample>
        </ScrollPage>
    }
}

/// What a bin fruit's carry holds: its own type, so no other site takes or lifts it.
#[derive(Clone, Copy, PartialEq)]
struct BinFruit(usize);

/// What a list row's carry holds: its own type, apart from the bins' fruit.
#[derive(Clone, Copy, PartialEq)]
struct PlaceFruit(usize);

#[sample]
#[component]
fn FruitBins() -> NodeId {
    let bins = create_signal(vec![0usize, 0, 0, 1, 1, 1]);
    view! {
        <List direction=Direction::Horizontal spacing=ROW_SPACING>
            <ListItem grow=0.5>
                <FruitBin bin=0 bins />
            </ListItem>
            <ListItem grow=0.5>
                <FruitBin bin=1 bins />
            </ListItem>
        </List>
    }
}

/// A bin as a drop site: the whole bin is its one place for a fruit from the other bin, its
/// edge lit while one is carried over it. Its fruit scrolls inside it, and a chip carried out
/// floats as its own face, which the bin's scroll does not clip.
#[sample]
#[component]
fn FruitBin(bin: usize, bins: Signal<Vec<usize>>) -> NodeId {
    let fruits = create_memo(move || {
        (0..PRODUCE.len())
            .filter(|fruit| bins.get()[*fruit] == bin)
            .collect::<Vec<usize>>()
    });
    let area = NodeRef::new();
    let site = unstyled::use_drop_site(
        Func::new(move |BinFruit(fruit): BinFruit| bins.with_untracked(|bins| bins[fruit] != bin)),
        Func::new(move |_: BinFruit| {
            unstyled::place_on(area, ()).map_or(drag::floating(), drag::fixed)
        }),
        Callback::new(move |(BinFruit(fruit), ()): (BinFruit, ())| {
            bins.update(|bins| bins[fruit] = bin)
        }),
    );
    let edge = create_memo(move || match site.over.get() {
        Some(()) => ColorRole::Accent,
        None => ColorRole::Border,
    });
    view! {
        <Frame
            @node_ref=&area
            height=BIN_HEIGHT
            border={move || Some(Border::new(edge.get()).width(Stroke::Focus))}
            radius=Radius::Card
        >
            <Scroll>
                <Frame padding=Space::Lg>
                    <List spacing=Space::Md>
                        <Text color=TextColor::Muted>{BINS[bin].to_owned()}</Text>
                        <ForEach value={fruits}>|fruit: usize| {
                            let lifted = unstyled::is_carried(BinFruit(fruit));
                            let drag_source = beui::styled::DragSource::new(Func::new(move |_: PointerPress| Some(drag::Carry::new(BinFruit(fruit))))).drag(beui::styled::Drag::new()).build();
                            view! {
                                <Interactive
                                    @node_ref={&drag_source.node()}
                                    presses={drag_source.presses()}
                                    every_sample={drag_source.every_sample()}
                                    on_pointer={drag_source.on_pointer()}
                                    takes={drag_source.takes_none()}
                                    @test_id={format!("demo.bin.{fruit}")}
                                >
                                    <beui::styled::CarryFace carried={drag_source.clone()}>
                                        <FruitChip fruit lifted />
                                    </beui::styled::CarryFace>
                                </Interactive>
                            }
                        }</ForEach>
                    </List>
                </Frame>
            </Scroll>
        </Frame>
    }
}

/// A list as a drop site: its places are read from where its rows are laid out
/// (`slots_in`), the rows draw the order with the carried row moved to the place chosen, and
/// only the release writes it. Rows lift by dragging, or from the keyboard: focus one and
/// press Space, then the arrows and Enter.
#[sample]
#[component]
fn PlacesList() -> NodeId {
    let fruits = create_signal((0..PRODUCE.len()).collect::<Vec<usize>>());
    let rows = ForEachRef::<usize, NodeId>::new();
    let list = NodeRef::new();
    let site = unstyled::use_drop_site(
        Func::new(|_: PlaceFruit| true),
        Func::new(move |PlaceFruit(fruit): PlaceFruit| {
            drag::closest(unstyled::slots_in(
                list,
                rows,
                Some(&fruit),
                Direction::Vertical,
            ))
            .when_far(drag::floating())
        }),
        Callback::new(
            move |(PlaceFruit(fruit), drag::After(after)): (PlaceFruit, drag::After<usize>)| {
                fruits.update(|fruits| drag::move_after(fruits, fruit, after))
            },
        ),
    );
    let order = create_memo(move || {
        let mut order = fruits.get();
        if let (Some(fruit), Some(drag::After(after))) = (
            unstyled::carrying::<PlaceFruit>()
                .first()
                .map(|PlaceFruit(fruit)| *fruit),
            site.over.get(),
        ) {
            drag::move_after(&mut order, fruit, after);
        }
        order
    });
    view! {
        <List @node_ref=&list spacing=Space::Sm>
            <ForEach value={order} handle={rows}>|fruit: usize| {
                let carried = unstyled::is_carried(PlaceFruit(fruit));
                let drag_source = beui::styled::DragSource::new(Func::new(move |_: PointerPress| Some(drag::Carry::new(PlaceFruit(fruit))))).drag(beui::styled::Drag::new()).focusable(true).build();
                view! {
                    <Interactive
                        @node_ref={&drag_source.node()}
                        presses={drag_source.presses()}
                        every_sample={drag_source.every_sample()}
                        on_pointer={drag_source.on_pointer()}
                        takes={drag_source.takes_none()}
                        on_key={drag_source.keys()}
                        @test_id={format!("demo.places.{fruit}")}
                        focusable=true
                    >
                        <beui::styled::CarryFace carried={drag_source.clone()}>
                            <FruitChip fruit lifted={carried} />
                        </beui::styled::CarryFace>
                    </Interactive>
                }
            }</ForEach>
        </List>
    }
}

/// Where a chip lands in the area: in a slot, or anywhere else, where it was let go.
#[derive(Clone, Copy, PartialEq)]
enum Placed {
    Slot(usize),
    Free(Rect),
}

const SNAP_SLOTS: [Pos2; 3] = [
    Pos2::new(16.0, 16.0),
    Pos2::new(136.0, 16.0),
    Pos2::new(256.0, 16.0),
];
const SNAP_CHIP: Vec2 = Vec2::new(96.0, 40.0);

/// A chip placed anywhere in an area, snapping into a slot within reach of one:
/// `closest(slots).when_far(free(area))`.
#[sample]
#[component]
fn SnapArea() -> NodeId {
    let at = create_signal(Pos2::new(136.0, 100.0));
    let area = NodeRef::new();
    let site = unstyled::use_drop_site(
        Func::new(|_: ()| true),
        Func::new(move |_: ()| {
            let slots = SNAP_SLOTS.iter().enumerate().map(|(slot, min)| {
                drag::Candidate::new(
                    Placed::Slot(slot),
                    Rect::from_min_size(*min, SNAP_CHIP),
                    area,
                )
            });
            drag::closest(slots).when_far(drag::free(area, Placed::Free))
        }),
        Callback::new(move |((), placed_at): ((), Placed)| {
            at.set(match placed_at {
                Placed::Slot(slot) => SNAP_SLOTS[slot],
                Placed::Free(rect) => rect.min,
            });
        }),
    );
    let snapped = create_memo(move || matches!(site.over.get(), Some(Placed::Slot(_))));
    let drag_source =
        beui::styled::DragSource::new(Func::new(|_: PointerPress| Some(drag::Carry::new(()))))
            .drag(beui::styled::Drag::new())
            .focusable(true)
            .build();
    view! {
        <Frame
            @node_ref=&area
            height=Size::Custom(180.0)
            fill=ColorRole::Surface
            border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
            radius=Radius::Card
        >
            <Layers>
                <SnapSlot at={SNAP_SLOTS[0]} />
                <SnapSlot at={SNAP_SLOTS[1]} />
                <SnapSlot at={SNAP_SLOTS[2]} />
                <List spacing=Space::None align=Align::Start>
                    <Frame translate={move || at.get().to_vec2()}>
                        <Interactive
                            @node_ref={&drag_source.node()}
                            presses={drag_source.presses()}
                            every_sample={drag_source.every_sample()}
                            on_pointer={drag_source.on_pointer()}
                            takes={drag_source.takes_none()}
                            on_key={drag_source.keys()}
                            @test_id="demo.snap.chip"
                            focusable=true
                        >
                            <beui::styled::CarryFace carried={drag_source.clone()}>
                                <Frame
                                    width=Size::Custom(SNAP_CHIP.x)
                                    height=Size::Custom(SNAP_CHIP.y)
                                    fill={move || match snapped.get() {
                                        true => ColorRole::AccentSoft,
                                        false => ColorRole::Control,
                                    }}
                                    radius=Radius::Control
                                />
                            </beui::styled::CarryFace>
                        </Interactive>
                    </Frame>
                </List>
            </Layers>
        </Frame>
    }
}

/// The outline of a slot in `SnapArea`, at `at` in the area.
#[sample]
#[component]
fn SnapSlot(at: Pos2) -> NodeId {
    view! {
        <List spacing=Space::None align=Align::Start>
            <Frame
                translate={at.to_vec2()}
                width=Size::Custom(SNAP_CHIP.x)
                height=Size::Custom(SNAP_CHIP.y)
                border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                radius=Radius::Control
            />
        </List>
    }
}

/// A switch whose knob is dragged to either end: two places, the nearer chosen, and a fast
/// flick lands at the end it heads for (`thrown`).
#[sample]
#[component]
fn DragSwitch() -> NodeId {
    let on = create_signal(false);
    let track = NodeRef::new();
    let knob = |at: f32| Rect::from_min_size(Pos2::new(at, 2.0), Vec2::new(28.0, 28.0));
    unstyled::use_drop_site(
        Func::new(|_: ()| true),
        Func::new(move |_: ()| {
            drag::closest([
                drag::Candidate::new(false, knob(2.0), track),
                drag::Candidate::new(true, knob(30.0), track),
            ])
            .thrown()
        }),
        Callback::new(move |((), state): ((), bool)| on.set(state)),
    );
    let drag_source =
        beui::styled::DragSource::new(Func::new(|_: PointerPress| Some(drag::Carry::new(()))))
            .drag(beui::styled::Drag::new())
            .build();
    view! {
        <Frame
            @node_ref=&track
            width=Size::Custom(60.0)
            height=Size::Custom(32.0)
            radius=Radius::Full
            fill={move || match on.get() {
                true => ColorRole::Accent,
                false => ColorRole::Control,
            }}
        >
            <List spacing=Space::None align=Align::Start>
                <Frame translate={move || Vec2::new(if on.get() { 30.0 } else { 2.0 }, 2.0)}>
                    <Interactive
                        @node_ref={&drag_source.node()}
                        presses={drag_source.presses()}
                        every_sample={drag_source.every_sample()}
                        on_pointer={drag_source.on_pointer()}
                        takes={drag_source.takes_none()}
                    >
                        <beui::styled::CarryFace carried={drag_source.clone()}>
                            <Frame
                                width=Size::Custom(28.0)
                                height=Size::Custom(28.0)
                                radius=Radius::Full
                                fill=ColorRole::Surface
                            />
                        </beui::styled::CarryFace>
                    </Interactive>
                </Frame>
            </List>
        </Frame>
    }
}

/// Two thumbs on tracks, each a `free` place lifted at a mouse's press (a finger lifts it
/// past the threshold, telling it from a scroll), scrolling nothing however near the page's
/// edge it is held; the mouse and a finger, or two controllers, carry one each at once.
#[sample]
#[component]
fn PressedThumbs() -> NodeId {
    view! {
        <List spacing=Space::Md>
            <PressedThumb thumb=0 />
            <PressedThumb thumb=1 />
        </List>
    }
}

const THUMB: Vec2 = Vec2::new(24.0, 24.0);

/// What a thumb's carry holds: its own type, so no other site takes it.
#[derive(Clone, Copy, PartialEq)]
struct CarriedThumb(usize);

#[sample]
#[component]
fn PressedThumb(thumb: usize) -> NodeId {
    let at = create_signal(0.0_f32);
    let track = NodeRef::new();
    let site = unstyled::use_drop_site(
        Func::new(move |carried: CarriedThumb| carried == CarriedThumb(thumb)),
        Func::new(move |_: CarriedThumb| drag::free(track, |rect: Rect| rect.min.x)),
        Callback::new(move |(_, x): (CarriedThumb, f32)| at.set(x)),
    );
    // The thumb is drawn where the carry is over, and stays where it was if put down.
    let shown = create_memo(move || site.over.get().unwrap_or(at.get()));
    let drag_source = beui::styled::DragSource::new(Func::new(move |_: PointerPress| {
        Some(
            drag::Carry::new(CarriedThumb(thumb))
                .drawn_by_site()
                .scrolls(drag::CarryScrolls::Nothing),
        )
    }))
    .drag(beui::styled::Drag::new())
    .lifts_on_press(true)
    .build();
    view! {
        <Frame
            @node_ref=&track
            height=Size::Custom(THUMB.y)
            fill=ColorRole::Control
            radius=Radius::Full
        >
            <List spacing=Space::None align=Align::Start>
                <Frame translate={move || Vec2::new(shown.get(), 0.0)}>
                    <Interactive
                        @node_ref={&drag_source.node()}
                        presses={drag_source.presses()}
                        every_sample={drag_source.every_sample()}
                        on_pointer={drag_source.on_pointer()}
                        takes={drag_source.takes(FingerClaim::along(Direction::Horizontal))}
                        @test_id={format!("demo.thumb.{thumb}")}
                    >
                        <beui::styled::CarryFace carried={drag_source.clone()}>
                            <Frame
                                width=Size::Custom(THUMB.x)
                                height=Size::Custom(THUMB.y)
                                radius=Radius::Full
                                fill=ColorRole::Accent
                            />
                        </beui::styled::CarryFace>
                    </Interactive>
                </Frame>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn FruitChip(fruit: usize, lifted: Prop<bool>) -> NodeId {
    let fill = create_memo(move || match lifted.get() {
        true => ColorRole::AccentSoft,
        false => ColorRole::Control,
    });
    view! {
        <Frame
            fill={fill}
            radius=Radius::Control
            padding={Padding::symmetric(Space::Md, Space::Sm)}
        >
            <Text>{PRODUCE[fruit].to_owned()}</Text>
        </Frame>
    }
}

/// How long a faded scroll takes to come most of the way back, in seconds, and how far it fades.
const FADE_BACK: f32 = 0.1;
const FADED: f32 = 0.2;

#[component]
pub(crate) fn ScrollingPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Scroll with your own scrollbar and overscroll"
                code={vec![ThinScroll::SOURCE, ThinThumb::SOURCE, FadingOverscroll::SOURCE]}
            >
                <ThinScroll />
            </Sample>
        </ScrollPage>
    }
}

/// A scroll that shows nothing of itself.
#[sample]
#[component]
pub(crate) fn PlainScroll(#[prop(default = 0.0)] offset: Prop<f32>, children: Child) -> NodeId {
    view! {
        <unstyled::Scroll offset>|_: ScrollHandle|
            <unstyled::ScrollViewport>{children}</unstyled::ScrollViewport>
        </unstyled::Scroll>
    }
}

#[sample]
#[component]
fn ThinScroll() -> NodeId {
    view! {
        <Frame border={Border::new(ColorRole::Border).width(Stroke::Hairline)} radius=Radius::Card>
            <List spacing=Space::None>
                <ListItem length=SCROLL_HEIGHT>
                    <unstyled::Scroll>|scroll: ScrollHandle|
                        <Layers>
                            <unstyled::ScrollViewport>
                                <FadingOverscroll position={scroll.position}>
                                    <Frame padding=Space::Lg>
                                        <List spacing=Space::Sm>
                                            <ForEach
                                                value={(1..=SCROLL_LINES).collect::<Vec<usize>>()}
                                            >|line: usize|
                                                <Text>{format!("Line {line}")}</Text>
                                            </ForEach>
                                        </List>
                                    </Frame>
                                </FadingOverscroll>
                            </unstyled::ScrollViewport>
                            <List
                                direction=Direction::Horizontal
                                justify=Justify::End
                                spacing=Space::None
                            >
                                <ListItem length=BAR_WIDTH>
                                    <unstyled::Scrollbar>|bar: ScrollbarHandle|
                                        <ThinThumb bar />
                                    </unstyled::Scrollbar>
                                </ListItem>
                            </List>
                        </Layers>
                    </unstyled::Scroll>
                </ListItem>
            </List>
        </Frame>
    }
}

/// Pulled past an end, what scrolls stays where it is and fades, and comes back once let go.
#[sample]
#[component]
fn FadingOverscroll(position: Memo<ScrollPosition>, children: Child) -> NodeId {
    view! {
        <unstyled::ScrollOverscroll>|overscroll: ScrollOverscrollHandle| {
            let ScrollOverscrollHandle { pull, let_go, bring_back } = overscroll;
            let back = create_animation(
                move |frame| {
                    bring_back.call(pull.get_untracked() * (-frame.delta.as_secs_f32() / FADE_BACK).exp());
                    true
                },
                move || bring_back.call(0.0),
            );
            create_effect(move || match let_go.get() {
                Some(_) => back.start(),
                None => back.stop(),
            });
            let opacity = move || (1.0 - pull.get().abs() / position.get().viewport.max(1.0)).max(FADED);
            view! {
                <primitives::Frame @test_id="fading" opacity>{children}</primitives::Frame>
            }
        }</unstyled::ScrollOverscroll>
    }
}

#[sample]
#[component]
fn ThinThumb(bar: ScrollbarHandle) -> NodeId {
    let ScrollbarHandle {
        visibility,
        hovered,
        dragging,
        ..
    } = bar;
    let theme = use_theme();
    let color = create_memo(move || {
        let color = match hovered.get() || dragging.get() {
            true => theme.scroll_thumb_hover.get(),
            false => theme.scroll_thumb.get(),
        };
        color.scale_alpha(visibility.get())
    });
    let draw = Prop::dynamic(move || {
        let color = color.get();
        Rc::new(move |painter: &Painter, thumb: Rect| {
            painter.rect_filled(thumb, thumb.width() / 2.0, painter.resolve_color(color));
        }) as Draw
    });
    view! {
        <unstyled::ScrollbarThumb draw />
    }
}

#[sample]
#[component]
fn PlainLink() -> NodeId {
    let followed = create_signal("Nothing followed yet".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <unstyled::Link
                label="Read the guide"
                on_click={move || followed.set("Followed: Read the guide".to_owned())}
            >|handle: LinkHandle|
                <PlainLinkFace handle />
            </unstyled::Link>
            <Text color=TextColor::Muted>{followed}</Text>
        </List>
    }
}

#[sample]
#[component]
fn PlainLinkFace(handle: LinkHandle) -> NodeId {
    let LinkHandle {
        hovered,
        focused,
        label,
        ..
    } = handle;
    let underlined = create_memo(move || hovered.get() || focused.get());
    view! {
        <Frame focus={focused} radius=Radius::Mark>
            <Text color=TextColor::Accent underline={underlined}>{label}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn ScrubbedNumber() -> NodeId {
    let gap = create_signal(12.0f64);
    let shown = create_memo(move || format!("Gap {} px", gap.get()));
    view! {
        <List spacing=SECTION_SPACING>
            <Frame width=NUMBER_WIDTH>
                <unstyled::NumberInput value={gap} min=0.0 max=100.0 label="Gap">||
                    <List spacing=Space::None>
                        <unstyled::NumberInputScrubber>|handle: NumberInputScrubberHandle|
                            <NumberFace handle />
                        </unstyled::NumberInputScrubber>
                        <unstyled::NumberInputField>|handle: NumberInputFieldHandle|
                            <NumberField handle />
                        </unstyled::NumberInputField>
                    </List>
                </unstyled::NumberInput>
            </Frame>
            <Text color=TextColor::Muted>{shown}</Text>
        </List>
    }
}

#[sample]
#[component]
fn NumberFace(handle: NumberInputScrubberHandle) -> NodeId {
    let NumberInputScrubberHandle {
        text,
        hovered,
        active,
        focused,
        ..
    } = handle;
    let fill = create_memo(move || match (active.get(), hovered.get()) {
        (true, _) => ColorRole::State(StateShade::Pressed),
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::Control,
    });
    view! {
        <Frame
            fill={fill}
            radius=Radius::Control
            focus={focused}
            padding={Padding::symmetric(FACE_PADDING_HORIZONTAL, FACE_PADDING_VERTICAL)}
        >
            <Text align=TextAlign::Center>{text}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn NumberField(handle: NumberInputFieldHandle) -> NodeId {
    let NumberInputFieldHandle {
        text,
        editing,
        on_submit,
        on_focus_change,
        ..
    } = handle;
    view! {
        <unstyled::TextInput
            value={text}
            placeholder=""
            focused={editing}
            select_on_focus=true
            geometry={text_area_geometry(TextSize::Name, Padding::ZERO)}
            text={|row: TextRowHandle| view! {
                <PlainText row />
            }}
            on_submit={on_submit}
            on_focus_change={on_focus_change}
        >|handle: TextInputHandle|
            <UnderlinedField handle />
        </unstyled::TextInput>
    }
}

#[sample]
#[component]
fn HueAndHex() -> NodeId {
    let color = create_signal(Color32::from_rgb(0x30, 0xA4, 0x6C));
    let picker: ColorPickerState =
        ColorPickerState::new(color.into(), Prop::Static(false), Callback::default());
    let shown = picker.shown();
    let hex = HexText::new(
        shown,
        false,
        Callback::new(move |color: Color32| picker.pick(color)),
    );
    view! {
        <List spacing=SECTION_SPACING>
            <ColorPickerArea picker>|handle: ColorAreaHandle|
                <PadFace handle />
            </ColorPickerArea>
            <ColorPickerHue picker={picker}>|handle: SliderHandle|
                <MeterFace handle />
            </ColorPickerHue>
            <ColorPickerSwatches picker={picker} swatches={SWATCHES.to_vec()}>
                <List direction=Direction::Horizontal wrap=true spacing=Space::Custom(6.0)>
                    <ForEach value={SWATCHES.to_vec()}>|color: Color32|
                        <SwatchDot color />
                    </ForEach>
                </List>
            </ColorPickerSwatches>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Frame
                    width=SWATCH_SIZE
                    height=SWATCH_SIZE
                    radius=Radius::Control
                    fill={ColorRole::custom(shown)}
                />
                <ListItem grow=1.0>
                    <unstyled::TextInput
                        value={hex.text()}
                        placeholder={hex.placeholder()}
                        geometry={text_area_geometry(TextSize::Name, Padding::ZERO)}
                        text={|row: TextRowHandle| view! {
                            <PlainText row />
                        }}
                        on_submit={move |typed: String| hex.submit(typed)}
                    >|handle: TextInputHandle|
                        <UnderlinedField handle />
                    </unstyled::TextInput>
                </ListItem>
            </List>
        </List>
    }
}

#[sample]
#[component]
fn PadFace(handle: ColorAreaHandle) -> NodeId {
    let ColorAreaHandle { color, x, y, .. } = handle;
    let fill = create_memo(move || color.get().to_color());
    let place = create_memo(move || {
        format!(
            "{:.0}% saturation, {:.0}% value",
            x.get() * 100.0,
            (1.0 - y.get()) * 100.0
        )
    });
    view! {
        <Frame
            height=PAD_HEIGHT
            fill={ColorRole::custom(fill)}
            radius=Radius::Control
            padding=Space::Md
        >
            <Text color={TextColor::Custom(Color32::WHITE.into())}>{place}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn SwatchDot(color: Color32) -> NodeId {
    view! {
        <unstyled::ChoiceOption
            value=color
            label={beui::format_hex(color, false)}
        >|handle: ChoiceOptionHandle| {
            let ChoiceOptionHandle { selected, focused, .. } = handle;
            let ring = create_memo(move || {
                (selected.get() || focused.get()).then_some(
                    Border::new(ColorRole::Text).width(Stroke::Focus).offset(Stroke::Focus),
                )
            });
            view! {
                <Frame
                    width=DOT_SIZE
                    height=DOT_SIZE
                    fill={ColorRole::custom(color)}
                    radius=PILL_RADIUS
                    border={ring}
                />
            }
        }</unstyled::ChoiceOption>
    }
}

const OUTLINE: [(&str, usize, Option<usize>); 6] = [
    ("Recipes", 0, None),
    ("Soup", 1, Some(0)),
    ("Bread", 1, Some(0)),
    ("Notes", 0, None),
    ("Monday", 1, Some(3)),
    ("Tuesday", 1, Some(3)),
];

#[sample]
#[component]
fn FolderTree() -> NodeId {
    let expanded = create_signal(vec![0usize]);
    let selected = create_signal(Some(4usize));
    let keys = create_memo(move || {
        let open = expanded.get();
        (0..OUTLINE.len())
            .filter(|key| OUTLINE[*key].2.is_none_or(|parent| open.contains(&parent)))
            .collect::<Vec<usize>>()
    });
    let item = Func::new(move |key: usize| {
        let (label, _, parent) = OUTLINE[key];
        CollectionItem {
            label: label.to_owned(),
            expandable: parent.is_none(),
            expanded: expanded.get().contains(&key),
            ..CollectionItem::default()
        }
    });
    let viewport = NodeRef::new();
    view! {
        <Frame width=PANEL_WIDTH height=TREE_HEIGHT>
            <unstyled::Collection
                item
                current={selected}
                on_open={move |CollectionOpen { key, .. }: CollectionOpen<usize>| selected.set(Some(key))}
            >||
                <List spacing=Space::None>
                    <ListItem grow=1.0>
                        <PlainScroll @node_ref={&viewport}>
                            <unstyled::CollectionTree
                                keys
                                depth={|key: usize| OUTLINE[key].1}
                                ancestors={|key: usize| OUTLINE[key].2.into_iter().collect::<Vec<usize>>()}
                                on_expand={move |(key, open): (usize, bool)| {
                                    expanded.update(|expanded| match open {
                                        true => expanded.push(key),
                                        false => expanded.retain(|held| *held != key),
                                    });
                                }}
                            >|rows: CollectionEntriesHandle<usize>|
                                <List spacing=Space::None>
                                    <ForEach value={rows.keys} handle={rows.entries}>|key: usize|
                                        <unstyled::CollectionEntry
                                            entry_key={key}
                                        >|handle: CollectionEntryHandle<usize>|
                                            <FolderRow handle />
                                        </unstyled::CollectionEntry>
                                    </ForEach>
                                </List>
                            </unstyled::CollectionTree>
                        </PlainScroll>
                    </ListItem>
                    <unstyled::CollectionReveal
                        viewport
                        on_reveal={move |_: usize| {}}
                        face={move |handle: CollectionRevealHandle| {
                            let reveal = handle.reveal;
                            view! {
                                <unstyled::Button on_click={reveal}>|handle: ButtonHandle|
                                    <PillFace handle label="Show the selection" />
                                </unstyled::Button>
                            }
                        }}
                    />
                </List>
            </unstyled::Collection>
        </Frame>
    }
}

#[sample]
#[component]
fn FolderRow(handle: CollectionEntryHandle<usize>) -> NodeId {
    let CollectionEntryHandle {
        item,
        depth,
        selected,
        buries_current,
        focused,
        hovered,
        ..
    } = handle;
    let indent = create_memo(move || depth.get() as f32 * 16.0);
    let label = create_memo(move || item.get().label);
    let fill = create_memo(
        move || match (selected.get(), buries_current.get(), hovered.get()) {
            (true, _, _) => ColorRole::Picked,
            (false, true, _) => ColorRole::Control,
            (false, false, true) => ColorRole::State(StateShade::Hover),
            (false, false, false) => ColorRole::None,
        },
    );
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
            <ListItem length=indent>
                <Frame />
            </ListItem>
            <Frame width={Size::Xs}>
                <List spacing=Space::None>
                    <unstyled::CollectionTreeToggle>|handle: CollectionTreeToggleHandle| {
                        let glyph = create_memo(move || match handle.expanded.get() {
                            true => beui::icons::ICON_CHEVRON_DOWN,
                            false => beui::icons::ICON_CHEVRON_RIGHT,
                        });
                        view! {
                            <Text color=TextColor::Muted>
                                <Icon glyph={glyph} />
                            </Text>
                        }
                    }</unstyled::CollectionTreeToggle>
                </List>
            </Frame>
            <ListItem grow=1.0>
                <Frame
                    fill={fill}
                    radius=Radius::Control
                    focus={focused}
                    padding={Padding::symmetric(Space::Sm, Space::Xs2)}
                >
                    <unstyled::CollectionEntryArea>
                        <Text>{label}</Text>
                    </unstyled::CollectionEntryArea>
                </Frame>
            </ListItem>
        </List>
    }
}

#[sample]
#[component]
fn ToolbarKey(handle: ButtonHandle) -> NodeId {
    let ButtonHandle {
        hovered,
        active,
        label,
        ..
    } = handle;
    let fill = create_memo(move || match (active.get(), hovered.get()) {
        (true, _) => ColorRole::State(StateShade::Pressed),
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    });
    view! {
        <Frame
            fill={fill}
            radius=Radius::Control
            padding={Padding::symmetric(Space::Md, Space::Sm)}
        >
            <Text>{label}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn ToolbarStrip(children: Child) -> NodeId {
    view! {
        <Frame
            fill=ColorRole::Surface
            border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
            radius=Radius::Control
            padding=Space::Xs
        >
            {children}
        </Frame>
    }
}

#[sample]
#[component]
fn PlainNote() -> NodeId {
    let document = Arc::new(TextBuffer::new(
        b"Right-click for Copy and Paste, or type :tada",
    )) as Arc<dyn beui_text_editor_core::Document>;
    let state = TextAreaState::new(document);
    view! {
        <Frame
            height=NOTE_HEIGHT
            border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
            radius=Radius::Control
        >
            <unstyled::TextContextMenu state>||
                <List spacing=Space::None>
                    <ListItem grow=1.0>
                        <unstyled::TextArea
                            state
                            geometry={text_area_geometry(
                                TextSize::Body,
                                Padding::symmetric(Space::Lg, Space::Md),
                            )}
                            document={use_document_geometry()}
                            text={|row: TextRowHandle| view! {
                                <DocumentText row />
                            }}
                            line={|line: TextLineHandle| view! {
                                <DocumentLine line />
                            }}
                            gutter={|gutter: TextGutterHandle| view! {
                                <DocumentGutter gutter />
                            }}
                            scroll={|scroll: TextAreaScrollHandle| view! {
                                <DocumentScroll scroll />
                            }}
                            emoji_menu={CompletionMenu::new(
                                |handle: CompletionRowHandle| view! {
                                    <CompletionRow handle />
                                },
                                |rows: NodeId| view! {
                                    <PopupPanel>{rows}</PopupPanel>
                                },
                            )}
                        />
                    </ListItem>
                    <unstyled::MenuPopup sheet=SheetWhen::Never>|_: PopupHandle|
                        <MenuCard />
                    </unstyled::MenuPopup>
                    <unstyled::MenuToolbar>||
                        <ToolbarStrip>
                            <List spacing=Space::None>
                                <unstyled::MenuToolbarNotes>|note: MenuRowHandle|
                                    <Text color=TextColor::Muted>{note.label}</Text>
                                </unstyled::MenuToolbarNotes>
                                <List direction=Direction::Horizontal spacing=Space::None>
                                    <unstyled::MenuToolbarItems>|handle: ButtonHandle|
                                        <ToolbarKey handle />
                                    </unstyled::MenuToolbarItems>
                                    <unstyled::MenuToolbarMore>|handle: ButtonHandle|
                                        <ToolbarKey handle />
                                    </unstyled::MenuToolbarMore>
                                </List>
                            </List>
                        </ToolbarStrip>
                    </unstyled::MenuToolbar>
                </List>
            </unstyled::TextContextMenu>
        </Frame>
    }
}

#[sample]
#[component]
fn CompletionRow(handle: CompletionRowHandle) -> NodeId {
    let CompletionRowHandle {
        completion,
        highlighted,
        ..
    } = handle;
    let label = format!("{} {}", completion.insert, completion.label);
    let fill = create_memo(move || match highlighted.get() {
        true => ColorRole::State(StateShade::Hover),
        false => ColorRole::None,
    });
    view! {
        <Frame
            fill={fill}
            radius=Radius::Control
            padding={Padding::symmetric(Space::Md, Space::Xs)}
        >
            <Text>{label}</Text>
        </Frame>
    }
}

#[sample]
#[component]
fn PullUpSheet() -> NodeId {
    unstyled::provide_settle(beui::styled::Movement::Settle.spring());
    let open = create_signal(false);
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <unstyled::Button on_click={move || open.set(true)}>|handle: ButtonHandle|
                <PillFace handle label="Open the sheet" />
            </unstyled::Button>
            <unstyled::ModalSheet
                open={open}
                rest=0.9
                stops={vec![0.9]}
                on_dismiss={move || open.set(false)}
            >|handle: ModalSheetHandle|
                <RaisedSheet handle>
                    <SheetNote on_done={move || open.set(false)} />
                </RaisedSheet>
            </unstyled::ModalSheet>
        </List>
    }
}

#[sample]
#[component]
fn RaisedSheet(handle: ModalSheetHandle, children: Child) -> NodeId {
    let presence = handle.presence;
    view! {
        <Backdrop color={move || Color::from(SHEET_SCRIM.scale_alpha(presence.get()))}>
            <unstyled::ModalSheetContent>|_: ScrollHandle|
                <unstyled::SheetPanel>
                    <Frame fill=ColorRole::Surface radius=Radius::Card>
                        <List spacing=Space::None>
                            <unstyled::SheetGrip>|_: SheetGripHandle|
                                <GripLine />
                            </unstyled::SheetGrip>
                            <unstyled::SheetContent>{children}</unstyled::SheetContent>
                        </List>
                    </Frame>
                </unstyled::SheetPanel>
            </unstyled::ModalSheetContent>
        </Backdrop>
    }
}

#[sample]
#[component]
fn DeleteAlert() -> NodeId {
    unstyled::provide_settle(beui::styled::Movement::Settle.spring());
    let open = create_signal(false);
    let left = create_signal(12_u32);
    let count = create_memo(move || format!("{} drafts", left.get()));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
            <unstyled::Button on_click={move || open.set(true)}>|handle: ButtonHandle|
                <PillFace handle label="Delete drafts" />
            </unstyled::Button>
            <Text color=TextColor::Muted>{count}</Text>
            <unstyled::Dialog
                open={open}
                kind=DialogKind::Alert
                on_dismiss={move || open.set(false)}
                body={move || view! {
                    <AlertPanel
                        on_delete={move || {
                            left.set(0);
                            open.set(false);
                        }}
                        on_dismiss={move || open.set(false)}
                    />
                }}
            >|dialog: DialogHandle| {
                match dialog.sheet {
                    false => view! {
                        <Backdrop color=SHEET_SCRIM>
                            <Frame width=PANEL_WIDTH fill=ColorRole::Surface radius=Radius::Card>
                                {dialog.body.call()}
                            </Frame>
                        </Backdrop>
                    },
                    true => view! {
                        <unstyled::ModalSheet
                            open={dialog.open}
                            rest=0.9
                            stops={vec![0.9]}
                            room={dialog.room}
                            on_dismiss={dialog.close}
                            on_outside={dialog.outside}
                        >|handle: ModalSheetHandle|
                            <RaisedSheet handle>{dialog.body.call()}</RaisedSheet>
                        </unstyled::ModalSheet>
                    },
                }
            }</unstyled::Dialog>
        </List>
    }
}

#[sample]
#[component]
fn AlertPanel(on_delete: Callback<()>, on_dismiss: Callback<()>) -> NodeId {
    view! {
        <unstyled::DialogContent
            kind=DialogKind::Alert
            actions={vec![
                DialogAction::cancel("Keep them"),
                DialogAction::destructive("Delete", on_delete),
            ]}
            on_dismiss
        >|panel: DialogContentHandle|
            <Frame padding=PAGE_PADDING>
                <List spacing=SECTION_SPACING>
                    <unstyled::DialogTitle text="Delete drafts?">|title: Memo<Phrase>|
                        <Text weight=Weight::Semibold>{title}</Text>
                    </unstyled::DialogTitle>
                    <unstyled::DialogDescription
                        text="They are gone from every device, and cannot be brought back."
                    >|said: Memo<Phrase>|
                        <Text color=TextColor::Muted>{said}</Text>
                    </unstyled::DialogDescription>
                    <List direction=Direction::Horizontal spacing=ROW_SPACING>
                        <AlertButton panel index=0 label="Keep them" />
                        <AlertButton panel index=1 label="Delete" />
                    </List>
                </List>
            </Frame>
        </unstyled::DialogContent>
    }
}

#[sample]
#[component]
fn AlertButton(panel: DialogContentHandle, index: usize, label: &'static str) -> NodeId {
    let focused = create_memo(move || panel.focus.get() == Some(index));
    view! {
        <unstyled::Button
            focus_request={focused}
            on_click={move || panel.run.call(index)}
        >|handle: ButtonHandle|
            <PillFace handle label />
        </unstyled::Button>
    }
}

#[sample]
#[component]
fn SheetNote(on_done: Callback<()>) -> NodeId {
    view! {
        <Frame padding=PAGE_PADDING>
            <List spacing=SECTION_SPACING>
                <Text>"Swipe the sheet down, tap above, or press Escape to close."</Text>
                <List direction=Direction::Horizontal spacing=Space::None>
                    <unstyled::Button on_click={on_done}>|handle: ButtonHandle|
                        <PillFace handle label="Done" />
                    </unstyled::Button>
                </List>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn FolderPages() -> NodeId {
    const FOLDERS: u32 = 3;
    fn folder_label(depth: u32, place: u32) -> String {
        let place = place + 1;
        let how = match depth {
            0 => "Open one, then go back.".to_owned(),
            depth => format!("{depth} folders down. Swipe back from the edge, or press Back."),
        };
        format!("Folder {place} of {FOLDERS}: swipe this line for the one beside it. {how}")
    }
    fn beside(place: u32, side: Beside) -> Option<u32> {
        match side {
            Beside::Before => place.checked_sub(1),
            Beside::After => Some(place + 1).filter(|place| *place < FOLDERS),
        }
    }
    // The unstyled layer has no spring of its own.
    unstyled::provide_settle(beui::styled::Movement::Settle.spring());
    let depth = create_signal(0_u32);
    let place = create_signal(0_u32);
    let slide = ComponentRef::<BackSlideApi>::new();
    let nested = create_memo(move || depth.get() > 0);
    let ink = TextColor::Default;
    let page = move |label: String| {
        view! {
            <Frame fill=ColorRole::Background>
                <Text color={ink}>{label}</Text>
            </Frame>
        }
    };
    let above = move |_: ReadSignal<f32>| {
        let depth = depth.get_untracked().saturating_sub(1);
        page(folder_label(depth, place.get_untracked()))
    };
    let next = move |side: Beside| beside(place.get_untracked(), side);
    let label = create_memo(move || folder_label(depth.get(), place.get()));
    view! {
        <unstyled::BackSlide
            enabled={nested}
            api=slide
            on_back={move || depth.set(depth.get_untracked().saturating_sub(1))}
            behind={above}
            has_beside={Func::new(move |side| next(side).is_some())}
            beside={move |side: Beside| {
                let place = next(side).unwrap_or_default();
                page(folder_label(depth.get_untracked(), place))
            }}
            on_beside={move |side: Beside| {
                if let Some(next) = next(side) {
                    place.set(next);
                }
            }}
        >
            <Frame fill=ColorRole::Background>
                <List spacing=SECTION_SPACING>
                    <Interactive
                        on_pointer={scroll_drag(
                            Some(Direction::Horizontal),
                            move |gesture: DragGesture| slide.get().swipe(gesture),
                        )}
                    >
                        <Text color={ink}>{label}</Text>
                    </Interactive>
                    <List direction=Direction::Horizontal spacing=Space::None>
                        <unstyled::Button
                            on_click={move || depth.set(depth.get_untracked() + 1)}
                        >|handle: ButtonHandle|
                            <PillFace handle label="Open a folder" />
                        </unstyled::Button>
                    </List>
                </List>
            </Frame>
        </unstyled::BackSlide>
    }
}

#[sample]
#[component]
fn GripLine() -> NodeId {
    view! {
        <Frame height={Size::Md} align=Align::Center>
            <Frame
                width={Size::Custom(36.0)}
                height={Size::Custom(4.0)}
                radius=Radius::Mark
                fill=ColorRole::TextMuted
            />
        </Frame>
    }
}

#[sample]
#[component]
fn DeadlinePicker() -> NodeId {
    let deadline = create_signal(None::<DateTime>);
    let shown = create_memo(move || match deadline.get() {
        Some(deadline) => format!("Due {}", deadline.date.label()),
        None => "No deadline".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=Space::None>
                <unstyled::DateTimePicker
                    value={deadline}
                    parts=DateTimeParts::Date
                    label="Deadline"
                >||
                    <List spacing=Space::None>
                        <DateField
                            trigger={view! {
                                <unstyled::DateTimePickerTrigger>|handle: ButtonHandle|
                                    <PillFace handle label="Pick" />
                                </unstyled::DateTimePickerTrigger>
                            }}
                        />
                        <unstyled::DateTimePickerPopup>|popup: PopupHandle|
                            <PopupBody popup>||
                                <unstyled::DateTimePickerContent
                                >|handle: DateTimePickerContentHandle|
                                    <DatePresets handle />
                                </unstyled::DateTimePickerContent>
                            </PopupBody>
                        </unstyled::DateTimePickerPopup>
                    </List>
                </unstyled::DateTimePicker>
            </List>
            <Text color=TextColor::Muted>{shown}</Text>
        </List>
    }
}

#[sample]
#[component]
fn DateSegmentFace(handle: DateTimePickerSegmentHandle) -> NodeId {
    let DateTimePickerSegmentHandle {
        separator,
        text,
        placeholder,
        focused,
        ..
    } = handle;
    let fill = create_memo(move || match focused.get() {
        true => ColorRole::Picked,
        false => ColorRole::None,
    });
    let ink = create_memo(move || match placeholder.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Text color=TextColor::Muted>{separator}</Text>
            <Frame fill={fill} radius=Radius::Mark padding={Padding::horizontal(Space::Xs2)}>
                <Text color={ink}>{text}</Text>
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn DateField(trigger: Option<NodeId>) -> NodeId {
    view! {
        <unstyled::DateTimePickerField>|handle: DateTimePickerFieldHandle|
            <DateBox handle trigger />
        </unstyled::DateTimePickerField>
    }
}

#[sample]
#[component]
fn DateBox(handle: DateTimePickerFieldHandle, trigger: Option<NodeId>) -> NodeId {
    let focused = handle.focused;
    let line = create_memo(move || match focused.get() {
        true => ColorRole::Accent,
        false => ColorRole::Border,
    });
    view! {
        <Frame
            border={move || Some(Border::new(line.get()).width(Stroke::Hairline))}
            radius=Radius::Control
            padding={Padding::vertical(Space::Xs).right(Space::Xs)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                <Frame padding={Padding::symmetric(Space::Md, Space::Sm)}>
                    <unstyled::DateTimePickerSegments>|handle: DateTimePickerSegmentHandle|
                        <DateSegmentFace handle />
                    </unstyled::DateTimePickerSegments>
                </Frame>
                {trigger}
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn DatePresets(handle: DateTimePickerContentHandle) -> NodeId {
    let DateTimePickerContentHandle {
        calendar: DateTimePickerCalendarHandle { today, pick, .. },
        now,
        now_label,
        clear,
        ..
    } = handle;
    let start = today.get_untracked().unwrap_or_else(beui::clock::today);
    let preset = move |label: &'static str, date: Date| {
        view! {
            <unstyled::Button on_click={move || pick.call(date)}>|handle: ButtonHandle|
                <PillFace handle label />
            </unstyled::Button>
        }
    };
    view! {
        <List spacing=SECTION_SPACING>
            <DateField />
            {preset("In a week", start.add_days(7))}
            {preset("In a month", start.add_months(1))}
            <List direction=Direction::Horizontal spacing=Space::Md>
                <unstyled::Button on_click={now}>|handle: ButtonHandle|
                    <PillFace handle label=now_label />
                </unstyled::Button>
                <unstyled::Button on_click={clear}>|handle: ButtonHandle|
                    <PillFace handle label="Clear" />
                </unstyled::Button>
            </List>
        </List>
    }
}
