//! Screens that must behave the same on beui's native and HTML cores, each driven by the
//! `drive -` script `src/drive/NAME.drive` (projects/be3/guides/testing_a_gui.md, 7).
//!
//! A script uses only commands both cores answer: `settle`, `pause`, `clock stop|run`, `tree`,
//! `ids`, `find TARGET [reveal|shown]`, `wait [not] TEXT`, `click` (also `double`, `right`, `middle`), `move`,
//! `down`/`up`, `drag`, `touch down|move|up` (lifting every finger at once), `wheel` (a tick is
//! 40 pixels in the browser), `type`, `key`,
//! `clipboard TEXT` (then `key ctrl+v` pastes it), `back` and `resize WxH`. Text metrics
//! differ between the cores, so a script names nodes by test id or by text the screen writes
//! itself; a screen checking a layout prints what it `measure`s in a
//! `Text`. The browser alone also answers `selection none|some`, `role ROLE NAME [STATE...]`
//! (Playwright's `getByRole`; `modal` and `inert` read Chrome's accessibility tree over CDP) and
//! `roles ROLE COUNT` and
//! `elements CSS COUNT`, for scripts that run only there (projects/be3/crates/beui-demo/drive/), and
//! `activate TARGET` (a click with no pointer events, as a screen reader's), `attribute CSS NAME VALUE|none`, `history LENGTH`, `history-state marker|none`, `loads COUNT`,
//! `reload`, `css TEXT` (adds a stylesheet, to stand in for a browser without a feature),
//! `share-sheet` (gives the page a `navigator.share` that keeps what it is handed, and reloads)
//! and `shared TEXT` (waits until it was handed TEXT), which
//! a script both cores
//! run gives as `#web COMMAND` lines (comments natively).
//!
//! The browser run's `settle` waits until no frame is wanted at once; a frame a timer will ask
//! for later (an indeterminate progress bar's tick) does not count, as natively.

use beui::primitives::*;
use beui::reactive::*;
use beui::styled;
use beui::unstyled::LayerPolicy;
use beui::unstyled::on_back;
use beui::{
    Align, Align2, CanvasView, Color, Color32, Corners, Direction, Dismiss, Extent, FontId,
    InertBelow, InsetSides, Key, KeyPress, LayerReport, Placement, PointerInput, PointerStage,
    Rect, ScrollPosition, Sides, TextCaret, TextGlyph, TextMark, Track, Vec2, Weight, vec2,
};

mod collections;
mod controls;
mod docking;
mod layers;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod presses;
mod rows;
mod surfaces;
#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use native::FixtureProgram;

const PAPER: Color32 = Color32::from_rgb(250, 250, 247);
const INK: Color32 = Color32::from_rgb(30, 30, 40);
const BLUE: Color32 = Color32::from_rgb(70, 110, 220);
const GREEN: Color32 = Color32::from_rgb(60, 170, 110);
const AMBER: Color32 = Color32::from_rgb(235, 170, 50);

fn measured_rect(node: NodeId) -> Memo<Option<Rect>> {
    create_memo(move || follow_window_rect(node))
}

fn size(rect: Option<Rect>) -> String {
    match rect {
        Some(rect) => format!("{:.0}x{:.0}", rect.width(), rect.height()),
        None => "unmeasured".to_owned(),
    }
}

#[component]
pub fn Fixture(name: String) -> Root {
    let screen = match name.as_str() {
        "frame" => view! {
            <FrameFixture />
        },
        "insets" => view! {
            <InsetsFixture />
        },
        "list" => view! {
            <ListFixture />
        },
        "stretch" => view! {
            <StretchFixture />
        },
        "wrapping" => view! {
            <WrappingFixture />
        },
        "text" => view! {
            <TextFixture />
        },
        "blank" => view! {
            <BlankFixture />
        },
        "focus" => view! {
            <FocusFixture />
        },
        "interactive" => view! {
            <InteractiveFixture />
        },
        "threshold" => view! {
            <ThresholdFixture />
        },
        "host" => view! {
            <HostFixture />
        },
        "offset" => view! {
            <OffsetFixture />
        },
        "offset_moved" => view! {
            <MovedOffsetFixture />
        },
        "rows_missing" => view! {
            <RowsMissingFixture />
        },
        "filtered" => view! {
            <FilteredFixture />
        },
        "followed_reveal" => view! {
            <FollowedRevealFixture />
        },
        "virtual_list" => view! {
            <VirtualListFixture />
        },
        "virtual_handle" => view! {
            <VirtualHandleFixture />
        },
        "paste" => view! {
            <PasteFixture />
        },
        "nested_paste" => view! {
            <NestedPasteFixture />
        },
        "share" => view! {
            <ShareFixture />
        },
        "text_hooks" => view! {
            <TextHooksFixture />
        },
        "back" => view! {
            <BackFixture />
        },
        "canvas" => view! {
            <CanvasFixture />
        },
        "canvas_scrolled" => view! {
            <CanvasScrolledFixture />
        },
        "own_place" => view! {
            <OwnPlaceFixture />
        },
        "overlay" => view! {
            <OverlayFixture />
        },
        "covering" => view! {
            <CoveringFixture />
        },
        "portal" => view! {
            <PortalFixture />
        },
        "layer_reports" => view! {
            <LayerReportsFixture />
        },
        "modal_escape" => view! {
            <ModalEscapeFixture />
        },
        "stack_ties" => view! {
            <StackTiesFixture />
        },
        "nested_stack_ties" => view! {
            <NestedStackTiesFixture />
        },
        "document_order" => view! {
            <DocumentOrderFixture />
        },
        "editing" => view! {
            <EditingFixture />
        },
        "text_item" => view! {
            <TextItemFixture />
        },
        "text_link" => view! {
            <controls::TextLinkFixture />
        },
        "text_gap" => view! {
            <TextGapFixture />
        },
        "text_lines" => view! {
            <TextLines />
        },
        "text_rule" => view! {
            <controls::TextRuleFixture />
        },
        "text_moved" => view! {
            <controls::TextMovedFixture />
        },
        "text_input" => view! {
            <TextInputFixture />
        },
        "buttons" => view! {
            <controls::ButtonsFixture />
        },
        "toggles" => view! {
            <controls::TogglesFixture />
        },
        "choices" => view! {
            <controls::ChoicesFixture />
        },
        "menus" => view! {
            <controls::MenusFixture />
        },
        "long_menus" => view! {
            <controls::LongMenusFixture />
        },
        "popups" => view! {
            <controls::PopupsFixture />
        },
        "described" => view! {
            <controls::DescribedFixture />
        },
        "fields" => view! {
            <controls::FieldsFixture />
        },
        "dialogs" => view! {
            <layers::DialogsFixture />
        },
        "toasts" => view! {
            <layers::ToastsFixture />
        },
        "narrow_toast" => view! {
            <layers::NarrowToastFixture />
        },
        "palette" => view! {
            <layers::PaletteFixture />
        },
        "tree" => view! {
            <collections::TreeFixture />
        },
        "table" => view! {
            <collections::TableFixture />
        },
        "dates" => view! {
            <collections::DatesFixture />
        },
        "rows" => view! {
            <rows::RowsFixture />
        },
        "scroll" => view! {
            <rows::ScrollFixture />
        },
        "scroll_chain" => view! {
            <rows::ScrollChainFixture />
        },
        "wheel_latch" => view! {
            <rows::WheelLatchFixture />
        },
        "drags" => view! {
            <presses::DragsFixture />
        },
        "press" => view! {
            <presses::PressFixture />
        },
        "swipe_row" => view! {
            <rows::SwipeRowFixture />
        },
        "list_items" => view! {
            <controls::ListItemsFixture />
        },
        "layered_text" => view! {
            <controls::LayeredTextFixture />
        },
        "covered_scroll" => view! {
            <rows::CoveredScrollFixture />
        },
        "glided_reveal" => view! {
            <GlidedRevealFixture />
        },
        "reveal" => view! {
            <rows::RevealFixture />
        },
        "virtual_anchor" => view! {
            <rows::VirtualAnchorFixture />
        },
        "drag" => view! {
            <rows::DragFixture />
        },
        "carry" => view! {
            <rows::CarryFixture />
        },
        "reorder" => view! {
            <rows::ReorderFixture />
        },
        "held_reorder" => view! {
            <rows::HeldReorderFixture />
        },
        "held_selection" => view! {
            <rows::HeldSelectionFixture />
        },
        "text_area" => view! {
            <controls::TextAreaFixture />
        },
        "pan_zoom" => view! {
            <surfaces::PanZoomFixture />
        },
        "time_list" => view! {
            <surfaces::TimeListFixture />
        },
        "back_slide" => view! {
            <surfaces::BackSlideFixture />
        },
        "floating" => view! {
            <surfaces::FloatingFixture />
        },
        "stack" => view! {
            <surfaces::StackFixture />
        },
        "pointer_lock" => view! {
            <surfaces::PointerLockFixture />
        },
        "toolbar" => view! {
            <surfaces::ToolbarFixture />
        },
        "progress" => view! {
            <surfaces::ProgressFixture />
        },
        "sheet" => view! {
            <surfaces::SheetFixture />
        },
        "picture" => view! {
            <surfaces::PictureFixture />
        },
        "docking" | "docking_keys" => view! {
            <docking::DockingFixture />
        },
        other => {
            let message = format!("No fixture is named {other}");
            view! {
                <Text color={INK}>{message}</Text>
            }
        }
    };
    view! {
        <Root title="beui shared tests" clear_color={PAPER}>
            <Frame align={Align2::START} padding={Sides::all(16.0)}>{screen}</Frame>
        </Root>
    }
}

#[component]
fn Button(id: &'static str, label: &'static str, on_click: Callback<()>) -> NodeId {
    let press = beui::styled::Press::new().on_click(on_click);
    view! {
        <Interactive
            @test_id={id}
            focusable=true
            presses={press.presses()}
            on_pointer={press.on_pointer()}
        >
            <Frame fill={AMBER} padding={Sides::symmetric(12.0, 6.0)} radius={Corners::all(4.0)}>
                <Text color={INK}>{label}</Text>
            </Frame>
        </Interactive>
    }
}

#[component]
fn FrameFixture() -> NodeId {
    let wide = create_signal(false);
    let inner = view! {
        <Frame
            width={move || Extent::px(if wide.get() { 100.0 } else { 50.0 })}
            height=20.0
            fill={GREEN}
        />
    };
    let outer = view! {
        <Frame
            @test_id="frame.outer"
            width=200.0
            height=80.0
            padding={Sides::all(10.0)}
            align={Align2::all(Align::End)}
            fill={BLUE}
        >
            {inner}
        </Frame>
    };
    let inner_rect = measured_rect(inner);
    let outer_rect = measured_rect(outer);
    let report = create_memo(move || match (inner_rect.get(), outer_rect.get()) {
        (Some(inner), Some(outer)) => format!(
            "Inner {} at {:.0},{:.0}",
            size(Some(inner)),
            inner.min.x - outer.min.x,
            inner.min.y - outer.min.y
        ),
        _ => "Inner unmeasured".to_owned(),
    });
    let shaped = |width: Extent| {
        let (strip, inside) = (NodeRef::new(), NodeRef::new());
        let built = view! {
            <Frame @node_ref=&strip width={Extent::at_most(200.0)} clip=true>
                <Frame width height={Extent::at_least(10.0)} aspect_ratio={Some(100.0)}>
                    <Frame @node_ref=&inside fill={AMBER} />
                </Frame>
            </Frame>
        };
        let (strip, inside) = (measured_rect(strip.get()), measured_rect(inside.get()));
        let report = create_memo(move || match (strip.get(), inside.get()) {
            (Some(strip), Some(inside)) => format!(
                "Strip {} holds {} at {:.0}",
                size(Some(strip)),
                size(Some(inside)),
                inside.min.x - strip.min.x
            ),
            _ => "Strip unmeasured".to_owned(),
        });
        view! {
            <List spacing=2.0 align={Align::Start}>
                {built}
                <Text color={INK}>{report}</Text>
            </List>
        }
    };
    view! {
        <List spacing=12.0>
            {outer}
            <Text color={INK}>{report}</Text>
            {shaped(Extent::INTRINSIC)}
            {shaped(Extent::at_most(500.0))}
            <Button
                id="frame.grow"
                label="Grow"
                on_click={move || wide.set(!wide.get_untracked())}
            />
        </List>
    }
}

