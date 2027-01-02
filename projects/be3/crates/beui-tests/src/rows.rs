use crate::measured_rect;
use beui::primitives::Interactive;
use beui::reactive::*;
use beui::styled::*;
use beui::unstyled::{
    self, CompositeEntry, CompositeEntryHandle, Navigation, Roving, RovingLayout, RovingOptions,
    ScrollHandle, place_on, use_drop_site,
};
use beui::{Align, Direction, FingerClaim, ScrollPosition, Sticky};
use beui::{KeyPress, PointerPress, Pos2, Rect, Vec2};

#[component]
pub fn RowsFixture() -> NodeId {
    let chosen = create_signal(String::from("nothing"));
    let report = create_memo(move || format!("Chose {}", chosen.get()));
    // A link has room for a glyph before its label, which one without takes none of.
    let link = view! {
        <Link label="Read more" on_click={move || chosen.set("the link".to_owned())} />
    };
    let words = view! {
        <Text>"Read more"</Text>
    };
    let (linked, plain) = (measured_rect(link), measured_rect(words));
    let wide = create_memo(move || match (linked.get(), plain.get()) {
        (Some(linked), Some(plain)) if (linked.width() - plain.width()).abs() < 0.5 => {
            "The link is as wide as its words".to_owned()
        }
        measured => format!("The link and its words: {measured:?}"),
    });
    view! {
        <List spacing=Space::Md>
            <Frame width=Size::Custom(320.0)>
                <List spacing=Space::Xs2>
                    <ActionRow
                        label="Wi-Fi"
                        detail="Home network"
                        trailing=RowTrailing::Chevron
                        on_click={move || chosen.set("Wi-Fi".to_owned())}
                    />
                    <ActionRow
                        label="Sign out"
                        on_click={move || chosen.set("Sign out".to_owned())}
                    />
                </List>
            </Frame>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                {link}
                {words}
                <Button
                    label="Export"
                    menu={view! {
                        <MenuItem
                            label="As PDF"
                            on_click={move || chosen.set("As PDF".to_owned())}
                        />
                    }}
                    on_click={move || chosen.set("Export".to_owned())}
                />
                <Progress value={Some(0.5_f32)} label="Working" />
            </List>
            <Text>{report}</Text>
            <Text>{wide}</Text>
        </List>
    }
}

#[component]
pub fn ScrollFixture() -> NodeId {
    let position = create_signal(String::from("unknown"));
    let sent = create_signal(0);
    view! {
        <List spacing=Space::Md>
            <Frame
                width=Size::Custom(200.0)
                height=Size::Custom(120.0)
                @test_id="scroll.view"
            >
                <Scroll
                    on_change={move |at: ScrollPosition| {
                        position.set(match at.offset >= at.max_offset() - 0.5 {
                            true => "end".to_owned(),
                            false if at.offset <= 0.5 => "start".to_owned(),
                            false => "middle".to_owned(),
                        })
                    }}
                >
                    <beui::styled::Form on_submit={move || sent.update(|sent| *sent += 1)}>
                        <Button label="Send" submit=true @test_id="scroll.send" />
                        <ForEach value={(1..=30).collect::<Vec<u32>>()}>|row: u32|
                            <Button
                                label={format!("Item {row}")}
                                @test_id={format!("scroll.item{row}")}
                            />
                        </ForEach>
                    </beui::styled::Form>
                </Scroll>
            </Frame>
            <Text>{create_memo(move || format!("Scrolled to the {}", position.get()))}</Text>
            <Text>{create_memo(move || format!("Sent {}", sent.get()))}</Text>
            <NestedScrolls />
        </List>
    }
}

