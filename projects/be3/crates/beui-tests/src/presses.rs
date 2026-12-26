use beui::primitives::Interactive;
use beui::reactive::*;
use beui::styled::*;
use beui::{PointerButton, PointerInput, PointerPress, PointerStage, ScrollPosition};

/// `unstyled::Press` on both cores: a click, a release elsewhere, a secondary and a middle
/// press, a finger's tap, its drag and its hold, a click with no press before it (the
/// keyboard's or a screen reader's), and a finger a scroll takes. Every press the pad owns
/// ends (`open` counts those that have not), and its listener hears only what it does not own.
#[component]
pub fn PressFixture() -> NodeId {
    let clicks = create_signal(0_u32);
    let count = create_signal(0_u32);
    let secondary = create_signal(0_u32);
    let middle = create_signal(0_u32);
    let outer_middle = create_signal(0_u32);
    let open = create_signal(Vec::<beui::PointerId>::new());
    let listened = create_signal(false);
    let leaked = create_signal(false);
    let rows = create_signal(0_u32);
    // The stages the pad's last primary press was handed, in order, and a drag source's press.
    let stages = create_signal(Vec::<&'static str>::new());
    let source = create_signal((0_u32, 0_u32));
    let list = create_signal("start");
    let report = create_memo(move || {
        let listener = match (listened.get(), leaked.get()) {
            (_, true) => "heard an owned press",
            (true, false) => "yes",
            (false, false) => "no",
        };
        format!(
            "Clicks {}, secondary {}, middle {}, outer middle {}, open {}, listened {listener}",
            clicks.get(),
            secondary.get(),
            middle.get(),
            outer_middle.get(),
            open.with(Vec::len),
        )
    });
    let last = create_memo(move || format!("Last click count {}", count.get()));
    let heard = create_memo(move || format!("Last press {}", stages.get().join(" ")));
    let sourced = create_memo(move || {
        let (pressed, clicked) = source.get();
        format!("Source pressed {pressed}, clicked {clicked}")
    });
    let scrolled =
        create_memo(move || format!("Rows clicked {}, list at the {}", rows.get(), list.get()));
    let press = beui::styled::Press::new()
        .on_click(move || clicks.update(|clicks| *clicks += 1))
        .on_click_at(move |press: PointerPress| count.set(press.clicks))
        .on_secondary_press(move |_: PointerPress| {
            secondary.update(|count| *count += 1);
            true
        })
        .on_middle_click(move || middle.update(|count| *count += 1))
        .listening(move |input: PointerInput| {
            listened.set(true);
            if input.press.is_some() {
                leaked.set(true);
            }
            false
        });
    let recognise = press.on_pointer();
    // Keeps the primary presses the pad is handed until they end; a click with no press before
    // it ends none.
    let counted = move |input: PointerInput| {
        if input.press.is_some() && input.button == Some(PointerButton::Primary) {
            match input.stage {
                PointerStage::Down => {
                    open.update(|open| open.push(input.pointer));
                    stages.set(vec!["Down"]);
                }
                PointerStage::Up | PointerStage::Cancel => {
                    open.update(|open| open.retain(|pointer| *pointer != input.pointer));
                    let stage = match input.stage {
                        PointerStage::Up => "Up",
                        _ => "Cancel",
                    };
                    stages.update(|stages| stages.push(stage));
                }
                PointerStage::Move | PointerStage::Held => {}
            }
        }
        recognise.call(input)
    };
    let outer = beui::styled::Press::new().on_middle_click(move || {
        outer_middle.update(|count| *count += 1);
    });
    let row = beui::styled::Press::new()
        .on_click(move || rows.update(|rows| *rows += 1))
        .on_click_at(move |press: PointerPress| count.set(press.clicks));
    // An item that leaves the presses on its button to it, and takes a finger held on its link.
    let items = create_signal((0_u32, 0_u32));
    let holds = create_signal(0_u32);
    let held_report = create_memo(move || format!("Item held {}", holds.get()));
    let item_report = create_memo(move || {
        let (item, button) = items.get();
        format!("Item clicked {item}, its button {button}")
    });
    let item = beui::styled::Press::new()
        .on_click(move || items.update(|(item, _)| *item += 1))
        .on_secondary_press(move |_: PointerPress| {
            holds.update(|holds| *holds += 1);
            true
        });
    // A plain button: a finger held on it, which nothing takes the hold of, clicks when it
    // lifts.
    let plain_clicks = create_signal(0_u32);
    let plain_report = create_memo(move || format!("Plain clicks {}", plain_clicks.get()));
    let plain =
        beui::styled::Press::new().on_click(move || plain_clicks.update(|count| *count += 1));
    // A drag source that declines every carry, built on a Press as a draggable control is.
    let carried = beui::styled::Press::new()
        .on_press(move |_: PointerPress| source.update(|(pressed, _)| *pressed += 1))
        .on_click(move || source.update(|(_, clicked)| *clicked += 1));
    let drag_source =
        beui::styled::DragSource::new(Func::new(move |_: PointerPress| None::<beui::drag::Carry>))
            .drag(beui::styled::Drag::new().press(carried))
            .lifts_on_press(true)
            .build();
    view! {
        <List spacing=Space::Md>
            <List direction=beui::Direction::Horizontal spacing=Space::Md>
                <Interactive presses={outer.presses()} on_pointer={outer.on_pointer()}>
                    <Frame padding=Space::Md>
                        <Interactive
                            @test_id="press.pad"
                            presses={press.presses()}
                            on_pointer={counted}
                        >
                            <Frame width=Size::Custom(200.0) height=Size::Custom(80.0) />
                        </Interactive>
                    </Frame>
                </Interactive>
                <Frame @test_id="press.away" width=Size::Custom(80.0) height=Size::Custom(80.0) />
                <Interactive
                    @node_ref={&drag_source.node()}
                    presses={drag_source.presses()}
                    every_sample={drag_source.every_sample()}
                    on_pointer={drag_source.on_pointer()}
                    takes={drag_source.takes_none()}
                    @test_id="press.source"
                >
                    <beui::styled::CarryFace carried={drag_source.clone()}>
                        <Frame width=Size::Custom(80.0) height=Size::Custom(80.0) />
                    </beui::styled::CarryFace>
                </Interactive>
            </List>
            <Interactive
                @test_id="press.plain"
                presses={plain.presses()}
                on_pointer={plain.on_pointer()}
            >
                <Frame width=Size::Custom(80.0) height=Size::Custom(40.0) />
            </Interactive>
            <Text>{plain_report}</Text>
            <Text>{report}</Text>
            <Text>{last}</Text>
            <Text>{heard}</Text>
            <Text>{sourced}</Text>
            <Frame width=Size::Custom(240.0) height=Size::Custom(200.0)>
                <Scroll on_change={move |at: ScrollPosition| list.set(crate::rows::reach(at))}>
                    <ForEach value={(1..=20).collect::<Vec<u32>>()}>|index: u32|
                        <Interactive
                            @test_id={format!("press.row{index}")}
                            presses={row.presses()}
                            on_pointer={row.on_pointer()}
                        >
                            <Frame width=Size::Custom(240.0) height=Size::Custom(40.0)>
                                <Text>{format!("Row {index}")}</Text>
                            </Frame>
                        </Interactive>
                    </ForEach>
                </Scroll>
            </Frame>
            <Text>{scrolled}</Text>
            <Interactive
                @test_id="press.item"
                presses={item.presses()}
                on_pointer={item.on_pointer()}
                leaves_controls=true
            >
                <Frame width=Size::Custom(240.0) padding=Space::Md>
                    <List direction=beui::Direction::Horizontal spacing=Space::Md>
                        <Text>"An item"</Text>
                        <Button
                            label="Its button"
                            on_click={move || items.update(|(_, button)| *button += 1)}
                        />
                        <Link label="Elsewhere" href={Some("/elsewhere".to_owned())} />
                    </List>
                </Frame>
            </Interactive>
            <Text>{item_report}</Text>
            <Text>{held_report}</Text>
        </List>
    }
}

/// `unstyled::Drag` on both cores: a press moved less than the threshold drags nothing, and one
/// moved past it drags first at the point that crossed it, then at each move, and ends; a node
/// that hears every sample drags from the first move; a handle whose claim holds takes a finger
/// held still, then drags with it; and a repeating drag held still hears its place again.
#[component]
pub fn DragsFixture() -> NodeId {
    let drags = create_signal(0_u32);
    let first = create_signal(None::<beui::Pos2>);
    let ended = create_signal(0_u32);
    let sampled = create_signal(0_u32);
    let held = create_signal(0_u32);
    let handled = create_signal(0_u32);
    let repeats = create_signal(0_u32);
    let report = create_memo(move || {
        let first = first.get().map_or_else(
            || "nowhere".to_owned(),
            |at| format!("{:.0},{:.0}", at.x, at.y),
        );
        format!(
            "Dragged {}, first at {first}, ended {}",
            drags.get(),
            ended.get()
        )
    });
    let others = create_memo(move || {
        let repeated = match repeats.get() >= 2 {
            true => "repeated",
            false => "not repeated",
        };
        format!(
            "Sampled {}, held {}, handle dragged {}, {repeated}",
            sampled.get(),
            held.get(),
            handled.get()
        )
    });
    let pad = beui::styled::Drag::new()
        .on_drag(move |press: PointerPress| {
            drags.update(|drags| *drags += 1);
            if first.get_untracked().is_none() {
                first.set(Some(press.local));
            }
        })
        .on_drag_end(move |_: beui::styled::DragEnd| ended.update(|ended| *ended += 1));
    let pen = beui::styled::Drag::new()
        .every_sample(true)
        .on_drag(move |_: PointerPress| sampled.update(|count| *count += 1));
    let handle = beui::styled::Drag::new()
        .on_held(move |_: PointerPress| held.update(|count| *count += 1))
        .on_drag(move |_: PointerPress| handled.update(|count| *count += 1));
    let repeat = beui::styled::Drag::new()
        .repeat(true)
        .on_drag(move |_: PointerPress| repeats.update(|count| *count += 1));
    // A hold settles once for its finger: a keeper with a secondary taker inside it, and one
    // with a dragging owner around it, each takes the hold, and the others lose the press.
    let (kept, inner_menus, inner_cancels) = (
        create_signal(0_u32),
        create_signal(0_u32),
        create_signal(0_u32),
    );
    let (kept_too, outer_drags, outer_cancels) = (
        create_signal(0_u32),
        create_signal(0_u32),
        create_signal(0_u32),
    );
    let holds = create_memo(move || {
        format!(
            "Kept {}, inner menus {}, inner cancelled {}; kept {}, outer dragged {}, outer cancelled {}",
            kept.get(),
            inner_menus.get(),
            inner_cancels.get(),
            kept_too.get(),
            outer_drags.get(),
            outer_cancels.get()
        )
    });
    let keeper =
        beui::styled::Drag::new().on_held(move |_: PointerPress| kept.update(|count| *count += 1));
    let inner = beui::styled::Press::new()
        .on_secondary_press(move |_: PointerPress| {
            inner_menus.update(|count| *count += 1);
            true
        })
        .on_cancel(move || inner_cancels.update(|count| *count += 1));
    let keeper_too = beui::styled::Drag::new()
        .on_held(move |_: PointerPress| kept_too.update(|count| *count += 1));
    let outer = beui::styled::Drag::new()
        .on_drag(move |_: PointerPress| outer_drags.update(|count| *count += 1))
        .press(
            beui::styled::Press::new().on_cancel(move || outer_cancels.update(|count| *count += 1)),
        );
    view! {
        <List spacing=Space::Md>
            <List direction=beui::Direction::Horizontal spacing=Space::Md>
                <Interactive
                    @test_id="drags.pad"
                    presses={pad.presses()}
                    on_pointer={pad.on_pointer()}
                >
                    <Frame width=Size::Custom(160.0) height=Size::Custom(80.0) />
                </Interactive>
                <Interactive
                    @test_id="drags.pen"
                    every_sample={pen.samples_every_move()}
                    presses={pen.presses()}
                    on_pointer={pen.on_pointer()}
                >
                    <Frame width=Size::Custom(80.0) height=Size::Custom(80.0) />
                </Interactive>
                <Interactive
                    @test_id="drags.handle"
                    takes={beui::FingerClaim::after_hold()}
                    presses={handle.presses()}
                    on_pointer={handle.on_pointer()}
                >
                    <Frame width=Size::Custom(80.0) height=Size::Custom(80.0) />
                </Interactive>
                <Interactive
                    @test_id="drags.repeat"
                    presses={repeat.presses()}
                    on_pointer={repeat.on_pointer()}
                >
                    <Frame width=Size::Custom(80.0) height=Size::Custom(80.0) />
                </Interactive>
            </List>
            <List direction=beui::Direction::Horizontal spacing=Space::Md>
                <Interactive
                    @test_id="drags.keeper"
                    takes={beui::FingerClaim::after_hold()}
                    presses={keeper.presses()}
                    on_pointer={keeper.on_pointer()}
                >
                    <Frame padding=Space::Md>
                        <Interactive
                            @test_id="drags.inner"
                            presses={inner.presses()}
                            on_pointer={inner.on_pointer()}
                        >
                            <Frame width=Size::Custom(60.0) height=Size::Custom(60.0) />
                        </Interactive>
                    </Frame>
                </Interactive>
                <Interactive
                    @test_id="drags.outer"
                    presses={outer.presses()}
                    on_pointer={outer.on_pointer()}
                >
                    <Frame padding=Space::Md>
                        <Interactive
                            @test_id="drags.kept"
                            takes={beui::FingerClaim::after_hold()}
                            presses={keeper_too.presses()}
                            on_pointer={keeper_too.on_pointer()}
                        >
                            <Frame width=Size::Custom(60.0) height=Size::Custom(60.0) />
                        </Interactive>
                    </Frame>
                </Interactive>
            </List>
            <Text>{report}</Text>
            <Text>{others}</Text>
            <Text>{holds}</Text>
        </List>
    }
}