/// Frames that take the insets they are offered, by where each is in a card 200 wide: over
/// both sides in the middle of its list, the top too as the first, and so on. The report says
/// where each is in the card, and how much the one told of it takes.
#[component]
fn InsetsFixture() -> NodeId {
    let wide = create_signal(false);
    let lead = create_signal(false);
    let filled = create_signal(false);
    let taken = create_signal(Sides::ZERO);
    let taken_report = create_memo(move || {
        let Sides {
            left,
            top,
            right,
            bottom,
        } = taken.get();
        format!("Taken {left} {top} {right} {bottom}")
    });
    let filled_report = create_memo(move || format!("Filled {}", filled.get()));
    let refs = [(); 8].map(|()| NodeRef::new());
    let [card, first, middle, half, nested, row, cell, last] = refs;
    view! {
        <List direction={Direction::Horizontal} align={Align::Start} spacing=12.0>
            <Frame
                @node_ref=&card
                width=200.0
                padding={move || Sides::all(if wide.get() { 20.0 } else { 10.0 })}
                fill={PAPER}
            >
                <List spacing=6.0>
                    <Frame height=8.0 fill={GREEN} collapsed={move || !lead.get()} />
                    <Frame
                        @node_ref=&first
                        takes_insets={InsetSides::ALL}
                        on_insets={taken}
                        height=30.0
                        fill={BLUE}
                    />
                    <Frame
                        @node_ref=&middle
                        takes_insets={InsetSides::HORIZONTAL}
                        height=20.0
                        fill={BLUE}
                    />
                    <Frame
                        @node_ref=&half
                        takes_insets={InsetSides::ALL}
                        width={Extent::fraction(0.5)}
                        height=20.0
                        fill={BLUE}
                    />
                    <Frame padding={Sides::all(5.0)}>
                        <Frame
                            @node_ref=&nested
                            takes_insets={InsetSides::ALL}
                            height=20.0
                            fill={BLUE}
                        />
                    </Frame>
                    <Frame
                        padding={Sides::all(5.0)}
                        fill={move || if filled.get() { Color::from(GREEN) } else { Color::TRANSPARENT }}
                    >
                        <Frame
                            @node_ref=&row
                            takes_insets={InsetSides::ALL}
                            height=20.0
                            fill={BLUE}
                        />
                    </Frame>
                    <Grid columns={vec![Track::Fraction(1.0), Track::Fraction(1.0)]}>
                        <Frame height=20.0 fill={GREEN} />
                        <Frame @node_ref=&cell takes_insets={InsetSides::ALL} fill={BLUE} />
                    </Grid>
                    <List direction={Direction::Horizontal} spacing=6.0>
                        <ListItem grow=1.0>
                            <Frame height=20.0 fill={GREEN} />
                        </ListItem>
                        <ListItem grow=1.0>
                            <Frame
                                @node_ref=&last
                                takes_insets={InsetSides::ALL}
                                height=30.0
                                fill={BLUE}
                            />
                        </ListItem>
                    </List>
                </List>
            </Frame>
            <List spacing=6.0>
                <InsetReport name="First" card=card frame=first />
                <InsetReport name="Middle" card=card frame=middle />
                <InsetReport name="Half" card=card frame=half />
                <InsetReport name="Nested" card=card frame=nested />
                <InsetReport name="Row" card=card frame=row />
                <InsetReport name="Cell" card=card frame=cell />
                <InsetReport name="Last" card=card frame=last />
                <Text color={INK}>{taken_report}</Text>
                <Text color={INK}>{filled_report}</Text>
                <Button
                    id="insets.wide"
                    label="Wide"
                    on_click={move || wide.set(!wide.get_untracked())}
                />
                <Button
                    id="insets.lead"
                    label="Lead"
                    on_click={move || lead.set(!lead.get_untracked())}
                />
                <Button
                    id="insets.fill"
                    label="Fill"
                    on_click={move || filled.set(!filled.get_untracked())}
                />
            </List>
        </List>
    }
}

/// Where `frame` is in `card`: "First 0,0 to 200,30 of 200x250".
#[component]
fn InsetReport(name: &'static str, card: NodeRef, frame: NodeRef) -> NodeId {
    let (card, frame) = (measured_rect(card.get()), measured_rect(frame.get()));
    let report = create_memo(move || match (card.get(), frame.get()) {
        (Some(card), Some(frame)) => format!(
            "{name} {:.0},{:.0} to {:.0},{:.0} of {}",
            frame.min.x - card.min.x,
            frame.min.y - card.min.y,
            frame.max.x - card.min.x,
            frame.max.y - card.min.y,
            size(Some(card))
        ),
        _ => format!("{name} unmeasured"),
    });
    view! {
        <Text color={INK}>{report}</Text>
    }
}

#[component]
fn StretchFixture() -> NodeId {
    let bar = view! {
        <Frame width={Extent::fraction(0.25)} height=20.0 fill={GREEN} />
    };
    let full = view! {
        <Frame height=20.0 fill={BLUE} />
    };
    let column = view! {
        <Frame width=200.0>
            <List spacing=10.0>{bar}{full}</List>
        </Frame>
    };
    let bar_rect = measured_rect(bar);
    let full_rect = measured_rect(full);
    let column_rect = measured_rect(column);
    let report = create_memo(
        move || match (bar_rect.get(), full_rect.get(), column_rect.get()) {
            (Some(bar), Some(full), Some(column)) => format!(
                "Bar {} at {:.0} beside {}",
                size(Some(bar)),
                bar.min.x - column.min.x,
                size(Some(full))
            ),
            _ => "Bar unmeasured".to_owned(),
        },
    );
    view! {
        <List spacing=12.0>
            {column}
            <Text color={INK}>{report}</Text>
        </List>
    }
}

/// A growing child in a wrapping row 100 wide before one 50 wide, and what it says of the two:
/// how wide the first is and where the second starts.
#[component]
fn WrappingRow(grown: Child, #[prop(default = 0.0)] min: f32, name: &'static str) -> NodeId {
    let next = view! {
        <Frame width=50.0 height=20.0 fill={BLUE} />
    };
    let grown_rect = measured_rect(grown);
    let next_rect = measured_rect(next);
    let report = create_memo(move || match (grown_rect.get(), next_rect.get()) {
        (Some(grown), Some(next)) => {
            let place = match next.min.y >= grown.max.y {
                true => "below",
                false => "beside",
            };
            let along = next.min.x - grown.min.x;
            format!(
                "{name} {:.0} wide, next {place} at {along:.0}",
                grown.width()
            )
        }
        _ => format!("{name} unmeasured"),
    });
    view! {
        <List spacing=4.0>
            <Frame width=100.0>
                <List direction=Direction::Horizontal wrap=true align=Align::Start spacing=10.0>
                    <ListItem grow=1.0 min>{grown}</ListItem>
                    {next}
                </List>
            </Frame>
            <Text color={INK}>{report}</Text>
        </List>
    }
}

#[component]
fn WrappingFixture() -> NodeId {
    let held = || {
        view! {
            <List direction=Direction::Horizontal spacing=0.0>
                <Frame width=60.0 height=20.0 fill={GREEN} />
            </List>
        }
    };
    let long = view! {
        <Text color={INK}>"words that are together far longer than the row they are in"</Text>
    };
    view! {
        <List spacing=12.0>
            <WrappingRow name="Held" grown={held()} />
            <WrappingRow name="Least" grown={held()} min=30.0 />
            <WrappingRow name="Long" grown={long} />
        </List>
    }
}

#[component]
fn ListFixture() -> NodeId {
    let rows = create_signal(vec![1_u32, 2, 3]);
    let list = view! {
        <List @test_id="list.rows" spacing=10.0>
            <ForEach value={rows}>|row: u32|
                <Frame width=160.0 height=20.0 fill={GREEN} @test_id={format!("list.row{row}")} />
            </ForEach>
        </List>
    };
    let measured = measured_rect(list);
    let report =
        create_memo(move || format!("Rows {} in {}", rows.with(Vec::len), size(measured.get())));
    let shares = [50.0, 10.0].map(|height| {
        view! {
            <List spacing=0.0>
                <Frame width=160.0 height={height} fill={GREEN} />
            </List>
        }
    });
    let heights = shares.map(measured_rect);
    let shared = create_memo(move || {
        let [full, spare] = heights.map(|rect| rect.get().map_or(0.0, |rect| rect.height()));
        format!("Shares {full:.0} {spare:.0}")
    });
    view! {
        <List spacing=12.0>
            {list}
            <Text color={INK}>{report}</Text>
            <Frame height=80.0>
                <List spacing=0.0>
                    <ListItem grow=1.0 whole=true>{shares[0]}</ListItem>
                    <ListItem grow=1.0 whole=true>{shares[1]}</ListItem>
                </List>
            </Frame>
            <Text color={INK}>{shared}</Text>
            <Button
                id="list.add"
                label="Add a row"
                on_click={move || rows.update(|rows| rows.push(rows.len() as u32 + 1))}
            />
            <Button
                id="list.reverse"
                label="Reverse"
                on_click={move || rows.update(|rows| rows.reverse())}
            />
        </List>
    }
}

#[component]
fn TextFixture() -> NodeId {
    let last = create_signal("italic".to_owned());
    let count = create_signal(0_u32);
    let counted = create_memo(move || format!("Count {}", count.get()));
    view! {
        <List spacing=12.0>
            <Text color={INK} @test_id="text.styled">
                "Plain, "
                <Span weight={Some(Weight::Bold)}>"bold"</Span>
                " and "
                <Span italic={Some(true)}>{last}</Span>
            </Text>
            <Text color={INK}>{counted}</Text>
            <Button
                id="text.change"
                label="Change"
                on_click={move || {
                    last.set("underlined".to_owned());
                    count.set(count.get_untracked() + 1);
                }}
            />
        </List>
    }
}

const BLANK_LINE: &str = "afdjnafndjsk fadsnjknjafkdsl nfjakdjnklafds njafdnjlkafds njkafdsnjlkafds njkafdnjlkfads jnkafldsnlj a";

/// A line in a frame exactly as wide as its words, then a `Blank` with a glyph over it, which
/// must hang past the line's end rather than wrap the last word: the screen says whether the
/// wrapped line is as tall as the unwrapped one. In the browser it also says whether the blank's
/// box, which a mark over it fills, is as tall as its line and as wide as it was asked, and
/// whether the glyph over it sits on the line.
#[component]
fn BlankFixture() -> NodeId {
    let free = view! {
        <Text color={INK} overflow={beui::Overflow::Visible}>{BLANK_LINE}</Text>
    };
    let free_rect = measured_rect(free);
    let glyph = vec![TextGlyph::new(
        BLANK_LINE.len()..BLANK_LINE.len() + 1,
        "\u{23ce}",
        FontId::proportional(14.0),
        BLUE,
    )];
    let fitted = view! {
        <Text color={INK} glyphs={glyph} @test_id="blank.text">
            {BLANK_LINE}
            <Blank width=BLANK_WIDTH />
        </Text>
    };
    let fitted_rect = measured_rect(fitted);
    let narrower = view! {
        <Text color={INK}>
            {BLANK_LINE}
            <Blank width=BLANK_WIDTH />
        </Text>
    };
    let narrower_rect = measured_rect(narrower);
    let report =
        create_memo(
            move || match (free_rect.get(), fitted_rect.get(), narrower_rect.get()) {
                (Some(free), Some(fitted), Some(narrower)) => {
                    let hangs = match free.height() == fitted.height() {
                        true => "Blank hangs",
                        false => "Blank wraps",
                    };
                    let wraps = match narrower.height() > free.height() {
                        true => "narrower wraps",
                        false => "narrower fits",
                    };
                    format!("{hangs}, {wraps}")
                }
                _ => "Blank unmeasured".to_owned(),
            },
        );
    // `free` sits across a row, so it is measured at its own width, not the column's.
    let width = move |less: f32| {
        move || Extent::px(free_rect.get().map_or(0.0, |rect| rect.width()) - less)
    };
    let boxed = create_memo(move || {
        let _laid_out = fitted_rect.get();
        blank_box()
    });
    // A blank with no font of its own is the text's width whatever font the text changes to.
    let large = create_signal(false);
    let grown_size = move || if large.get() { 24.0 } else { 14.0 };
    let grown_font = move || FontId::proportional(grown_size());
    let grown = view! {
        <Text color={INK} font={grown_font} @test_id="blank.grown">
            "Grows"
            <Blank width=BLANK_WIDTH />
        </Text>
    };
    let grown_rect = measured_rect(grown);
    let grown_box = create_memo(move || {
        let _laid_out = grown_rect.get();
        format!("{} in {} pixel text", grown_blank_width(), grown_size())
    });
    view! {
        <List spacing=12.0>
            <List direction={Direction::Horizontal} spacing=0.0>{free}</List>
            <Frame width={width(0.0)}>{fitted}</Frame>
            <Frame width={width(4.0)}>{narrower}</Frame>
            <Text color={INK}>{report}</Text>
            <Text color={INK}>{boxed}</Text>
            {grown}
            <Button id="blank.grow" label="Grow" on_click={move || large.set(true)} />
            <Text color={INK}>{grown_box}</Text>
        </List>
    }
}