/// A scroll in a scroll: its last row is kept in view while the last of the outer one is gone to.
#[component]
fn NestedScrolls() -> NodeId {
    let [kept, gone] = [(); 2].map(|()| NodeRef::new());
    let [inner, outer] = [(); 2].map(|()| ComponentRef::<unstyled::ScrollApi>::new());
    let [within, around] = [(); 2].map(|()| create_signal("unknown"));
    let tell = |to: Signal<&'static str>| {
        move |at: ScrollPosition| {
            to.set(match at.offset {
                offset if offset >= at.max_offset() - 0.5 => "end",
                offset if offset <= 0.5 => "start",
                _ => "middle",
            })
        }
    };
    let keep = move || kept.get().keep_in_view();
    let go = move || gone.get().reveal();
    view! {
        <List spacing=Space::Md>
            <List direction=Direction::Horizontal spacing=Space::Md>
                <Button
                    label="Keep, go"
                    @test_id="nested.keep_go"
                    on_click={move || {
                        keep();
                        go();
                    }}
                />
                <Button
                    label="Go, keep"
                    @test_id="nested.go_keep"
                    on_click={move || {
                        go();
                        keep();
                    }}
                />
                <Button
                    label="Back"
                    @test_id="nested.back"
                    on_click={move || outer.get().put_at(0.0)}
                />
                <Button
                    label="Inner back"
                    @test_id="nested.inner_back"
                    on_click={move || inner.get().put_at(0.0)}
                />
            </List>
            <Frame
                width=Size::Custom(200.0)
                height=Size::Custom(120.0)
                @test_id="nested.outer"
            >
                <Scroll api={outer} on_change={tell(around)}>
                    <List spacing=Space::None>
                        <Frame height=Size::Custom(60.0)>
                            <List spacing=Space::None>
                                <Text>"One"</Text>
                                <Text>"Two"</Text>
                                <Text>"Three"</Text>
                            </List>
                        </Frame>
                        <Frame height=Size::Custom(100.0)>
                            <Scroll api={inner} on_change={tell(within)}>
                                <List spacing=Space::None>
                                    <Frame height=Size::Custom(300.0) />
                                    <Frame @node_ref=&kept height=Size::Custom(20.0)>
                                        <Text>"Kept"</Text>
                                    </Frame>
                                </List>
                            </Scroll>
                        </Frame>
                        <Frame height=Size::Custom(600.0) />
                        <Frame @node_ref=&gone height=Size::Custom(20.0)>
                            <Text>"Gone to"</Text>
                        </Frame>
                    </List>
                </Scroll>
            </Frame>
            <Text>
                {create_memo(move || {
                    format!("Inner at the {}, outer at the {}", within.get(), around.get())
                })}
            </Text>
        </List>
    }
}

/// A virtual list in a scroll at row 40, whose rows above it, built by its overscan, grow:
/// the list keeps row 40 where it is shown, also where the browser does not anchor the scroll
/// itself.
#[component]
pub fn VirtualAnchorFixture() -> NodeId {
    const ROW: f32 = 20.0;
    let grown = create_signal(false);
    let anchor = create_signal(None::<Rect>);
    let above = create_signal(None::<Rect>);
    let keys: Vec<u32> = (0..200).collect();
    let scroll = view! {
        <Scroll offset={40.0 * ROW}>
            <VirtualList
                value={keys}
                item_size=ROW
                overscan={ROW * 20.0}
                anchor={Some(40_u32)}
            >|row: ReadSignal<u32>| {
                let built = view! {
                    <Frame
                        height={create_memo(move || {
                            let grows = grown.get() && (30..40).contains(&row.get());
                            Size::Custom(if grows { ROW * 3.0 } else { ROW })
                        })}
                        @test_id={create_memo(move || format!("anchor.row{}", row.get()))}
                    >
                        <Text>{create_memo(move || format!("Row {}", row.get()))}</Text>
                    </Frame>
                };
                let rect = measured_rect(built);
                create_effect(move || match row.get() {
                    40 => anchor.set(rect.get()),
                    39 => above.set(rect.get()),
                    _ => {}
                });
                built
            }</VirtualList>
        </Scroll>
    };
    let shown = measured_rect(scroll);
    let report = create_memo(move || match (above.get(), anchor.get(), shown.get()) {
        (Some(above), Some(anchor), Some(shown)) => format!(
            "Row 39 {:.0} tall, row 40 at {:.0}",
            above.height(),
            anchor.min.y - shown.min.y
        ),
        _ => "Unmeasured".to_owned(),
    });
    view! {
        <List spacing=Space::Md>
            <Frame width=Size::Custom(200.0) height=Size::Custom(200.0)>{scroll}</Frame>
            <Button label="Grow" @test_id="anchor.grow" on_click={move || grown.set(true)} />
            <Text>{report}</Text>
        </List>
    }
}

