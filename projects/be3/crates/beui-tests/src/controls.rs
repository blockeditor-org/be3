use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Direction};
use beui_text_editor_core::{EditorCommand, TextBuffer, TextLanguage};

#[component]
pub fn ButtonsFixture() -> NodeId {
    let clicks = create_signal(0_u32);
    let pinned = create_signal(false);
    let clicked = create_memo(move || format!("Clicked {}", clicks.get()));
    let pin = create_memo(move || format!("Pinned {}", pinned.get()));
    view! {
        <List spacing=Space::Md>
            <Text style=TextStyle::HEADING>"Actions"</Text>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    label="Save"
                    role=ButtonRole::Primary
                    @test_id="buttons.save"
                    on_click={move || clicks.set(clicks.get_untracked() + 1)}
                />
                <Button
                    label="Off"
                    disabled=true
                    @test_id="buttons.off"
                    on_click={move || clicks.set(100)}
                />
                <ToggleButton label="Pin" pressed={pinned} />
            </List>
            <Text>{clicked}</Text>
            <Text>{pin}</Text>
        </List>
    }
}

#[component]
pub fn TogglesFixture() -> NodeId {
    let remember = create_signal(false);
    let lights = create_signal(true);
    let report =
        create_memo(move || format!("Remember {} lights {}", remember.get(), lights.get()));
    view! {
        <List spacing=Space::Md>
            <Checkbox label="Remember me" checked={remember} />
            <Switch label="Lights" on={lights} />
            <Checkbox label="Locked" checked=true disabled=true @test_id="toggles.locked" />
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn ChoicesFixture() -> NodeId {
    let mode = create_signal(Some("Automatic"));
    let period = create_signal("Week");
    let report = create_memo(move || {
        format!(
            "Mode {} period {}",
            mode.get().unwrap_or("none"),
            period.get(),
        )
    });
    view! {
        <List spacing=Space::Md>
            <RadioGroup
                options={view! {
                    <ChoiceItem value="Automatic" label="Automatic" />
                    <ChoiceItem value="Manual" label="Manual" />
                    <ChoiceItem value="Scheduled" label="Scheduled" />
                }}
                selected={mode}
            />
            <SegmentedControl
                label="Period"
                options={view! {
                    <ChoiceItem value="Day" label="Day" />
                    <ChoiceItem value="Week" label="Week" />
                    <ChoiceItem value="Month" label="Month" />
                }}
                selected={period}
            />
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn MenusFixture() -> NodeId {
    let chosen = create_signal(String::from("nothing"));
    let fruit = create_signal(Some("Apple"));
    let report = create_memo(move || {
        format!(
            "Chose {} fruit {}",
            chosen.get(),
            fruit.get().unwrap_or("none")
        )
    });
    let choose = move |what: &str| chosen.set(what.to_owned());
    view! {
        <List spacing=Space::Md>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    label="Actions"
                    menu={view! {
                        <MenuItem label="Copy" on_click={move || choose("Copy")} />
                        <MenuItem label="Share">
                            <MenuItem label="Email" on_click={move || choose("Email")} />
                            <MenuItem label="Link" on_click={move || choose("Link")} />
                        </MenuItem>
                        <MenuItem
                            label="Delete"
                            separated=true
                            on_click={move || choose("Delete")}
                        />
                    }}
                />
                <Select
                    options={view! {
                        <ChoiceItem value="Apple" label="Apple" />
                        <ChoiceItem value="Banana" label="Banana" />
                        <ChoiceItem value="Cherry" label="Cherry" />
                    }}
                    selected={fruit}
                    label="Fruit"
                    @test_id="menus.fruit"
                />
            </List>
            <ContextMenu
                items={view! {
                    <MenuItem label="Copy" on_click={move || choose("Copy")} />
                    <MenuItem label="Share">
                        <MenuItem label="Email" on_click={move || choose("Email")} />
                        <MenuItem label="Link" on_click={move || choose("Link")} />
                    </MenuItem>
                    <MenuItem label="Delete" separated=true on_click={move || choose("Delete")} />
                }}
            >
                <Card @test_id="menus.card">
                    <List spacing=Space::Md>
                        <Text>"Right-click here"</Text>
                        <List direction=Direction::Horizontal spacing=Space::Md>
                            <Button label="Focus me" @test_id="menus.card.focus" />
                            <Button
                                label="Play"
                                @test_id="menus.card.play"
                                glyph=beui::icons::ICON_X
                                icon_only=true
                                menu={view! {
                                    <MenuItem label="Loop" on_click={move || choose("Loop")} />
                                }}
                                on_click={move || choose("Play")}
                            />
                        </List>
                    </List>
                </Card>
            </ContextMenu>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn LongMenusFixture() -> NodeId {
    let chosen = create_signal(Vec::<usize>::new());
    let report = create_memo(move || format!("Chose {:?}", chosen.get()));
    let rows = create_memo(|| (1..=23).collect::<Vec<u32>>());
    let subrows = create_memo(|| (1..=16).collect::<Vec<u32>>());
    view! {
        <List spacing=Space::Md>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    label="Long"
                    menu={view! {
                        <ForEach value={rows}>|row: u32|
                            <MenuItem
                                label={format!("Item {row}")}
                                on_click={move || chosen.set(vec![row as usize - 1])}
                            />
                        </ForEach>
                        <MenuItem label="Item 24">
                            <ForEach value={subrows}>|row: u32|
                                <MenuItem
                                    label={format!("Sub {row}")}
                                    on_click={move || chosen.set(vec![23, row as usize - 1])}
                                />
                            </ForEach>
                        </MenuItem>
                    }}
                />
            </List>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn PopupsFixture() -> NodeId {
    let starred = create_signal(false);
    let report = create_memo(move || format!("Starred {}", starred.get()));
    view! {
        <List spacing=Space::Md>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button label="Filters" @test_id="popups.filters">|handle: PopupHandle| {
                    let close = handle.close;
                    view! {
                        <List spacing=Space::Md>
                            <Checkbox label="Only starred" checked={starred} />
                            <Button label="Done" on_click={move || close.call(())} />
                        </List>
                    }
                }</Button>
                <Tooltip label="Says more">
                    <Button label="Hint" @test_id="popups.hint" />
                </Tooltip>
                <TextInput
                    @test_id="popups.body"
                    value={create_signal(String::new())}
                    label="Body"
                />
                <Toolbar>||
                    <Button label="Style" @test_id="popups.style">
                        <Text>"Bold or italic"</Text>
                    </Button>
                </Toolbar>
            </List>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn FieldsFixture() -> NodeId {
    let name = create_signal(String::new());
    let seats = create_signal(4.0_f64);
    let load = create_signal(0.5_f32);
    let report = create_memo(move || {
        format!(
            "Name {:?} seats {} load {:.1}",
            name.get(),
            seats.get(),
            load.get()
        )
    });
    view! {
        <List spacing=Space::Md>
            <Frame width=Size::Custom(240.0)>
                <TextInput value={name} placeholder="Type a name" @test_id="fields.name" />
            </Frame>
            <Frame width=Size::Custom(240.0)>
                <NumberInput value={seats} min=1.0 max=12.0 label="Seats" @test_id="fields.seats" />
            </Frame>
            <Frame width=Size::Custom(240.0)>
                <Slider value={load} label="Load" />
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn TextAreaFixture() -> NodeId {
    let document = std::sync::Arc::new(TextBuffer::new(""));
    let state = TextAreaState::new(document);
    let content = state.content();
    let report = create_memo(move || {
        content.track();
        format!("Note {:?}", String::from_utf8_lossy(&state.bytes()))
    });
    view! {
        <List spacing=Space::Md>
            <Frame width=Size::Custom(240.0) height=Size::Custom(104.0)>
                <TextArea
                    state
                    placeholder="A note, over several lines"
                    line_numbers=false
                    find=false
                    @test_id="text_area.note"
                />
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

/// A list whose items are carried by their markers.
#[component]
pub fn ListItemsFixture() -> NodeId {
    let document = std::sync::Arc::new(TextBuffer::new("- one\n- two\n  - under\n- three\n"));
    let state = TextAreaState::new(document);
    state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
    let content = state.content();
    let report = create_memo(move || {
        content.track();
        format!("List {:?}", String::from_utf8_lossy(&state.bytes()))
    });
    view! {
        <List spacing=Space::Md>
            <Frame width=Size::Custom(240.0) height=Size::Custom(160.0)>
                <TextArea state line_numbers=false find=false @test_id="list_items.text" />
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

/// A text in a layer whose place in the tree is in a scroll far smaller than the layer: a menu over
/// the text is cut by nothing around the layer.
#[component]
pub fn LayeredTextFixture() -> NodeId {
    let document = std::sync::Arc::new(TextBuffer::new("Hello there"));
    let state = TextAreaState::new(document);
    view! {
        <Frame height=Size::Custom(20.0)>
            <Scroll>
                <Text>"A page"</Text>
                <beui::unstyled::Overlay
                    anchor=beui::layer::OverlayAnchor::Point(beui::pos2(40.0, 160.0))
                    placement=beui::layer::Placement::At
                    open=true
                >
                    <Frame width=Size::Custom(240.0) height=Size::Custom(104.0)>
                        <TextArea state line_numbers=false find=false @test_id="layered.text" />
                    </Frame>
                </beui::unstyled::Overlay>
            </Scroll>
        </Frame>
    }
}

/// A markdown rule's row, its characters sharing the line, is one line tall like any other:
/// the text with a rule is as tall as the text with a one-letter paragraph in its place. A
/// quote's `>` and the space after it take the room of its gutter: the caret before, between
/// and after them stands further right each time.
#[component]
pub fn TextRuleFixture() -> NodeId {
    let area = |text: &'static str, id: &'static str| {
        let document = std::sync::Arc::new(TextBuffer::new(text))
            as std::sync::Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
        let height = create_signal(None::<f32>);
        let layout = state.layout();
        let area = view! {
            <Frame width=Size::Custom(240.0) height=Size::Custom(160.0)>
                <TextArea
                    @test_id={id}
                    state={state}
                    line_numbers=false
                    find=false
                    on_content_size={move |size: beui::Vec2| height.set(Some(size.y))}
                />
            </Frame>
        };
        (area, height, layout)
    };
    let (ruled, rule, _) = area("Above\n\n---\n\nBelow", "text_rule.rule");
    let (plain, letter, _) = area("Above\n\nx\n\nBelow", "text_rule.plain");
    let (quoted, laid, quote) = area("> Quoted\n", "text_rule.quote");
    let steps = create_memo(move || {
        // Its carets are read once its rows are laid out, which its content size follows.
        laid.track();
        let layout = quote.get();
        let x = |at: usize| layout.caret_rect(at).map(|rect| rect.left());
        match (x(0), x(1), x(2)) {
            (Some(before), Some(mark), Some(text)) if before < mark && mark + 4.0 < text => {
                "Quote prefix takes its gutter".to_owned()
            }
            carets => format!("Quote carets {carets:?}"),
        }
    });
    let report = create_memo(move || match (rule.get(), letter.get()) {
        (Some(rule), Some(letter)) if (rule - letter).abs() < 0.5 => "Rule is one line".to_owned(),
        (rule, letter) => format!("Rule {rule:?} letter {letter:?}"),
    });
    view! {
        <List spacing=Space::Md>
            {ruled}
            {plain}
            {quoted}
            <Text>{report}</Text>
            <Text>{steps}</Text>
        </List>
    }
}

#[component]
pub fn DescribedFixture() -> NodeId {
    let renames = create_signal(0_u32);
    let inner = create_memo(move || format!("Inner {}", renames.get()));
    let report = create_memo(move || format!("Renamed {}", renames.get()));
    view! {
        <List spacing=Space::Md>
            <DescribedOuter inner />
            <Button
                label="Rename"
                @test_id="described.rename"
                on_click={move || renames.update(|renames| *renames += 1)}
            />
            <Text>{report}</Text>
        </List>
    }
}

fn group(label: String) -> beui::accesskit::Node {
    let mut node = beui::accesskit::Node::new(beui::accesskit::Role::Group);
    node.set_label(label);
    node
}

#[component]
fn DescribedOuter(inner: Memo<String>) -> NodeId {
    component_accessibility(group("Outer".to_owned()));
    view! {
        <DescribedInner label={inner} />
    }
}

#[component]
fn DescribedInner(label: Memo<String>) -> NodeId {
    component_accessibility(create_memo(move || group(label.get())));
    view! {
        <List spacing=Space::Md>
            <Text>"Described"</Text>
        </List>
    }
}

/// A text area moved across its parent reports the same content width as before: the width
/// is its rows' own extent, not where they are on screen, so a host fitting a box to it
/// settles in one pass.
#[component]
pub fn TextMovedFixture() -> NodeId {
    let document = std::sync::Arc::new(TextBuffer::new("Moved text"))
        as std::sync::Arc<dyn beui_text_editor_core::Document>;
    let state = TextAreaState::new(document);
    let moves = create_signal(0_u32);
    // The widths reported since the last move, starting with the one before it.
    let widths = create_signal(Vec::<f32>::new());
    let padding = create_memo(move || {
        Padding::custom(beui::Sides::new(moves.get() as f32 * 37.0, 0.0, 0.0, 0.0))
    });
    let report = create_memo(move || {
        let moves = moves.get();
        widths.with(|widths| match widths.as_slice() {
            [_] => format!("Moved {moves}, width held"),
            widths => format!("Moved {moves}, widths {widths:?}"),
        })
    });
    let moved = move || {
        widths.update(|widths| {
            let last = widths.last().copied();
            widths.clear();
            widths.extend(last);
        });
        moves.set(moves.get_untracked() + 1);
    };
    let reported = move |size: beui::Vec2| {
        let width = (size.x * 4.0).round() / 4.0;
        widths.update(|widths| {
            if widths.last() != Some(&width) {
                widths.push(width);
                // In the log a failed wait reports.
                eprintln!("text_moved: widths since the last move {widths:?}");
            }
        });
    };
    view! {
        <List spacing=Space::Md>
            <Button label="Move" @test_id="text_moved.move" on_click=moved />
            <Frame width=Size::Custom(400.0) padding>
                <Frame width=Size::Custom(240.0) height=Size::Custom(80.0)>
                    <TextArea
                        state={state}
                        line_numbers=false
                        find=false
                        on_content_size=reported
                    />
                </Frame>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

/// A message's field: it grows with its lines up to three, and a button in it sends as Enter does.
#[component]
pub fn MessageFieldFixture() -> NodeId {
    let draft = create_signal(String::new());
    let sent = create_signal(Vec::<String>::new());
    let send = move || {
        sent.update(|sent| sent.push(draft.get_untracked()));
        draft.set(String::new());
    };
    let report = create_memo(move || format!("Sent {:?}", sent.get()));
    let writing = create_memo(move || format!("Writing {:?}", draft.get()));
    let field = view! {
        <TextInput
            value={draft}
            label="Message"
            lines=3
            trailing={move || view! {
                <Button
                    label="Send"
                    glyph=beui::icons::ICON_SEND
                    icon_only=true
                    @test_id="message_field.send"
                    on_click={send}
                />
            }}
            @test_id="message_field.field"
            on_submit={move |_| send()}
        />
    };
    let rect = crate::measured_rect(field);
    let height = create_memo(move || {
        let lines = rect.get().map_or(0.0, |rect| (rect.height() - 23.0) / 17.0);
        format!("{} lines high", lines.round())
    });
    view! {
        <List spacing=Space::Md>
            <Frame width=Size::Custom(240.0)>{field}</Frame>
            <Button label="After" @test_id="message_field.after" />
            <Text>{report}</Text>
            <Text>{writing}</Text>
            <Text>{height}</Text>
        </List>
    }
}