const BLANK_WIDTH: f32 = 14.0;

/// What the browser drew for the blank in `BlankFixture`.
#[cfg(target_arch = "wasm32")]
fn blank_box() -> String {
    web::blank_box(BLANK_WIDTH)
}

#[cfg(not(target_arch = "wasm32"))]
fn blank_box() -> String {
    "Blank box drawn natively".to_owned()
}

/// What the browser drew for the blank in the text whose font `BlankFixture` changes.
#[cfg(target_arch = "wasm32")]
fn grown_blank_width() -> String {
    web::grown_blank_width(BLANK_WIDTH)
}

#[cfg(not(target_arch = "wasm32"))]
fn grown_blank_width() -> String {
    "Grown blank drawn natively".to_owned()
}

#[component]
fn FocusFixture() -> NodeId {
    let focused = create_signal("none");
    let focus_on = move |name: &'static str| {
        move |now: bool| {
            if now {
                focused.set(name);
            } else if focused.get_untracked() == name {
                focused.set("none");
            }
        }
    };
    let report = create_memo(move || format!("Focused {}", focused.get()));
    // `asked` is what the third square's `focused` asks; Escape on any square stops asking.
    let asked = create_signal(false);
    let asked_report = create_memo(move || match asked.get() {
        true => "Asked on".to_owned(),
        false => "Asked off".to_owned(),
    });
    let stop_asking = move |press: KeyPress| {
        let stop = press.pressed && press.key == Key::Escape;
        if stop {
            asked.set(false);
        }
        stop
    };
    let press = beui::styled::Press::new().on_click(move || asked.set(true));
    view! {
        <List spacing=12.0>
            <List direction={Direction::Horizontal} spacing=12.0>
                <Interactive
                    @test_id="focus.first"
                    focusable=true
                    on_key={stop_asking}
                    on_focus_change={focus_on("first")}
                >
                    <Frame width=80.0 height=40.0 fill={BLUE} />
                </Interactive>
                <Interactive
                    @test_id="focus.second"
                    focusable=true
                    on_key={stop_asking}
                    on_focus_change={focus_on("second")}
                >
                    <Frame width=80.0 height=40.0 fill={GREEN} />
                </Interactive>
                <Interactive
                    @test_id="focus.asked"
                    focusable=true
                    focused={asked}
                    on_key={stop_asking}
                    on_focus_change={focus_on("asked")}
                >
                    <Frame width=80.0 height=40.0 fill={Color32::from_rgb(200, 80, 80)} />
                </Interactive>
                <Interactive
                    @test_id="focus.ask"
                    presses={press.presses()}
                    on_pointer={press.on_pointer()}
                >
                    <Frame width=80.0 height=40.0 fill={INK} />
                </Interactive>
            </List>
            <Interactive press_focus=false>
                <List direction={Direction::Horizontal} spacing=12.0>
                    <Interactive
                        @test_id="focus.tool"
                        focusable=true
                        on_focus_change={focus_on("tool")}
                    >
                        <Frame width=80.0 height=40.0 fill={BLUE} />
                    </Interactive>
                    <Interactive
                        @test_id="focus.field"
                        focusable=true
                        on_text={|_: String| {}}
                        on_focus_change={focus_on("field")}
                    >
                        <Frame width=80.0 height=40.0 fill={GREEN} />
                    </Interactive>
                </List>
            </Interactive>
            <Text color={INK}>{report}</Text>
            <Text color={INK}>{asked_report}</Text>
        </List>
    }
}

#[component]
fn TextHooksFixture() -> NodeId {
    let texts = NodeRef::new();
    let rows = NodeRef::new();
    let chosen = NodeRef::new();
    let read = create_signal(String::from("Hooks unread"));
    let keys: Vec<u32> = (0..100).collect();
    view! {
        <List spacing=12.0>
            <Frame @node_ref=&texts>
                <List spacing=4.0>
                    <Text color={INK}>"Alpha"</Text>
                    <Text color={INK}>""</Text>
                    <Text color={INK}>"Beta"</Text>
                </List>
            </Frame>
            <Frame width=160.0 height=100.0>
                <Offset>
                    <VirtualList @node_ref=&rows value={keys} item_size=20.0>|row: ReadSignal<u32>|
                        <Frame height=20.0 fill={BLUE}>
                            <Text color={PAPER}>
                                {create_memo(move || format!("Item {}", row.get()))}
                            </Text>
                        </Frame>
                    </VirtualList>
                </Offset>
            </Frame>
            <Button
                id="text_hooks.read"
                label="Read hooks"
                on_click={move || {
                    let found = texts
                        .get()
                        .texts_within()
                        .iter()
                        .map(TreeNode::text)
                        .collect::<Vec<_>>()
                        .join(",");
                    let offset = rows.get().row_offset(&3_u32);
                    read.set(format!("Texts {found} row 3 at {offset:?}"));
                }}
            />
            <Text color={INK}>{read}</Text>
            <Text @node_ref=&chosen @test_id="text_hooks.chosen" color={INK}>
                "Hello "
                <Span
                    background={Some(beui::SpanBackground {
                        color: PAPER.into(),
                        radius: 3.0,
                        outset: Vec2::ZERO,
                    })}
                >
                    "world"
                </Span>
            </Text>
            <Button
                id="text_hooks.select"
                label="Select world"
                on_click={move || {
                    let text = chosen.get();
                    text.set_text_selection(Some((6..11, BLUE.into())));
                    text.set_text_selection_handles(vec![
                        (6, beui::CaretHandle::Start, BLUE.into()),
                        (11, beui::CaretHandle::End, BLUE.into()),
                    ]);
                }}
            />
            <Button
                id="text_hooks.clear"
                label="Clear selection"
                on_click={move || {
                    let text = chosen.get();
                    text.set_text_selection(None);
                    text.set_text_selection_handles(Vec::new());
                }}
            />
        </List>
    }
}

#[component]
fn PasteFixture() -> NodeId {
    let pasted = create_signal(String::from("nothing"));
    let report = create_memo(move || format!("Pasted {}", pasted.get()));
    let target = NodeRef::new();
    on_paste(
        target,
        vec!["text/html".to_owned(), "text/plain".to_owned()],
        move |clip: beui::ClipItem| {
            pasted.set(format!(
                "{} {}",
                clip.format,
                String::from_utf8_lossy(&clip.data)
            ));
        },
    );
    view! {
        <List spacing=12.0>
            <Interactive @node_ref=&target @test_id="paste.target" focusable=true ime=true>
                <Frame width=160.0 height=30.0 fill={BLUE} />
            </Interactive>
            <Text color={INK}>{report}</Text>
        </List>
    }
}

/// Paste listeners around the focus: the nearest that takes the clip's format hears it, and
/// one gone hears nothing.
#[component]
fn NestedPasteFixture() -> NodeId {
    let heard = create_signal(String::from("nothing"));
    let report = create_memo(move || format!("Heard {}", heard.get()));
    let (outer, near, far) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    let hear = move |who: &'static str| {
        move |clip: beui::ClipItem| {
            heard.set(format!(
                "{who} {} {}",
                clip.format,
                String::from_utf8_lossy(&clip.data)
            ));
        }
    };
    on_paste(outer, vec!["text/plain".to_owned()], hear("outer"));
    on_paste(far, vec!["text/html".to_owned()], hear("far"));
    let kept = create_signal(true);
    let typed = create_signal(String::new());
    let field = create_memo(move || format!("Typed {}", typed.get()));
    view! {
        <Frame @node_ref=&outer>
            <List spacing=12.0>
                <Show value={kept}>||
                    <NearListener at={near} on_paste={hear("near")} />
                </Show>
                <Frame @node_ref=&near>
                    <List spacing=12.0>
                        <Interactive @test_id="paste.nested.near" focusable=true ime=true>
                            <Frame width=160.0 height=30.0 fill={BLUE} />
                        </Interactive>
                        <Frame width=240.0>
                            <beui::styled::TextInput
                                @test_id="paste.nested.field"
                                value={typed}
                                label="Field"
                            />
                        </Frame>
                    </List>
                </Frame>
                <Frame @node_ref=&far>
                    <Interactive @test_id="paste.nested.far" focusable=true ime=true>
                        <Frame width=160.0 height=30.0 fill={BLUE} />
                    </Interactive>
                </Frame>
                <Button
                    id="paste.nested.drop"
                    label="Drop the near listener"
                    on_click={Callback::new(move |()| {
                        kept.set(false);
                        heard.set("nothing".to_owned());
                    })}
                />
                <Text color={INK}>{report}</Text>
                <Text color={INK}>{field}</Text>
            </List>
        </Frame>
    }
}

/// A listener for plain text on `at`, for as long as it is built.
#[component]
fn NearListener(at: NodeRef, on_paste: Callback<beui::ClipItem>) -> NodeId {
    beui::reactive::on_paste(
        at,
        vec!["text/plain".to_owned()],
        move |clip: beui::ClipItem| on_paste.call(clip),
    );
    view! {
        <Frame />
    }
}

#[component]
fn ShareFixture() -> NodeId {
    let sheet = use_share_sheet();
    let report = create_memo(move || match sheet.get() {
        true => "A share sheet".to_owned(),
        false => "No share sheet".to_owned(),
    });
    view! {
        <List spacing=12.0>
            <Text color={INK}>{report}</Text>
            <Show value={sheet}>||
                <Button
                    id="share.button"
                    label="Share"
                    on_click={Callback::new(|()| share(be_lib_window_system::clip::Clip::text("https://be3.example/invite")))}
                />
            </Show>
        </List>
    }
}

#[component]
fn BackFixture() -> NodeId {
    let catching = create_signal(false);
    let backs = create_signal(0_u32);
    let report = create_memo(move || format!("Backs {}", backs.get()));
    on_back(catching, move |gesture: beui::BackGesture| {
        if gesture == beui::BackGesture::Invoked {
            backs.update(|backs| *backs += 1);
        }
    });
    view! {
        <List spacing=12.0>
            <beui::styled::Checkbox label="Catch back" checked={catching} />
            <Text color={INK}>{report}</Text>
        </List>
    }
}