/// A scroll in a padded card, reaching its edges: what it is scrolled to stops clear of the
/// padding it took.
#[component]
pub fn RevealFixture() -> NodeId {
    const ROW: f32 = 30.0;
    let card = NodeRef::new();
    let [third, seventh] = [(); 2].map(|()| NodeRef::new());
    view! {
        <List spacing=Space::Md>
            <Frame
                @node_ref=&card
                width=Size::Custom(200.0)
                height=Size::Custom(120.0)
                padding=Space::Lg
            >
                <Scroll>
                    <Frame height=Size::Custom(ROW * 2.0) />
                    <Frame @node_ref=&third height=Size::Custom(ROW) />
                    <Frame height=Size::Custom(ROW * 3.0) />
                    <Frame @node_ref=&seventh height=Size::Custom(ROW) />
                    <Frame height=Size::Custom(ROW * 5.0) />
                </Scroll>
            </Frame>
            <Button label="Row 7" @test_id="reveal.7" on_click={move || seventh.get().reveal()} />
            <Button label="Row 3" @test_id="reveal.3" on_click={move || third.get().reveal()} />
            <RevealReport card third seventh />
        </List>
    }
}

/// A scroll in a card padded by 12, 96 of its 120 points clear of that: a sticky header over
/// options paged through from the keyboard.
#[component]
pub fn CoveredScrollFixture() -> NodeId {
    const ROW: f32 = 24.0;
    let [card, header] = [(); 2].map(|()| NodeRef::new());
    let rows = [(); 20].map(|()| NodeRef::new());
    let items = create_memo(|| (0..20usize).collect::<Vec<_>>());
    let options = Roving::new(items, create_memo(|| None), RovingOptions::default());
    view! {
        <List spacing=Space::Md>
            <Frame
                @node_ref=&card
                width=Size::Custom(200.0)
                height=Size::Custom(120.0)
                padding=Space::Lg
            >
                <Scroll>
                    <List spacing=Space::None>
                        <ListItem sticky=Sticky::Start>
                            <Frame @node_ref=&header height=Size::Custom(ROW) />
                        </ListItem>
                        <ForEach value={items}>|item: usize|
                            <CompositeEntry
                                roving={options}
                                item_key=item
                                role=beui::accesskit::Role::ListBoxOption
                                label={format!("Option {item}")}
                                @test_id={format!("covered.{item}")}
                                on_key={move |press: KeyPress| {
                                    let column = Navigation::new(RovingLayout::Column);
                                    options.navigate(&item, &press, column)
                                }}
                            >|_: CompositeEntryHandle|
                                <Frame @node_ref={&rows[item]} height=Size::Custom(ROW) />
                            </CompositeEntry>
                        </ForEach>
                    </List>
                </Scroll>
            </Frame>
            <CoveredReport card header rows options />
        </List>
    }
}

#[component]
fn CoveredReport(
    card: NodeRef,
    header: NodeRef,
    rows: [NodeRef; 20],
    options: Roving<usize>,
) -> NodeId {
    let [card, header] = [card, header].map(|node| measured_rect(node.get()));
    let rows = rows.map(|row| measured_rect(row.get()));
    let report = create_memo(move || {
        let focused = match options.focused() {
            Some(option) => {
                let clear = match (rows[option].get(), header.get()) {
                    (Some(row), Some(header)) => row.top() >= header.bottom() - 0.5,
                    _ => false,
                };
                let under = if clear { "" } else { " under it" };
                format!("{option}{under}")
            }
            None => "none".to_owned(),
        };
        match (card.get(), header.get()) {
            (Some(card), Some(header)) => format!(
                "Header {:.0} in, option {focused} focused",
                header.top() - card.top()
            ),
            _ => "Unmeasured".to_owned(),
        }
    });
    view! {
        <Text>{report}</Text>
    }
}