#[component]
fn InteractiveFixture() -> NodeId {
    let clicks = create_signal(0_u32);
    let pressed = create_signal(String::from("nothing"));
    let typed = create_signal(String::new());
    let clicked = create_memo(move || format!("Clicked {}", clicks.get()));
    let keys = create_memo(move || format!("Pressed {}", pressed.get()));
    let text = create_memo(move || format!("Typed {}", typed.get()));
    // What a press tells its `Interactive`, in order: both cores arm it (`active`) before
    // `on_press`, so `on_press` reads it active.
    let heard = create_signal(Vec::<&'static str>::new());
    let active = create_signal(false);
    let order = create_memo(move || format!("Heard {}", heard.get().join(" ")));
    let press = beui::styled::Press::new().on_press(move |_: beui::PointerPress| {
        let word = if active.get_untracked() {
            "press-active"
        } else {
            "press-idle"
        };
        heard.update(|heard| heard.push(word));
    });
    let gesture = press.on_pressed_change(move |on: bool| {
        active.set(on);
        heard.update(|heard| heard.push(if on { "armed" } else { "released" }));
    });
    view! {
        <List spacing=12.0>
            <Button
                id="interactive.count"
                label="Count"
                on_click={move || clicks.set(clicks.get_untracked() + 1)}
            />
            <Text color={INK}>{clicked}</Text>
            <Interactive
                @test_id="interactive.keys"
                focusable=true
                on_key={move |press: KeyPress| {
                    if press.pressed {
                        pressed.set(format!("{:?}", press.key));
                    }
                    false
                }}
            >
                <Frame width=160.0 height=30.0 fill={BLUE} />
            </Interactive>
            <Text color={INK}>{keys}</Text>
            <Interactive
                @test_id="interactive.typing"
                focusable=true
                ime=true
                on_text={move |text: String| typed.update(|typed| typed.push_str(&text))}
            >
                <Frame width=160.0 height=30.0 fill={GREEN} />
            </Interactive>
            <Text color={INK}>{text}</Text>
            <Interactive
                presses={gesture.presses()}
                on_pointer={gesture.on_pointer()}
                @test_id="interactive.order"
            >
                <Frame width=160.0 height=30.0 fill={BLUE} />
            </Interactive>
            <Text color={INK}>{order}</Text>
        </List>
    }
}

/// The drag threshold: a press moved less than it and let go only clicks, and one moved past
/// it drags first at the point that crossed it.
#[component]
fn ThresholdFixture() -> NodeId {
    let clicks = create_signal(0_u32);
    let drags = create_signal(0_u32);
    let first = create_signal(None::<beui::Pos2>);
    let report = create_memo(move || {
        let first = first.get().map_or_else(
            || "nowhere".to_owned(),
            |at| format!("{:.0},{:.0}", at.x, at.y),
        );
        format!(
            "Clicked {}, dragged {}, first at {first}",
            clicks.get(),
            drags.get()
        )
    });
    let press = beui::styled::Press::new()
        .on_press(move |_: beui::PointerPress| first.set(None))
        .on_click(move || clicks.set(clicks.get_untracked() + 1));
    let gesture = beui::styled::Drag::new()
        .on_drag(move |press: beui::PointerPress| {
            drags.set(drags.get_untracked() + 1);
            if first.get_untracked().is_none() {
                first.set(Some(press.local));
            }
        })
        .press(press);
    view! {
        <List spacing=12.0>
            <Interactive
                presses={gesture.presses()}
                on_pointer={gesture.on_pointer()}
                @test_id="threshold.pad"
            >
                <Frame width=200.0 height=100.0 fill={BLUE} />
            </Interactive>
            <Text color={INK}>{report}</Text>
        </List>
    }
}

/// Control flow in slots that take one node, held by a host node: it is placed as its child
/// would be (a share of a row, a shrunk share, a grid span), and swaps while its child is
/// pressed (and so captures the pointer and takes focus), dragged or hovered.
#[component]
fn HostFixture() -> NodeId {
    let swapped = create_signal(false);
    let swaps = create_signal(0_u32);
    let swap = move || {
        swapped.set(!swapped.get_untracked());
        swaps.set(swaps.get_untracked() + 1);
    };
    let hovered = create_signal(false);
    let plain = view! {
        <Frame height=20.0 fill={BLUE} />
    };
    let press = beui::styled::Press::new().on_press(move |_: beui::PointerPress| swap());
    let gesture = beui::styled::Drag::new().on_drag(move |_: beui::PointerPress| swap());
    let hosted: NodeId = into_child(view! {
        <Show
            value={swapped}
            fallback={move || view! {
                <Interactive
                    @test_id="host.first"
                    focusable=true
                    presses={press.presses()}
                    on_pointer={press.on_pointer()}
                >
                    <Frame height=20.0 fill={GREEN} />
                </Interactive>
            }}
        >
            <Interactive
                presses={gesture.presses()}
                on_pointer={gesture.on_pointer()}
                @test_id="host.second"
            >
                <Frame height=20.0 fill={AMBER} />
            </Interactive>
        </Show>
    });
    let shrunk_plain = view! {
        <Frame width=200.0 height=20.0 fill={BLUE} />
    };
    let shrunk_hosted: NodeId = into_child(view! {
        <Show
            value={swapped}
            fallback={|| view! {
                <Frame width=200.0 height=20.0 fill={GREEN} />
            }}
        >
            <Frame width=200.0 height=20.0 fill={AMBER} />
        </Show>
    });
    let cell_plain = view! {
        <Frame height=20.0 fill={BLUE} />
    };
    let cell_hosted: NodeId = into_child(view! {
        <Show
            value={hovered}
            fallback={move || view! {
                <Interactive
                    @test_id="host.cell"
                    on_hover_change={move |over: bool| if over { hovered.set(true) }}
                >
                    <Frame height=20.0 fill={GREEN} />
                </Interactive>
            }}
        >
            <Frame @test_id="host.hovered" height=20.0 fill={AMBER} />
        </Show>
    });
    let press = beui::styled::Press::new().on_press(move |_: beui::PointerPress| swap());
    let wrapped = view! {
        <Interactive
            @test_id="host.wrapped"
            focusable=true
            presses={press.presses()}
            on_pointer={press.on_pointer()}
        >
            <Show
                value={swapped}
                fallback={|| view! {
                    <Frame width=40.0 height=20.0 fill={GREEN} />
                }}
            >
                <Frame width=60.0 height=20.0 fill={AMBER} />
            </Show>
        </Interactive>
    };
    let wrapped_rect = measured_rect(wrapped);
    let wrapped_report = create_memo(move || format!("Wrapped {}", size(wrapped_rect.get())));
    let named = NodeRef::new();
    let named_focused = create_signal(false);
    let focus_report = create_memo(move || match named_focused.get() {
        true => "Named host focused".to_owned(),
        false => "Named host not focused".to_owned(),
    });
    let rects = [
        plain,
        hosted,
        shrunk_plain,
        shrunk_hosted,
        cell_plain,
        cell_hosted,
    ]
    .map(measured_rect);
    let report = create_memo(move || {
        let [
            plain,
            hosted,
            shrunk_plain,
            shrunk_hosted,
            cell_plain,
            cell_hosted,
        ] = rects.map(|rect| size(rect.get()));
        format!(
            "Row {plain} {hosted} Shrunk {shrunk_plain} {shrunk_hosted} Grid {cell_plain} {cell_hosted} Swaps {}",
            swaps.get()
        )
    });
    view! {
        <List spacing=12.0>
            <Frame width=300.0>
                <List direction=Direction::Horizontal spacing=10.0>
                    <ListItem grow=1.0>{plain}</ListItem>
                    <ListItem grow=2.0>{hosted}</ListItem>
                </List>
            </Frame>
            <Frame width=300.0>
                <List direction=Direction::Horizontal spacing=10.0>
                    <ListItem shrink=1.0>{shrunk_plain}</ListItem>
                    <ListItem shrink=1.0>{shrunk_hosted}</ListItem>
                </List>
            </Frame>
            <Frame width=300.0>
                <Grid columns={vec![beui::Track::Fraction(1.0); 3]}>
                    <GridCell>{cell_plain}</GridCell>
                    <GridCell span=2>{cell_hosted}</GridCell>
                </Grid>
            </Frame>
            <Text color={INK}>{report}</Text>
            <Show
                @test_id="host.named"
                @node_ref=&named
                value={swapped}
                fallback={move || view! {
                    <Interactive focusable=true on_focus_change={named_focused}>
                        <Frame width=40.0 height=20.0 fill={GREEN} />
                    </Interactive>
                }}
            >
                <Interactive focusable=true>
                    <Frame width=40.0 height=20.0 fill={AMBER} />
                </Interactive>
            </Show>
            <Button
                id="host.focus"
                label="Focus the named host"
                on_click={move || set_focus(Some(named.get()))}
            />
            <Text color={INK}>{focus_report}</Text>
            <Frame align={Align2::all(Align::Start)}>{wrapped}</Frame>
            <Text color={INK}>{wrapped_report}</Text>
        </List>
    }
}

#[component]
fn OffsetFixture() -> NodeId {
    let rows = create_signal(10_u32);
    let offset = create_signal(0.0_f32);
    let position = create_signal(None::<ScrollPosition>);
    let report = create_memo(move || match position.get() {
        Some(position) => format!(
            "Offset {:.0} of {:.0} in {:.0}",
            position.offset, position.content, position.viewport
        ),
        None => "Offset unknown".to_owned(),
    });
    let keys = create_memo(move || (0..rows.get()).collect::<Vec<u32>>());
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=100.0>
                <Offset
                    offset={offset}
                    follow_end=true
                    on_change={move |now: ScrollPosition| position.set(Some(now))}
                >
                    <List spacing=0.0>
                        <ForEach value={keys}>|row: u32|
                            <Frame
                                height=30.0
                                fill={if row.is_multiple_of(2) { BLUE } else { GREEN }}
                                @test_id={format!("offset.row{row}")}
                            />
                        </ForEach>
                    </List>
                </Offset>
            </Frame>
            <Text color={INK}>{report}</Text>
            <Button
                id="offset.add"
                label="Add a row"
                on_click={move || rows.set(rows.get_untracked() + 1)}
            />
            <Button id="offset.near_top" label="Near the top" on_click={move || offset.set(10.0)} />
        </List>
    }
}

/// Rows in a frame that is moved in paint alone, as a scroll pulled past its end moves what it
/// holds, with the first growing above the view, and a gap opening over them in its padding.
#[component]
fn MovedOffsetFixture() -> NodeId {
    let first = create_signal(30.0_f32);
    let moved = create_signal(0.0_f32);
    let gap = create_signal(0.0_f32);
    let position = create_signal(None::<ScrollPosition>);
    let report = create_memo(move || {
        let offset = position.get().map_or(0.0, |position| position.offset);
        let (moved, gap) = (moved.get(), gap.get());
        format!("Offset {offset:.0}, moved {moved:.0}, gap {gap:.0}")
    });
    let grow = move || first.set(first.get_untracked() + 30.0);
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=100.0>
                <Offset offset=100.0 on_change={move |now: ScrollPosition| position.set(Some(now))}>
                    <Frame
                        translate={move || vec2(0.0, moved.get())}
                        padding={move || Sides { top: gap.get(), ..Sides::ZERO }}
                    >
                        <List spacing=0.0>
                            <Frame height={first} fill={BLUE} />
                            <ForEach value={(1..10).collect::<Vec<u32>>()}>|row: u32|
                                <Frame
                                    height=30.0
                                    fill={if row.is_multiple_of(2) { BLUE } else { GREEN }}
                                />
                            </ForEach>
                        </List>
                    </Frame>
                </Offset>
            </Frame>
            <Text color={INK}>{report}</Text>
            <Button id="offset.move" label="Move" on_click={move || moved.set(-40.0)} />
            <Button id="offset.grow" label="Grow" on_click={grow} />
            <Button
                id="offset.back"
                label="Back, grown"
                on_click={move || {
                    moved.set(0.0);
                    grow();
                }}
            />
            <Button id="offset.part" label="Open a gap" on_click={move || gap.set(20.0)} />
        </List>
    }
}

/// Four rows, unless there are none, the place where more are missing, and those after it, of which
/// three more come in at each press.
#[component]
fn RowsMissingFixture() -> NodeId {
    let offset = create_signal(60.0_f32);
    let before = create_signal(4_u32);
    let read = create_signal(0_u32);
    let position = create_signal(None::<ScrollPosition>);
    let report = create_memo(move || {
        let offset = position.get().map_or(0.0, |position| position.offset);
        format!("Offset {offset:.0}, {} read", read.get())
    });
    let above = create_memo(move || (0..before.get()).collect::<Vec<u32>>());
    let after = create_memo(move || (1000 - read.get()..1010).collect::<Vec<u32>>());
    // What is in the rows is made anew at each press, as a message's is once one comes above it.
    let within = create_memo(move || vec![read.get()]);
    let missing = create_memo(move || read.get() < 9);
    let row = move |row: u32| {
        view! {
            <List spacing=0.0>
                <ForEach
                    value={within}
                    view={move |_: u32| view! {
                        <Frame
                            height=30.0
                            fill={if row.is_multiple_of(2) { BLUE } else { GREEN }}
                        />
                    }}
                />
            </List>
        }
    };
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=100.0>
                <Offset
                    offset={offset}
                    on_change={move |now: ScrollPosition| position.set(Some(now))}
                >
                    <List spacing=0.0>
                        <ForEach value={above} view={row} />
                        <Show value={missing}>
                            <ListItem rows_missing=true>
                                <Frame height=30.0 fill={INK} />
                            </ListItem>
                        </Show>
                        <ForEach value={after} view={row} />
                    </List>
                </Offset>
            </Frame>
            <Text color={INK}>{report}</Text>
            <Button
                id="missing.read"
                label="Read"
                on_click={move || read.update(|read| *read += 3)}
            />
            <Button id="missing.both" label="Both" on_click={move || offset.set(60.0)} />
            <Button id="missing.above" label="Above" on_click={move || offset.set(45.0)} />
            <Button
                id="missing.first"
                label="First"
                on_click={move || {
                    before.set(0);
                    read.set(0);
                    offset.set(0.0);
                }}
            />
        </List>
    }
}

/// Sixty rows, which a press narrows to the ones found, the best first, and brings back, and the
/// one highlighted among them, which each press reveals.
#[component]
fn FilteredFixture() -> NodeId {
    let rows = create_signal((0..60_u32).collect::<Vec<u32>>());
    let highlighted = create_signal(30_u32);
    let position = create_signal(None::<ScrollPosition>);
    let report = create_memo(move || {
        let offset = position.get().map_or(0.0, |position| position.offset);
        let at = rows.with(|rows| rows.iter().position(|row| *row == highlighted.get()));
        let at = at.map_or(-1.0, |at| at as f32 * 20.0 - offset);
        format!("Row {} at {at:.0}, offset {offset:.0}", highlighted.get())
    });
    let show = move |shown: Vec<u32>, row: u32| {
        highlighted.set(row);
        rows.set(shown);
    };
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=100.0>
                <Offset on_change={move |now: ScrollPosition| position.set(Some(now))}>
                    <List spacing=0.0>
                        <ForEach value={rows}>|row: u32| {
                            let node = NodeRef::new();
                            create_effect(move || {
                                rows.track();
                                if highlighted.get() == row {
                                    node.get().reveal();
                                }
                            });
                            view! {
                                <Frame
                                    @node_ref=&node
                                    height=20.0
                                    fill={if row.is_multiple_of(2) { BLUE } else { GREEN }}
                                />
                            }
                        }</ForEach>
                    </List>
                </Offset>
            </Frame>
            <Text color={INK}>{report}</Text>
            <Button id="filtered.all" label="All" on_click={move || show((0..60).collect(), 30)} />
            <Button
                id="filtered.few"
                label="Few"
                on_click={move || show((0..12).rev().map(|row| row * 5).collect(), 55)}
            />
            <Button
                id="filtered.last"
                label="Last"
                on_click={move || show((0..12).rev().map(|row| row * 5).collect(), 0)}
            />
        </List>
    }
}

/// A scroll that follows its end, one of whose rows starts half a pixel above the view.
#[component]
fn FollowedRevealFixture() -> NodeId {
    let more = create_signal(0.5_f32);
    let position = create_signal(None::<ScrollPosition>);
    let report = create_memo(move || {
        let left = position.get().map_or(-1.0, |position| {
            position.content - position.viewport - position.offset
        });
        match left.abs() <= 1.0 {
            true => format!("At its end, {:.0} more", more.get().floor()),
            false => format!("{left:.0} from its end"),
        }
    });
    let row = NodeRef::new();
    let revealed = row.clone();
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=100.0>
                <Offset
                    follow_end=true
                    on_change={move |now: ScrollPosition| position.set(Some(now))}
                >
                    <List spacing=0.0>
                        <Frame height=100.0 fill={GREEN} />
                        <Frame @node_ref=&row height=20.0 fill={BLUE} />
                        <Frame height={create_memo(move || 80.0 + more.get())} fill={GREEN} />
                    </List>
                </Offset>
            </Frame>
            <Text color={INK}>{report}</Text>
            <Button
                id="followed.reveal"
                label="Reveal"
                on_click={move || revealed.get().reveal()}
            />
            <Button id="followed.more" label="More" on_click={move || more.set(30.0)} />
        </List>
    }
}

/// A row that a frame draws far below its place, as one gliding there is.
#[component]
fn GlidedRevealFixture() -> NodeId {
    let glide = create_signal(vec2(0.0, 300.0));
    let offset = create_signal(0.0_f32);
    let report = create_memo(move || format!("Scrolled {:.0}", offset.get()));
    let row = NodeRef::new();
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=100.0>
                <Offset on_change={move |now: ScrollPosition| offset.set(now.offset)}>
                    <List spacing=0.0>
                        <Frame height=100.0 fill={GREEN} />
                        <Frame translate={glide}>
                            <Frame @node_ref=&row height=20.0 fill={BLUE} />
                        </Frame>
                        <Frame height=100.0 fill={GREEN} />
                    </List>
                </Offset>
            </Frame>
            <Text color={INK}>{report}</Text>
            <Button id="glided.reveal" label="Reveal" on_click={move || row.get().reveal()} />
            <Button id="glided.home" label="Home" on_click={move || glide.set(Vec2::ZERO)} />
        </List>
    }
}

#[component]
fn VirtualListFixture() -> NodeId {
    let offset = create_signal(0.0_f32);
    let keys: Vec<u32> = (0..1000).collect();
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=200.0>
                <Offset offset={offset}>
                    <VirtualList value={keys} item_size=20.0>|row: ReadSignal<u32>|
                        <Frame
                            height=30.0
                            fill={move || Color::from(if row.get().is_multiple_of(2) { BLUE } else { GREEN })}
                            @test_id={move || format!("rows.row{}", row.get())}
                        >
                            <Text color={PAPER}>
                                {create_memo(move || format!("Row {}", row.get()))}
                            </Text>
                        </Frame>
                    </VirtualList>
                </Offset>
            </Frame>
            <Button id="rows.end" label="To the end" on_click={move || offset.set(29800.0)} />
        </List>
    }
}

/// A virtual list's handle, as both cores fill it: each built row's key and place, a key
/// shown twice known by its first place, and nothing once the list is gone.
#[component]
fn VirtualHandleFixture() -> NodeId {
    let keys = create_signal(vec![0_u32, 1, 0, 2]);
    let shown = create_signal(true);
    let rows = ForEachRef::<u32, NodeId>::new();
    let report = create_memo(move || {
        rows.keys();
        let mut built = Vec::new();
        rows.for_each_row(|row| built.push(format!("{}@{}", row.key, row.index.get())));
        match rows.index_of(&0) {
            Some(first) => format!("Handle: 0 first at {first}, rows {}", built.join(" ")),
            None => "Handle: empty".to_owned(),
        }
    });
    view! {
        <List spacing=12.0>
            <Frame width=160.0 height=200.0>
                <Show
                    value={shown}
                    fallback={|| view! {
                        <Frame />
                    }}
                >
                    <VirtualList value={keys} handle={rows} item_size=20.0>|row: ReadSignal<u32>|
                        <Frame
                            height=20.0
                            fill={move || Color::from(if row.get() == 0 { BLUE } else { GREEN })}
                        />
                    </VirtualList>
                </Show>
            </Frame>
            <Button
                id="handle.rotate"
                label="Rotate"
                on_click={move || keys.update(|keys| keys.rotate_right(1))}
            />
            <Button id="handle.hide" label="Hide" on_click={move || shown.set(false)} />
            <Text>{report}</Text>
        </List>
    }
}

#[component]
fn CanvasFixture() -> NodeId {
    let pan = create_signal(Vec2::ZERO);
    let scale = create_signal(1.0_f32);
    let canvas = NodeRef::new();
    let view =
        create_memo(move || Some(CanvasView::new(beui::Pos2::ZERO + pan.get(), scale.get())));
    let item = view! {
        <Frame width=20.0 height=20.0 fill={AMBER} @test_id="canvas.item" />
    };
    let held = view! {
        <Frame width=240.0 height=120.0 fill={BLUE}>
            <Canvas @node_ref=&canvas view={view}>
                <CanvasItem x=20.0 y=10.0 width=20.0 height=20.0 scales=true>{item}</CanvasItem>
            </Canvas>
        </Frame>
    };
    let canvas_rect = measured_rect(canvas.get());
    let item_rect = measured_rect(item);
    let report = create_memo(move || match (item_rect.get(), canvas_rect.get()) {
        (Some(item), Some(canvas)) => format!(
            "Item {} at {:.0},{:.0}",
            size(Some(item)),
            item.min.x - canvas.min.x,
            item.min.y - canvas.min.y
        ),
        _ => "Item unmeasured".to_owned(),
    });
    view! {
        <List spacing=12.0>
            {held}
            <Text color={INK}>{report}</Text>
            <Button id="canvas.pan" label="Pan" on_click={move || pan.set(Vec2::new(50.0, 0.0))} />
            <Button id="canvas.zoom" label="Zoom" on_click={move || scale.set(2.0)} />
        </List>
    }
}

/// A canvas below a spacer in a scroll: its view is in its own points, so its item sits where
/// the view puts it from the canvas's corner wherever the scroll carries the canvas.
#[component]
fn CanvasScrolledFixture() -> NodeId {
    let (canvas, frame) = (NodeRef::new(), NodeRef::new());
    let view = Some(CanvasView::new(beui::Pos2::new(5.0, 5.0), 1.0));
    let item = view! {
        <Frame width=20.0 height=20.0 fill={AMBER} @test_id="canvas_scrolled.item" />
    };
    let held = view! {
        <Frame @node_ref=&frame width=240.0 height=120.0 fill={PAPER}>
            <styled::Scroll>
                <List spacing=0.0>
                    <Frame width=240.0 height=60.0 fill={GREEN} />
                    <Frame width=240.0 height=120.0 fill={BLUE}>
                        <Canvas @node_ref=&canvas view={view}>
                            <CanvasItem x=20.0 y=10.0 width=20.0 height=20.0>{item}</CanvasItem>
                        </Canvas>
                    </Frame>
                    <Frame width=240.0 height=200.0 fill={GREEN} />
                </List>
            </styled::Scroll>
        </Frame>
    };
    let canvas_rect = measured_rect(canvas.get());
    let frame_rect = measured_rect(frame.get());
    let item_rect = measured_rect(item);
    let report = create_memo(move || match (item_rect.get(), canvas_rect.get()) {
        (Some(item), Some(canvas)) => format!(
            "Item at {:.0},{:.0}",
            item.min.x - canvas.min.x,
            item.min.y - canvas.min.y
        ),
        _ => "Item unmeasured".to_owned(),
    });
    let scrolled = create_memo(move || match (canvas_rect.get(), frame_rect.get()) {
        (Some(canvas), Some(frame)) if canvas.min.y - frame.min.y < 59.5 => {
            "Canvas scrolled".to_owned()
        }
        _ => "Canvas unscrolled".to_owned(),
    });
    view! {
        <List spacing=12.0>
            {held}
            <Text color={INK}>{report}</Text>
            <Text color={INK}>{scrolled}</Text>
        </List>
    }
}