#[component]
fn RevealReport(card: NodeRef, third: NodeRef, seventh: NodeRef) -> NodeId {
    let [card, third, seventh] = [card, third, seventh].map(|node| measured_rect(node.get()));
    let report = create_memo(move || match (card.get(), third.get(), seventh.get()) {
        (Some(card), Some(third), Some(seventh)) => format!(
            "Row 3 starts {:.0} in, row 7 ends {:.0} in",
            third.top() - card.top(),
            card.bottom() - seventh.bottom()
        ),
        _ => "Unmeasured".to_owned(),
    });
    view! {
        <Text>{report}</Text>
    }
}

pub(crate) fn reach(at: ScrollPosition) -> &'static str {
    match at.offset >= at.max_offset() - 0.5 {
        true => "end",
        false if at.offset <= 0.5 => "start",
        false => "middle",
    }
}

/// A list that scrolls down inside a row that swipes sideways: a finger settles on the axis it
/// moves along, and each owner takes its own.
#[component]
pub fn SwipeRowFixture() -> NodeId {
    let swiped = create_signal(false);
    let list = create_signal("start");
    let report = create_memo(move || {
        let row = match swiped.get() {
            true => "swiped",
            false => "still",
        };
        format!("Row {row}, list at the {}", list.get())
    });
    let press = beui::styled::Press::new().on_press(move |_: PointerPress| swiped.set(false));
    let gesture = beui::styled::Drag::new()
        .on_drag(move |_: PointerPress| swiped.set(true))
        .press(press);
    view! {
        <List spacing=Space::Md>
            <Interactive
                presses={gesture.presses()}
                on_pointer={gesture.on_pointer()}
                takes={FingerClaim::along(Direction::Horizontal)}
            >
                <Frame width=Size::Custom(240.0) height=Size::Custom(200.0)>
                    <Scroll on_change={move |at: ScrollPosition| list.set(reach(at))}>
                        <ForEach value={(1..=20).collect::<Vec<u32>>()}>|row: u32|
                            <List direction=Direction::Horizontal spacing=Space::None>
                                <Frame
                                    width=Size::Custom(120.0)
                                    height=Size::Custom(40.0)
                                    @test_id={format!("swipe.item{row}")}
                                >
                                    <Text>{format!("Item {row}")}</Text>
                                </Frame>
                                <Frame
                                    width=Size::Custom(120.0)
                                    height=Size::Custom(40.0)
                                    @test_id={format!("swipe.item{row}.end")}
                                />
                            </List>
                        </ForEach>
                    </Scroll>
                </Frame>
            </Interactive>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn ScrollChainFixture() -> NodeId {
    let outer = create_signal("unknown");
    let inner = create_signal("unknown");
    let report =
        create_memo(move || format!("Outer at the {}, inner at the {}", outer.get(), inner.get()));
    view! {
        <List spacing=Space::Md>
            <Frame width=Size::Custom(240.0) height=Size::Custom(200.0)>
                <Scroll on_change={move |at: ScrollPosition| outer.set(reach(at))}>
                    <Text>"Above"</Text>
                    <Frame height=Size::Custom(120.0)>
                        <Scroll on_change={move |at: ScrollPosition| inner.set(reach(at))}>
                            <ForEach value={(1..=20).collect::<Vec<u32>>()}>|row: u32|
                                <Button
                                    label={format!("Inner {row}")}
                                    @test_id={format!("nest.inner{row}")}
                                />
                            </ForEach>
                        </Scroll>
                    </Frame>
                    <ForEach value={(1..=10).collect::<Vec<u32>>()}>|row: u32|
                        <Button
                            label={format!("Outer {row}")}
                            @test_id={format!("nest.outer{row}")}
                        />
                    </ForEach>
                </Scroll>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

/// A scroll with a scroll inside it, each with a stop so both are beui's on the HTML core: a
/// wheel gesture stays with the outer one when the inner one moves under the pointer, until it
/// rests (projects/be3/decisions/beui_wheel_latch_is_unstyled_scrolls.md).
#[component]
pub fn WheelLatchFixture() -> NodeId {
    let outer = create_signal(0.0_f32);
    let inner = create_signal(0.0_f32);
    let report = create_memo(move || {
        format!(
            "Outer at {}, inner at {}",
            outer.get().round(),
            inner.get().round()
        )
    });
    view! {
        <List spacing=Space::Md>
            <Frame @test_id="latch.outer" width=Size::Custom(240.0) height=Size::Custom(200.0)>
                <LatchScroll on_change={move |at: ScrollPosition| outer.set(at.offset)}>
                    <Frame height=Size::Custom(110.0) />
                    <Frame height=Size::Custom(120.0)>
                        <LatchScroll on_change={move |at: ScrollPosition| inner.set(at.offset)}>
                            <ForEach value={(1..=20).collect::<Vec<u32>>()}>|row: u32|
                                <Button label={format!("Inner {row}")} />
                            </ForEach>
                        </LatchScroll>
                    </Frame>
                    <ForEach value={(1..=10).collect::<Vec<u32>>()}>|row: u32|
                        <Button label={format!("Outer {row}")} />
                    </ForEach>
                </LatchScroll>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
fn LatchScroll(on_change: Callback<ScrollPosition>, children: Children<ListItem>) -> NodeId {
    let content = view! {
        <List spacing=Space::None>{children}</List>
    };
    view! {
        <unstyled::Scroll snaps={vec![0.0]} on_change>|_: ScrollHandle|
            <unstyled::ScrollViewport>{content}</unstyled::ScrollViewport>
        </unstyled::Scroll>
    }
}

/// Fruit carried onto the places that take it, one of each in a scroll that cannot show
/// both at once.
#[component]
pub fn DragFixture() -> NodeId {
    let dropped = create_signal(String::from("nothing"));
    let report = create_memo(move || format!("Dropped {}", dropped.get()));
    let (basket, bin) = (NodeRef::new(), NodeRef::new());
    let site = use_drop_site(
        Func::new(|_: String| true),
        Func::new(move |_: String| {
            beui::drag::closest(
                [place_on(basket, ()), place_on(bin, ())]
                    .into_iter()
                    .flatten(),
            )
        }),
        Callback::new(move |(fruit, ()): (String, ())| dropped.set(fruit)),
    );
    // What a carried fruit shows changes while it is carried: its face follows.
    let over = create_memo(move || site.over.get().is_some());
    let carried = |fruit: &'static str| {
        Func::new(move |_: PointerPress| Some(beui::drag::Carry::new(fruit.to_owned())))
    };
    let drag_source = beui::styled::DragSource::new(carried("apple"))
        .drag(beui::styled::Drag::new())
        .build();
    let drag_source_2 = beui::styled::DragSource::new(carried("pear"))
        .drag(beui::styled::Drag::new())
        .build();
    view! {
        <List spacing=Space::Xl>
            <Interactive
                @node_ref={&drag_source.node()}
                presses={drag_source.presses()}
                every_sample={drag_source.every_sample()}
                on_pointer={drag_source.on_pointer()}
                takes={drag_source.takes_none()}
            >
                <beui::styled::CarryFace carried={drag_source.clone()}>
                    <Card @test_id="drag.apple">
                        <Text>"Apple"</Text>
                    </Card>
                </beui::styled::CarryFace>
            </Interactive>
            <Frame
                @node_ref=&basket
                width=Size::Custom(200.0)
                height=Size::Custom(80.0)
                fill=ColorRole::Surface
                @test_id="drag.basket"
            >
                <Text>"Basket"</Text>
            </Frame>
            <Frame width=Size::Custom(200.0) height=Size::Custom(120.0)>
                <Scroll>
                    <Interactive
                        @node_ref={&drag_source_2.node()}
                        presses={drag_source_2.presses()}
                        every_sample={drag_source_2.every_sample()}
                        on_pointer={drag_source_2.on_pointer()}
                        takes={drag_source_2.takes_none()}
                    >
                        <beui::styled::CarryFace carried={drag_source_2.clone()}>
                            <Frame
                                height=Size::Custom(60.0)
                                fill=ColorRole::Surface
                                @test_id="drag.pear"
                            >
                                <List spacing=Space::Xs>
                                    <Text>"Pear"</Text>
                                    <Show value={over}>
                                        <Text>"Over a place"</Text>
                                    </Show>
                                </List>
                            </Frame>
                        </beui::styled::CarryFace>
                    </Interactive>
                    <Frame height=Size::Custom(40.0) />
                    <Frame
                        @node_ref=&bin
                        height=Size::Custom(60.0)
                        fill=ColorRole::Surface
                        @test_id="drag.box"
                    >
                        <Text>"Box"</Text>
                    </Frame>
                </Scroll>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

/// An item lifted by an `Interactive`'s `drag` and dropped on a site: the site shows what
/// is over it while carried and writes only at the release.
#[component]
pub fn CarryFixture() -> NodeId {
    let dropped = create_signal(String::from("nothing"));
    let basket = NodeRef::new();
    let site = use_drop_site(
        Func::new(|_: String| true),
        Func::new(move |_: String| {
            let rest = Rect::from_min_size(Pos2::ZERO, Vec2::new(40.0, 20.0));
            beui::drag::fixed(beui::drag::Candidate::new((), rest, basket))
        }),
        Callback::new(move |(fruit, ()): (String, ())| dropped.set(fruit)),
    );
    let report = create_memo(move || match site.over.get() {
        Some(()) => "Over basket".to_owned(),
        None => format!("Dropped {}", dropped.get()),
    });
    let drag_source = beui::styled::DragSource::new(Func::new(|_: PointerPress| {
        Some(beui::drag::Carry::new("apple".to_owned()))
    }))
    .drag(beui::styled::Drag::new())
    .build();
    view! {
        <List spacing=Space::Xl>
            <Interactive
                @node_ref={&drag_source.node()}
                presses={drag_source.presses()}
                every_sample={drag_source.every_sample()}
                on_pointer={drag_source.on_pointer()}
                takes={drag_source.takes_none()}
            >
                <beui::styled::CarryFace carried={drag_source.clone()}>
                    <Card @test_id="carry.apple">
                        <Text>"Apple"</Text>
                    </Card>
                </beui::styled::CarryFace>
            </Interactive>
            <Frame
                @node_ref=&basket
                width=Size::Custom(200.0)
                height=Size::Custom(80.0)
                fill=ColorRole::Surface
                @test_id="carry.basket"
            >
                <Text>"Basket"</Text>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
pub fn ReorderFixture() -> NodeId {
    let fruits = create_signal(vec!["apple", "banana", "cherry", "date"]);
    let report = create_memo(move || format!("Order: {}", fruits.get().join(" ")));
    let shelves = create_signal(vec![vec!["leek", "kale", "okra"], vec!["corn"]]);
    let shelved = create_memo(move || {
        shelves.with(|shelves| {
            format!(
                "Shelves: {} | {}",
                shelves[0].join(" "),
                shelves[1].join(" ")
            )
        })
    });
    let first = view! {
        <Shelf shelf=0 shelves />
    };
    let height = measured_rect(first);
    let closing = create_memo(move || {
        let length = height.get().map_or(0.0, |rect| rect.height());
        let spacing = SHELF_GAP.px();
        let full = 3.0 * SHELF_ROW + 2.0 * spacing;
        let closed = 2.0 * SHELF_ROW + spacing;
        match length {
            length if length >= full - 0.5 => "Shelf full".to_owned(),
            length if length <= closed + 0.5 => "Shelf closed".to_owned(),
            _ => "Shelf closing".to_owned(),
        }
    });
    view! {
        <List spacing=Space::Xl>
            <Frame width=Size::Custom(240.0)>
                <Reorder
                    value={fruits}
                    payload={Func::new(|fruit: &'static str| Some(fruit))}
                    text={|fruit: &'static str| fruit.to_owned()}
                    preview={|fruit: &'static str| view! {
                        <Card>
                            <Text>{fruit}</Text>
                        </Card>
                    }}
                    on_move={move |moved: ReorderMove<&'static str, &'static str>| {
                        fruits.update(|fruits| moved_to(fruits, moved.payload, moved.after));
                    }}
                >|reorder: ReorderHandle<&'static str, &'static str>|
                    <List spacing=Space::Xs>
                        <ForEach value={reorder.order} handle={reorder.rows}>|fruit: &'static str|
                            <ReorderEntry reorder item=fruit>|_: ReorderEntryHandle|
                                <Card @test_id={format!("reorder.{fruit}")}>
                                    <Text>{fruit}</Text>
                                </Card>
                            </ReorderEntry>
                        </ForEach>
                    </List>
                </Reorder>
            </Frame>
            <Text @test_id="reorder.report">{report}</Text>
            <List direction=Direction::Horizontal spacing=Space::Xl align=Align::Start>
                {first}
                <Shelf shelf=1 shelves />
                <LongList />
            </List>
            <Text>{shelved}</Text>
            <Text>{closing}</Text>
        </List>
    }
}

/// Rows a finger reorders once it has held one still, in a list that scrolls the way they move:
/// before the hold a finger scrolls the list, after it the row follows it.
#[component]
pub fn HeldReorderFixture() -> NodeId {
    let rows = create_signal((1..=12).collect::<Vec<u32>>());
    let reached = create_signal("start");
    let report = create_memo(move || {
        let order: Vec<String> = rows.with(|rows| rows.iter().map(u32::to_string).collect());
        format!("List at the {}: {}", reached.get(), order.join(" "))
    });
    view! {
        <List spacing=Space::Xs>
            <Frame width=Size::Custom(120.0) height=Size::Custom(200.0)>
                <Scroll on_change={move |at: ScrollPosition| reached.set(reach(at))}>
                    <Reorder
                        value={rows}
                        payload={Func::new(|row: u32| Some(row))}
                        text={|row: u32| format!("Row {row}")}
                        preview={|row: u32| view! {
                            <Frame
                                width=Size::Custom(120.0)
                                height=Size::Custom(SHELF_ROW)
                                fill=ColorRole::Accent
                            >
                                <Text>{format!("Row {row}")}</Text>
                            </Frame>
                        }}
                        lifts_on_long_press=true
                        on_move={move |moved: ReorderMove<u32, u32>| {
                            rows.update(|rows| moved_to(rows, moved.payload, moved.after));
                        }}
                    >|reorder: ReorderHandle<u32, u32>|
                        <List spacing=SHELF_GAP>
                            <ForEach value={reorder.order} handle={reorder.rows}>|row: u32|
                                <ReorderEntry reorder item=row>|_: ReorderEntryHandle|
                                    <Frame
                                        height=Size::Custom(SHELF_ROW)
                                        fill=ColorRole::Surface
                                        @test_id={format!("held.{row}")}
                                    >
                                        <Text>{format!("Row {row}")}</Text>
                                    </Frame>
                                </ReorderEntry>
                            </ForEach>
                        </List>
                    </Reorder>
                </Scroll>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

#[component]
fn LongList() -> NodeId {
    let rows = create_signal((1..=12).collect::<Vec<u32>>());
    let reached = create_signal("start");
    let report = create_memo(move || {
        let below = rows.with(|rows| rows.iter().position(|row| *row == 1).unwrap_or(0) >= 8);
        format!(
            "Long list at the {}, row 1 {}",
            reached.get(),
            if below {
                "below the fold"
            } else {
                "above the fold"
            }
        )
    });
    view! {
        <List spacing=Space::Xs>
            <Frame width=Size::Custom(120.0) height=Size::Custom(160.0) @test_id="long.view">
                <Scroll on_change={move |at: ScrollPosition| reached.set(reach(at))}>
                    <Reorder
                        value={rows}
                        payload={Func::new(|row: u32| Some(row))}
                        text={|row: u32| format!("Row {row}")}
                        preview={|row: u32| view! {
                            <Frame
                                width=Size::Custom(120.0)
                                height=Size::Custom(SHELF_ROW)
                                fill=ColorRole::Accent
                            >
                                <Text>{format!("Row {row}")}</Text>
                            </Frame>
                        }}
                        on_move={move |moved: ReorderMove<u32, u32>| {
                            rows.update(|rows| moved_to(rows, moved.payload, moved.after));
                        }}
                    >|reorder: ReorderHandle<u32, u32>|
                        <List spacing=SHELF_GAP>
                            <ForEach value={reorder.order} handle={reorder.rows}>|row: u32|
                                <ReorderEntry reorder item=row>|_: ReorderEntryHandle|
                                    <Frame
                                        height=Size::Custom(SHELF_ROW)
                                        fill=ColorRole::Surface
                                        @test_id={format!("long.{row}")}
                                    >
                                        <Text>{format!("Row {row}")}</Text>
                                    </Frame>
                                </ReorderEntry>
                            </ForEach>
                        </List>
                    </Reorder>
                </Scroll>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}

const SHELF_ROW: f32 = 30.0;
const SHELF_GAP: Space = Space::Xs;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Vegetable(&'static str);

fn moved_to<K: PartialEq>(keys: &mut Vec<K>, moved: K, after: Option<K>) {
    keys.retain(|key| *key != moved);
    let at = after
        .and_then(|after| keys.iter().position(|key| *key == after))
        .map_or(0, |at| at + 1);
    keys.insert(at, moved);
}

#[component]
fn Shelf(shelf: usize, shelves: Signal<Vec<Vec<&'static str>>>) -> NodeId {
    let keys = create_memo(move || {
        shelves.with(|shelves| {
            shelves[shelf]
                .iter()
                .copied()
                .map(Vegetable)
                .collect::<Vec<_>>()
        })
    });
    view! {
        <Frame width=Size::Custom(120.0) @test_id={format!("shelf.{shelf}")}>
            <Reorder
                value={keys}
                payload={Func::new(|vegetable: Vegetable| Some(vegetable))}
                accepts={Func::new(|_: Vegetable| true)}
                text={|vegetable: Vegetable| vegetable.0.to_owned()}
                preview={|vegetable: Vegetable| view! {
                    <Frame
                        width=Size::Custom(120.0)
                        height=Size::Custom(SHELF_ROW)
                        fill=ColorRole::Accent
                        @test_id="shelf.preview"
                    >
                        <Text>{vegetable.0}</Text>
                    </Frame>
                }}
                on_move={move |moved: ReorderMove<Vegetable, Vegetable>| shelves.update(|shelves| {
                    for list in shelves.iter_mut() {
                        list.retain(|vegetable| *vegetable != moved.payload.0);
                    }
                    let mut list: Vec<Vegetable> = shelves[shelf].iter().copied().map(Vegetable).collect();
                    moved_to(&mut list, moved.payload, moved.after);
                    shelves[shelf] = list.into_iter().map(|vegetable| vegetable.0).collect();
                })}
            >|reorder: ReorderHandle<Vegetable, Vegetable>|
                <List spacing=SHELF_GAP>
                    <ForEach value={reorder.order} handle={reorder.rows}>|vegetable: Vegetable|
                        <ReorderEntry reorder item=vegetable>|_: ReorderEntryHandle|
                            <Interactive focusable=true>
                                <Frame
                                    height=Size::Custom(SHELF_ROW)
                                    fill=ColorRole::Surface
                                    @test_id={format!("shelf.{}", vegetable.0)}
                                >
                                    <Text>{vegetable.0}</Text>
                                </Frame>
                            </Interactive>
                        </ReorderEntry>
                    </ForEach>
                </List>
            </Reorder>
        </Frame>
    }
}

/// Rows a finger selects by holding one and tapping others, more than fit.
#[component]
pub fn HeldSelectionFixture() -> NodeId {
    let selected = create_signal(Vec::<u32>::new());
    let report = create_memo(move || {
        let rows: Vec<String> = selected.with(|rows| rows.iter().map(u32::to_string).collect());
        match rows.is_empty() {
            true => "Selected nothing".to_owned(),
            false => format!("Selected {}", rows.join(" ")),
        }
    });
    view! {
        <List spacing=Space::Xs>
            <Frame width=Size::Custom(280.0) height=Size::Custom(230.0)>
                <Collection
                    item={|row: u32| CollectionItem {
                        label: format!("Row {row}"),
                        ..CollectionItem::default()
                    }}
                    selected={create_memo(move || selected.get())}
                    on_select={selected}
                >||
                    <Scroll>
                        <CollectionList
                            keys={(1..=8).collect::<Vec<u32>>()}
                            entry_test_id={|row: u32| format!("held.{row}")}
                        />
                    </Scroll>
                </Collection>
            </Frame>
            <Text>{report}</Text>
        </List>
    }
}