/// What a row in a scroll and an item on a canvas `measure` as: their size and place in what
/// moves them, heard once however far it moves, while their place in the window follows.
#[component]
fn OwnPlaceFixture() -> NodeId {
    let zoomed = create_signal(false);
    let view = create_memo(move || {
        Some(match zoomed.get() {
            true => CanvasView::new(beui::Pos2::new(50.0, 5.0), 2.0),
            false => CanvasView::new(beui::Pos2::ZERO, 1.0),
        })
    });
    let row = view! {
        <Frame height=20.0 fill={AMBER} @test_id="own_place.row" />
    };
    let item = view! {
        <Frame width=20.0 height=20.0 fill={AMBER} />
    };
    let within = view! {
        <Frame width=8.0 height=8.0 fill={GREEN} />
    };
    // Of a width that is no whole number of pixels, which a page tells only rounded: the row's place
    // worked out from that would change as it scrolls.
    let rows = view! {
        <Frame width=300.6 height=100.0 fill={PAPER} @test_id="own_place.rows">
            <styled::Scroll>
                <List spacing=0.0>
                    <Frame height=60.0 fill={GREEN} />
                    <Frame padding={Sides::symmetric(12.0, 6.0)}>{row}</Frame>
                    <Frame height=400.0 fill={GREEN} />
                </List>
            </styled::Scroll>
        </Frame>
    };
    let canvas = view! {
        <Frame width=240.0 height=80.0 fill={BLUE}>
            <Canvas view={view}>
                <CanvasItem x=20.0 y=10.0 width=20.0 height=20.0 scales=true>{item}</CanvasItem>
                <CanvasItem x=60.0 y=10.0 width=20.0 height=20.0 scales=true>
                    <Canvas>
                        <CanvasItem x=4.0 y=6.0 width=8.0 height=8.0 scales=true>
                            {within}
                        </CanvasItem>
                    </Canvas>
                </CanvasItem>
            </Canvas>
        </Frame>
    };
    view! {
        <List spacing=12.0>
            {rows}
            {canvas}
            <OwnPlace name="Row" node={row} />
            <OwnPlace name="Item" node={item} />
            <OwnPlace name="Within" node={within} />
            <Button id="own_place.zoom" label="Zoom" on_click={move || zoomed.set(true)} />
        </List>
    }
}

#[component]
fn OwnPlace(name: &'static str, node: NodeId) -> NodeId {
    let measured = measure(node);
    let heard = StoredCell::new(0_u32);
    let own = create_signal(format!("{name} unmeasured"));
    create_effect(move || {
        if let Some(measured) = measured.get() {
            heard.set(heard.get() + 1);
            let at = measured.min;
            own.set(format!(
                "{name} {} at {:.0},{:.0}, heard {}",
                size(Some(measured)),
                at.x,
                at.y,
                heard.get()
            ));
        }
    });
    let first = StoredCell::new(None::<Rect>);
    let window = measured_rect(node);
    let moved = create_signal(format!("{name} not shown"));
    create_effect(move || {
        if let Some(now) = window.get() {
            let was = first.get().unwrap_or(now);
            first.set(Some(was));
            let by = now.min - was.min;
            moved.set(format!("{name} moved {:.0},{:.0}", by.x, by.y));
        }
    });
    view! {
        <List spacing=2.0>
            <Text color={INK}>{own}</Text>
            <Text color={INK}>{moved}</Text>
        </List>
    }
}

#[component]
fn OverlayFixture() -> NodeId {
    let open = create_signal(false);
    let dismissed = create_signal(String::from("nothing"));
    let anchor = NodeRef::new();
    let report = create_memo(move || format!("Dismissed {}", dismissed.get()));
    let press = beui::styled::Press::new().on_click(move || open.set(true));
    let trigger = view! {
        <Interactive
            @test_id="overlay.open"
            @node_ref=&anchor
            focusable=true
            presses={press.presses()}
            on_pointer={press.on_pointer()}
        >
            <Frame fill={AMBER} padding={Sides::symmetric(12.0, 6.0)}>
                <Text color={INK}>"Open"</Text>
            </Frame>
        </Interactive>
    };
    let anchor_rect = measured_rect(trigger);
    view! {
        <List spacing=60.0>
            {trigger}
            <beui::unstyled::Overlay
                anchor={anchor}
                placement={Placement::BELOW_START}
                open={open}
                on_dismiss={move |reason: Dismiss| {
                    dismissed.set(format!("{reason:?}"));
                    open.set(false);
                }}
            >
                <OverlayContent anchor={anchor_rect} />
            </beui::unstyled::Overlay>
            <Text color={INK} @test_id="overlay.report">{report}</Text>
        </List>
    }
}

/// Two overlays too tall for either side of their anchor in a 300 high window: a menu
/// covers its anchor to stay whole inside the window, and anything else anchored below
/// (a completion, a tooltip) keeps clear of it.
#[component]
fn CoveringFixture() -> NodeId {
    let menu = create_signal(false);
    let below = create_signal(false);
    let anchor = NodeRef::new();
    let target = view! {
        <Interactive @test_id="covering.anchor" @node_ref=&anchor focusable=true>
            <Frame width=80.0 height=30.0 fill={AMBER} />
        </Interactive>
    };
    let anchor_rect = measured_rect(target);
    let trigger = view! {
        <List spacing=0.0>
            <Frame width=200.0 height=100.0 />
            {target}
        </List>
    };
    let opener = |label: &'static str, open: Signal<bool>| {
        let press = beui::styled::Press::new().on_click(move || open.set(true));
        view! {
            <Interactive
                @test_id={format!("covering.open-{label}")}
                focusable=true
                presses={press.presses()}
                on_pointer={press.on_pointer()}
            >
                <Frame fill={GREEN} padding={Sides::symmetric(12.0, 6.0)}>
                    <Text color={INK}>{label}</Text>
                </Frame>
            </Interactive>
        }
    };
    let placed = |placement: Placement, open: Signal<bool>, name: &'static str| {
        let content = view! {
            <Frame width=120.0 height=250.0 fill={BLUE} @test_id={format!("covering.{name}")} />
        };
        let rect = measured_rect(content);
        let report = create_memo(move || match (rect.get(), anchor_rect.get()) {
            (Some(content), Some(trigger)) => {
                let anchor_bottom = trigger.max.y;
                format!(
                    "{name} covers {}, within {}",
                    content.min.y < anchor_bottom,
                    content.min.y >= 0.0 && content.max.y <= 300.5
                )
            }
            _ => format!("{name} unmeasured"),
        });
        view! {
            <List spacing=4.0>
                <beui::unstyled::Overlay
                    anchor={anchor}
                    placement={placement}
                    open={open}
                    on_dismiss={move |_: Dismiss| open.set(false)}
                >
                    {content}
                </beui::unstyled::Overlay>
                <Text color={INK}>{report}</Text>
            </List>
        }
    };
    view! {
        <List direction=Direction::Horizontal spacing=8.0>
            {trigger}
            <List spacing=4.0>
                {opener("menu", menu)}
                {opener("below", below)}
                {placed(Placement::MENU, menu, "Menu")}
                {placed(Placement::BELOW_START, below, "Below")}
            </List>
        </List>
    }
}

#[component]
fn OverlayContent(anchor: Memo<Option<Rect>>) -> NodeId {
    let content = view! {
        <Frame width=120.0 height=40.0 fill={GREEN} @test_id="overlay.content">
            <Text color={INK}>{"Menu"}</Text>
        </Frame>
    };
    let placed = measured_rect(content);
    let report = create_memo(move || match (placed.get(), anchor.get()) {
        (Some(content), Some(anchor)) => format!(
            "Menu at {:.0},{:.0} below",
            content.min.x - anchor.min.x,
            content.min.y - anchor.max.y
        ),
        _ => "Menu unmeasured".to_owned(),
    });
    view! {
        <List spacing=4.0>
            {content}
            <Frame fill={PAPER}>
                <Text color={INK}>{report}</Text>
            </Frame>
        </List>
    }
}

#[component]
fn PortalFixture() -> NodeId {
    let in_first = create_signal(true);
    let clicks = create_signal(0_u32);
    let press = beui::styled::Press::new().on_click(move || clicks.set(clicks.get_untracked() + 1));
    let lent = view! {
        <Interactive
            @test_id="portal.lent"
            focusable=true
            presses={press.presses()}
            on_pointer={press.on_pointer()}
        >
            <Frame width=100.0 height=30.0 fill={GREEN} />
        </Interactive>
    };
    let first = create_memo(move || in_first.get().then_some(lent));
    let second = create_memo(move || (!in_first.get()).then_some(lent));
    let first_box = view! {
        <Frame width=140.0 height=50.0 fill={BLUE} padding={Sides::all(10.0)}>
            <Portal node={first} />
        </Frame>
    };
    let second_box = view! {
        <Frame width=140.0 height=50.0 fill={AMBER} padding={Sides::all(10.0)}>
            <Portal node={second} />
        </Frame>
    };
    let lent_rect = measured_rect(lent);
    let first_rect = measured_rect(first_box);
    let second_rect = measured_rect(second_box);
    let report = create_memo(move || {
        let inside = |outer: Option<Rect>| matches!((lent_rect.get(), outer), (Some(lent), Some(outer)) if outer.contains_rect(lent));
        let place = match (inside(first_rect.get()), inside(second_rect.get())) {
            (true, _) => "first",
            (_, true) => "second",
            _ => "nowhere",
        };
        format!("Shown in {place}, clicked {}", clicks.get())
    });
    view! {
        <List spacing=12.0>
            {first_box}
            {second_box}
            <Text color={INK}>{report}</Text>
            <Button
                id="portal.move"
                label="Move"
                on_click={move || in_first.set(!in_first.get_untracked())}
            />
        </List>
    }
}

/// A node that says which node it is as it is built, so a screen can name it after it is
/// gone.
#[component]
fn RecordedFrame(into: std::rc::Rc<std::cell::Cell<Option<NodeId>>>) -> NodeId {
    let node = view! {
        <Frame width=20.0 height=20.0 fill={GREEN} />
    };
    into.set(Some(node));
    node
}

/// Nodes built out of the order they are placed in, one inside another, one never placed and
/// one dropped from the document, sorted into document order when the button is pressed, one
/// of them named twice.
#[component]
fn DocumentOrderFixture() -> NodeId {
    let unplaced = view! {
        <Frame width=20.0 height=20.0 fill={AMBER} />
    };
    let third = view! {
        <Frame width=40.0 height=20.0 fill={GREEN} />
    };
    let inner = view! {
        <Frame width=20.0 height=20.0 fill={AMBER} />
    };
    let first = view! {
        <Frame width=40.0 height=20.0 fill={BLUE} />
    };
    let second = view! {
        <Frame width=40.0 padding={Sides::all(4.0)} fill={BLUE}>{inner}</Frame>
    };
    let dropped = std::rc::Rc::new(std::cell::Cell::new(None));
    let shown = create_signal(true);
    let report = create_signal("Unsorted".to_owned());
    let recorded = dropped.clone();
    let sort = move || {
        let gone = recorded.get().expect("the dropped node was built");
        let names = [
            (first, "first"),
            (second, "second"),
            (inner, "inner"),
            (third, "third"),
            (unplaced, "unplaced"),
            (gone, "dropped"),
        ];
        let mut nodes = vec![gone, unplaced, third, inner, first, third, second];
        sort_in_document_order(&mut nodes);
        let sorted: Vec<&str> = nodes
            .iter()
            .filter_map(|node| names.iter().find(|(named, _)| named == node))
            .map(|(_, name)| *name)
            .collect();
        report.set(format!("Sorted {}", sorted.join(" ")));
    };
    view! {
        <List spacing=12.0>
            <List direction={Direction::Horizontal} spacing=8.0>
                {first}
                {second}
                {third}
                <Show value={shown}>
                    <RecordedFrame into={dropped.clone()} />
                </Show>
            </List>
            <Text color={INK}>{report}</Text>
            <Button id="document_order.drop" label="Drop" on_click={move || shown.set(false)} />
            <Button id="document_order.sort" label="Sort" on_click={sort} />
        </List>
    }
}

/// What a core reports of its layers, and nothing more: a layer that hears Escape and a press
/// outside it (with whether it fell on its trigger) as reports stays open, and the layer
/// listener hears back and an Escape with the focus in no layer. Facts reads the open layers.
/// A modal layer that doesn't take its Escape hears it once and stays open.
#[component]
fn LayerReportsFixture() -> NodeId {
    let open = create_signal(false);
    let modal_open = create_signal(false);
    let modal_heard = create_signal(0_u32);
    let modal_report = create_memo(move || format!("Modal heard escape {}", modal_heard.get()));
    let modal_anchor = NodeRef::new();
    let heard = create_signal((0_u32, 0_u32, 0_u32, 0_u32, 0_u32));
    let facts = create_signal(String::from("none"));
    let anchor = NodeRef::new();
    let inside = NodeRef::new();
    beui::layers::set_layer_listener(Callback::new(move |report: LayerReport| {
        heard.update(|heard| match report {
            LayerReport::Escape => heard.3 += 1,
            // A gesture natively starts and moves before it lands; the web lands it at once.
            LayerReport::Back(beui::BackGesture::Invoked) => heard.4 += 1,
            LayerReport::Back(_) => {}
        });
        true
    }));
    beui::layers::set_wants_back(true);
    let report = create_memo(move || {
        let (escape, outside, trigger, window, back) = heard.get();
        format!(
            "Heard escape {escape} outside {outside} trigger {trigger} window {window} back {back}"
        )
    });
    let read_facts = move || {
        let layers = beui::layers::open_layers();
        let held = beui::layers::layer_containing(inside.get());
        let holds = held.is_some() && held == layers.last().map(|layer| layer.overlay);
        facts.set(format!(
            "{} open, the button {} in the top one",
            layers.len(),
            if holds { "is" } else { "is not" }
        ));
    };
    let press = beui::styled::Press::new().on_click(move || open.set(true));
    let press_2 = beui::styled::Press::new().on_click(read_facts);
    let press_3 = beui::styled::Press::new().on_click(move || open.set(false));
    let press_4 = beui::styled::Press::new().on_click(move || modal_open.set(true));
    let press_5 = beui::styled::Press::new().on_click(move || modal_open.set(false));
    view! {
        <List spacing=40.0>
            <Interactive
                @test_id="reports.open"
                @node_ref=&anchor
                focusable=true
                presses={press.presses()}
                on_pointer={press.on_pointer()}
            >
                <Frame fill={AMBER} padding={Sides::symmetric(12.0, 6.0)}>
                    <Text color={INK}>"Open"</Text>
                </Frame>
            </Interactive>
            <Overlay
                anchor={anchor}
                placement={Placement::BELOW_START}
                inert_below=InertBelow::Nothing
                trigger={Some(anchor)}
                open={open}
                on_escape={move |()| {
                    heard.update(|heard| heard.0 += 1);
                    true
                }}
                on_press_outside={move |on_trigger: bool| {
                    heard.update(|heard| match on_trigger {
                        true => heard.2 += 1,
                        false => heard.1 += 1,
                    });
                }}
            >
                <Frame fill={PAPER} padding={Sides::all(8.0)}>
                    <List spacing=8.0>
                        <Interactive
                            @test_id="reports.inside"
                            @node_ref=&inside
                            focusable=true
                            presses={press_2.presses()}
                            on_pointer={press_2.on_pointer()}
                        >
                            <Text color={INK}>"Facts"</Text>
                        </Interactive>
                        <Interactive
                            @test_id="reports.close"
                            presses={press_3.presses()}
                            on_pointer={press_3.on_pointer()}
                        >
                            <Text color={INK}>"Close"</Text>
                        </Interactive>
                    </List>
                </Frame>
            </Overlay>
            <Text color={INK} @test_id="reports.away">{report}</Text>
            <Text color={INK}>{facts}</Text>
            <Interactive
                @test_id="reports.modal"
                @node_ref=&modal_anchor
                focusable=true
                presses={press_4.presses()}
                on_pointer={press_4.on_pointer()}
            >
                <Frame fill={AMBER} padding={Sides::symmetric(12.0, 6.0)}>
                    <Text color={INK}>"Modal"</Text>
                </Frame>
            </Interactive>
            <Overlay
                anchor={modal_anchor}
                placement={Placement::BELOW_START}
                open={modal_open}
                on_escape={move |()| {
                    modal_heard.update(|heard| *heard += 1);
                    false
                }}
            >
                <Frame fill={PAPER} padding={Sides::all(8.0)}>
                    <List spacing=8.0>
                        <Interactive @test_id="reports.modal.inside" focusable=true>
                            <Text color={INK}>"Inside"</Text>
                        </Interactive>
                        <Interactive
                            @test_id="reports.modal.close"
                            presses={press_5.presses()}
                            on_pointer={press_5.on_pointer()}
                        >
                            <Text color={INK}>"Close modal"</Text>
                        </Interactive>
                    </List>
                </Frame>
            </Overlay>
            <Text color={INK}>{modal_report}</Text>
        </List>
    }
}

/// Two layers at the same level, neither inside the other: one that blocks everything opened
/// first, one that passes input opened a frame later over it. The blocking one stacks on top
/// and takes the press where they overlap, on every core.
#[component]
fn StackTiesFixture() -> NodeId {
    let blocking = create_signal(false);
    let passing = create_signal(false);
    let heard = create_signal(String::from("nothing"));
    let report = create_memo(move || format!("Pressed {}", heard.get()));
    let press = beui::styled::Press::new().on_click(move || {
        blocking.set(true);
        after_input(move || passing.set(true));
    });
    let press_2 = beui::styled::Press::new().on_click(move || heard.set("blocking".into()));
    let press_3 = beui::styled::Press::new().on_click(move || heard.set("passing".into()));
    view! {
        <List spacing=8.0>
            <Interactive
                @test_id="ties.open"
                focusable=true
                presses={press.presses()}
                on_pointer={press.on_pointer()}
            >
                <Frame fill={AMBER} padding={Sides::symmetric(12.0, 6.0)}>
                    <Text color={INK}>"Open"</Text>
                </Frame>
            </Interactive>
            <Text color={INK}>{report}</Text>
            <Overlay
                anchor=OverlayAnchor::Point(beui::Pos2::new(80.0, 140.0))
                placement=Placement::At
                contains_focus=false
                open={blocking}
            >
                <Interactive
                    @test_id="ties.blocking"
                    presses={press_2.presses()}
                    on_pointer={press_2.on_pointer()}
                >
                    <Frame width=80.0 height=60.0 fill={GREEN} />
                </Interactive>
            </Overlay>
            <Overlay
                anchor=OverlayAnchor::Point(beui::Pos2::new(40.0, 120.0))
                placement=Placement::At
                inert_below=InertBelow::Nothing
                contains_focus=false
                open={passing}
            >
                <Interactive
                    @test_id="ties.passing"
                    presses={press_3.presses()}
                    on_pointer={press_3.on_pointer()}
                >
                    <Frame width=200.0 height=120.0 fill={PAPER} />
                </Interactive>
            </Overlay>
        </List>
    }
}

/// A popover inside a dialog stacks with the dialog, above a layer that passes input opened a
/// frame later beside it, and takes the press where they overlap, on every core.
#[component]
fn NestedStackTiesFixture() -> NodeId {
    let open = create_signal(false);
    let sibling = create_signal(false);
    let heard = create_signal(String::from("nothing"));
    let report = create_memo(move || format!("Pressed {}", heard.get()));
    let press = beui::styled::Press::new().on_click(move || {
        open.set(true);
        after_input(move || sibling.set(true));
    });
    let press_2 = beui::styled::Press::new().on_click(move || heard.set("popover".into()));
    let press_3 = beui::styled::Press::new().on_click(move || heard.set("sibling".into()));
    view! {
        <List spacing=8.0>
            <Interactive
                @test_id="nested.open"
                focusable=true
                presses={press.presses()}
                on_pointer={press.on_pointer()}
            >
                <Frame fill={AMBER} padding={Sides::symmetric(12.0, 6.0)}>
                    <Text color={INK}>"Open"</Text>
                </Frame>
            </Interactive>
            <Text color={INK}>{report}</Text>
            <Overlay
                anchor=OverlayAnchor::Point(beui::Pos2::new(20.0, 100.0))
                placement=Placement::At
                open={open}
            >
                <Frame width=240.0 height=180.0 fill={PAPER}>
                    <Overlay
                        anchor=OverlayAnchor::Point(beui::Pos2::new(60.0, 140.0))
                        placement=Placement::At
                        inert_below=InertBelow::Nothing
                        contains_focus=false
                        open=true
                    >
                        <Interactive
                            @test_id="nested.popover"
                            presses={press_2.presses()}
                            on_pointer={press_2.on_pointer()}
                        >
                            <Frame width=100.0 height=60.0 fill={GREEN} />
                        </Interactive>
                    </Overlay>
                </Frame>
            </Overlay>
            <Overlay
                anchor=OverlayAnchor::Point(beui::Pos2::new(40.0, 120.0))
                placement=Placement::At
                inert_below=InertBelow::Nothing
                contains_focus=false
                open={sibling}
            >
                <Interactive
                    @test_id="nested.sibling"
                    presses={press_3.presses()}
                    on_pointer={press_3.on_pointer()}
                >
                    <Frame width=200.0 height=120.0 fill={AMBER} />
                </Interactive>
            </Overlay>
        </List>
    }
}

/// A modal dialog (a `<dialog>` shown modal on the web) holding a layer that may not close:
/// Escape with the focus in that inner layer passes on to the dialog it was opened from and
/// closes it, as the one layer policy says on every core.
#[component]
fn ModalEscapeFixture() -> NodeId {
    let open = create_signal(false);
    let closed = create_signal(String::from("none"));
    let anchor = NodeRef::new();
    let inner_anchor = NodeRef::new();
    let report = create_memo(move || format!("Closed by {}", closed.get()));
    let press = beui::styled::Press::new().on_click(move || open.set(true));
    view! {
        <List spacing=40.0>
            <Interactive
                @test_id="modal.open"
                @node_ref=&anchor
                focusable=true
                presses={press.presses()}
                on_pointer={press.on_pointer()}
            >
                <Frame fill={AMBER} padding={Sides::symmetric(12.0, 6.0)}>
                    <Text color={INK}>"Open"</Text>
                </Frame>
            </Interactive>
            <beui::unstyled::Overlay
                anchor={anchor}
                placement={Placement::BELOW_START}
                policy={LayerPolicy::BlocksAll}
                open={open}
                on_dismiss={move |reason: Dismiss| {
                    closed.set(format!("{reason:?}"));
                    open.set(false);
                }}
            >
                <Frame fill={PAPER} padding={Sides::all(8.0)}>
                    <List spacing=8.0>
                        <Text color={INK} @node_ref=&inner_anchor>"Dialog"</Text>
                        <beui::unstyled::Overlay
                            anchor={inner_anchor}
                            placement={Placement::BELOW_START}
                            policy={LayerPolicy::Pass}
                            open=true
                            dismissable=false
                            on_dismiss={move |_: Dismiss| {}}
                        >
                            <Interactive @test_id="modal.inner" focusable=true>
                                <Frame fill={GREEN} padding={Sides::all(6.0)}>
                                    <Text color={INK}>"Pinned"</Text>
                                </Frame>
                            </Interactive>
                        </beui::unstyled::Overlay>
                    </List>
                </Frame>
            </beui::unstyled::Overlay>
            <Text color={INK}>{report}</Text>
        </List>
    }
}

fn previous(text: &str, at: usize) -> usize {
    text[..at]
        .char_indices()
        .last()
        .map_or(0, |(index, _)| index)
}

fn next(text: &str, at: usize) -> usize {
    text[at..]
        .chars()
        .next()
        .map_or(at, |next| at + next.len_utf8())
}

#[component]
fn EditingFixture() -> NodeId {
    let content = create_signal("ab cd".to_owned());
    let caret = create_signal(0_usize);
    let anchor = create_signal(None::<usize>);
    let selection = create_memo(move || {
        let at = caret.get();
        let from = anchor.get().unwrap_or(at);
        from.min(at)..from.max(at)
    });
    let font = FontId::monospace(16.0);
    let marks = create_memo(move || {
        let selected = selection.get();
        (!selected.is_empty())
            .then(|| TextMark::new(selected, AMBER))
            .into_iter()
            .collect::<Vec<_>>()
    });
    let glyphs = create_memo(move || {
        content.with(|text| {
            text.match_indices(' ')
                .map(|(index, _)| TextGlyph::new(index..index + 1, "\u{b7}", font, BLUE))
                .collect::<Vec<_>>()
        })
    });
    let carets = create_memo(move || vec![TextCaret::new(caret.get(), BLUE, 2.0)]);
    let text = view! {
        <Text
            color={INK}
            font={font}
            overflow={beui::Overflow::Visible}
            marks={marks}
            glyphs={glyphs}
            carets={carets}
        >
            {content}
        </Text>
    };
    let geometry = measure_text(text);
    let on_key = move |press: KeyPress| {
        if !press.pressed {
            return false;
        }
        let held = content.get_untracked();
        let at = caret.get_untracked();
        let moved = match press.key {
            Key::ArrowLeft => previous(&held, at),
            Key::ArrowRight => next(&held, at),
            Key::Home => 0,
            Key::End => held.len(),
            Key::Backspace => {
                let from = previous(&held, at);
                content.update(|text| text.replace_range(from..at, ""));
                anchor.set(None);
                caret.set(from);
                return true;
            }
            _ => return false,
        };
        match press.modifiers.shift {
            true if anchor.get_untracked().is_none() => anchor.set(Some(at)),
            true => {}
            false => anchor.set(None),
        }
        caret.set(moved);
        true
    };
    let on_text = move |typed: String| {
        let at = caret.get_untracked();
        content.update(|text| text.insert_str(at, &typed));
        anchor.set(None);
        caret.set(at + typed.len());
    };
    let on_pointer = move |input: PointerInput| {
        if input.stage == PointerStage::Down
            && let Some(index) = geometry
                .get_untracked()
                .and_then(|geometry| geometry.index_at(input.pos))
        {
            anchor.set(None);
            caret.set(index);
        }
        false
    };
    let report = create_memo(move || {
        let selected = selection.get();
        format!(
            "Text {} caret {} selected {}..{}",
            content.get(),
            caret.get(),
            selected.start,
            selected.end
        )
    });
    let round_trip = create_memo(move || {
        let at = caret.get();
        content.track();
        let Some(geometry) = geometry.get() else {
            return "Round trip unmeasured".to_owned();
        };
        let found = geometry
            .caret_rect(at, 2.0)
            .and_then(|rect| geometry.index_at(rect.center()));
        match found {
            Some(found) if found == at => "Round trip ok".to_owned(),
            found => format!("Round trip {at} to {found:?}"),
        }
    });
    view! {
        <List spacing=12.0>
            <Interactive
                @test_id="editing.field"
                focusable=true
                ime=true
                on_key={on_key}
                on_text={on_text}
                on_pointer={on_pointer}
            >
                <Frame width=240.0 padding={Sides::all(8.0)} fill={PAPER}>{text}</Frame>
            </Interactive>
            <Text color={INK}>{report}</Text>
            <Text color={INK}>{round_trip}</Text>
        </List>
    }
}

#[component]
fn TextItemFixture() -> NodeId {
    let stops = [0_usize, 3, 6];
    let step = create_signal(0_usize);
    let at = create_memo(move || Some(stops[step.get() % stops.len()]));
    let marker = view! {
        <Frame @test_id="text_item.marker" width=2.0 fill={BLUE} />
    };
    let text = view! {
        <Text color={INK} font={FontId::monospace(16.0)} overflow={beui::Overflow::Visible}>
            "ab cd"
            <Break />
            "ef"
            <TextItem at={at}>{marker}</TextItem>
        </Text>
    };
    let geometry = measure_text(text);
    let placed = measured_rect(marker);
    let report = create_memo(move || {
        let Some(at) = at.get() else {
            return "Marker hidden".to_owned();
        };
        let caret = geometry
            .get()
            .and_then(|geometry| geometry.caret_rect(at, 2.0));
        match (placed.get(), caret) {
            (Some(placed), Some(caret))
                if (placed.left() - caret.left()).abs() < 1.0
                    && (placed.top() - caret.top()).abs() < 1.0 =>
            {
                format!("Marker at {at} on its caret")
            }
            (placed, caret) => format!("Marker at {at} placed {placed:?} caret {caret:?}"),
        }
    });
    view! {
        <List spacing=12.0>
            <Frame width=240.0 padding={Sides::all(8.0)} fill={PAPER}>{text}</Frame>
            <Text color={INK}>{report}</Text>
            <Button
                id="text_item.next"
                label="Next"
                on_click={move || step.set(step.get_untracked() + 1)}
            />
        </List>
    }
}

/// The bytes of a text's lines, as it is laid out and as it is measured.
#[component]
fn TextLines() -> NodeId {
    let (content, font) = ("one two\n\nthree\n", FontId::monospace(16.0));
    let text = view! {
        <Text color={INK} font>{content}</Text>
    };
    let geometry = measure_text(text);
    let scale = beui::reactive::pixels_per_point();
    let fonts = use_font_changes();
    let bytes = |lines: Vec<beui::reactive::LineBox>| {
        let lines: Vec<String> = lines
            .iter()
            .map(|line| format!("{:?}", line.bytes))
            .collect();
        lines.join(" ")
    };
    let laid = create_memo(move || {
        let lines = geometry.get().map(|geometry| geometry.lines());
        format!("Laid {}", bytes(lines.unwrap_or_default()))
    });
    let measured = create_memo(move || {
        fonts.track();
        let layout = beui::TextLayout::wrapped(50.0);
        let block = lay_out_text(&[beui::TextRun::new(content, font)], layout, scale.get());
        format!(
            "Measured {}",
            bytes(block.map(|block| block.lines()).unwrap_or_default())
        )
    });
    view! {
        <List spacing=12.0>
            <Frame width=50.0 fill={PAPER}>{text}</Frame>
            <Text color={INK}>{laid}</Text>
            <Text color={INK}>{measured}</Text>
        </List>
    }
}

/// Where an item after a `Gap` sharing half the width lands: halfway across a wrapping `Text`,
/// and at its start in one that wraps nowhere, where a share has no room.
#[component]
fn TextGapFixture() -> NodeId {
    let placed = |overflow: beui::Overflow, id: &'static str| {
        let marker = view! {
            <Frame @test_id={id} width=2.0 height=10.0 fill={BLUE} />
        };
        let text = view! {
            <Text color={INK} overflow={overflow}>
                <Gap share=0.5 />
                <TextItem>{marker}</TextItem>
            </Text>
        };
        let text_rect = measured_rect(text);
        let marker_rect = measured_rect(marker);
        let offset = create_memo(move || {
            let (text, marker) = (text_rect.get()?, marker_rect.get()?);
            Some((marker.left() - text.left(), text.width()))
        });
        (text, offset)
    };
    let (wrapping, wrapped) = placed(beui::Overflow::default(), "text_gap.wrapping");
    let (visible, unwrapped) = placed(beui::Overflow::Visible, "text_gap.visible");
    let report = create_memo(move || match (wrapped.get(), unwrapped.get()) {
        (Some((half, width)), Some((none, _)))
            if (half - width / 2.0).abs() < 1.0 && none.abs() < 1.0 =>
        {
            "Gap shares half the width".to_owned()
        }
        (wrapped, unwrapped) => format!("Gap wrapped {wrapped:?} unwrapped {unwrapped:?}"),
    });
    // A caret at the end of a line stands past the gap that ends it, so a selection to there
    // covers the gap: the end caret of a text ending in a 30 pixel gap stands 30 pixels further
    // from its start than that of the same text without it.
    let span = |gapped: bool| {
        let text = match gapped {
            true => view! {
                <Text color={INK} overflow={beui::Overflow::Visible}>
                    "ab"
                    <Gap width=20.0 />
                    "c"
                    <Gap width=30.0 />
                </Text>
            },
            false => view! {
                <Text color={INK} overflow={beui::Overflow::Visible}>
                    "ab"
                    <Gap width=20.0 />
                    "c"
                </Text>
            },
        };
        let geometry = measure_text(text);
        let span = create_memo(move || {
            let geometry = geometry.get()?;
            Some(geometry.caret_rect(3, 2.0)?.left() - geometry.caret_rect(0, 2.0)?.left())
        });
        (text, span)
    };
    let (ended, with_gap) = span(true);
    let (bare, without_gap) = span(false);
    let end = create_memo(move || match (with_gap.get(), without_gap.get()) {
        (Some(with), Some(without)) if (with - without - 30.0).abs() < 1.0 => {
            "End caret past the gap".to_owned()
        }
        (with, without) => format!("End caret {with:?} without the gap {without:?}"),
    });
    view! {
        <List spacing=12.0>
            <Frame width=240.0 padding={Sides::all(8.0)} fill={PAPER}>{wrapping}</Frame>
            <Frame width=240.0 padding={Sides::all(8.0)} fill={PAPER}>{visible}</Frame>
            <Frame width=240.0 padding={Sides::all(8.0)} fill={PAPER}>{ended}</Frame>
            <Frame width=240.0 padding={Sides::all(8.0)} fill={PAPER}>{bare}</Frame>
            <Text color={INK}>{report}</Text>
            <Text color={INK}>{end}</Text>
        </List>
    }
}

#[component]
fn TextInputFixture() -> NodeId {
    let value = create_signal("ab cd".to_owned());
    let secret = create_signal(String::new());
    let sent = create_signal(0);
    let report = create_memo(move || format!("Value {}", value.get()));
    let hidden = create_memo(move || format!("Secret {}", secret.get()));
    let count = create_memo(move || format!("Sent {}", sent.get()));
    let lazy = create_signal(String::new());
    let api = ComponentRef::<beui::styled::TextInputApi>::new();
    let read = create_signal(String::from("Selection unread"));
    view! {
        <List spacing=12.0>
            <beui::styled::Form on_submit={move || sent.update(|sent| *sent += 1)}>
                <List spacing=12.0>
                    <Frame width=240.0>
                        <beui::styled::TextInput @test_id="text_input.field" value={value} api />
                    </Frame>
                    <Frame width=240.0>
                        <beui::styled::TextInput
                            @test_id="text_input.password"
                            value={secret}
                            label="Password"
                            kind={beui::styled::InputKind::Password}
                            name="password"
                            autocomplete="current-password"
                        />
                    </Frame>
                    <Frame width=240.0>
                        <beui::unstyled::TextInput
                            @test_id="text_input.lazy"
                            value={lazy}
                            placeholder=""
                            keyboard_on_focus=false
                            geometry={beui::styled::text_area_geometry(
                                beui::styled::TextSize::Body,
                                beui::styled::Padding::horizontal(beui::styled::Space::Md),
                            )}
                            text={|row: beui::unstyled::TextRowHandle| view! {
                                <beui::styled::FieldText row />
                            }}
                        >|handle: beui::unstyled::TextInputHandle| {
                            handle.field
                        }</beui::unstyled::TextInput>
                    </Frame>
                    <beui::styled::Button label="Send" submit=true />
                    <Text color={INK}>{report}</Text>
                    <Text color={INK}>{hidden}</Text>
                    <Text color={INK}>{count}</Text>
                </List>
            </beui::styled::Form>
            <beui::styled::Button
                label="Select 1 to 3"
                on_click={move || api.get().set_selection(1..3)}
            />
            <beui::styled::Button
                label="Select 5 to 9"
                on_click={move || api.get().set_selection(5..9)}
            />
            <beui::styled::Button
                label="Read selection"
                on_click={move || {
                    let api = api.get();
                    let ranges = api
                        .selection()
                        .iter()
                        .map(|range| format!("{}..{}", range.start, range.end))
                        .collect::<Vec<_>>();
                    let ranges = match ranges.is_empty() {
                        true => "none".to_owned(),
                        false => ranges.join(" "),
                    };
                    read.set(format!("Selection {ranges} caret {}", api.caret()));
                }}
            />
            <Text color={INK}>{read}</Text>
        </List>
    }
}
