use super::INSPECTOR;
use super::actions::CanvasActions;
use super::paint::resolve_color;
use super::sidebar::{set_foreground, styled_entities};
use super::state::{CanvasState, CommonValue, common_value};
use super::style::{STROKES, StylePopover};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::dock::DockMode;
use be_sdk_beui::beui::dock::DockingLayout;
use be_sdk_beui::beui::icons::ICON_SLIDERS_HORIZONTAL;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_type_infinite_canvas::{CanvasColor, CanvasProfile};
use beui::{Align, Direction, KeptClear};

#[component]
pub(crate) fn SelectionTools(
    state: CanvasState,
    layout: DockingLayout<&'static str>,
    direction: Memo<Direction>,
) -> NodeId {
    let mode = layout.mode();
    let prototyping = create_memo(move || state.profile.get() == CanvasProfile::Prototyping);
    let vector = create_memo(move || !prototyping.get());
    let chosen = create_memo(move || !state.selection.get().is_empty());
    let inspectable = create_memo(move || vector.get() && mode.get() != DockMode::Tiled);
    let colored = create_memo(move || vector.get() && !styled_entities(state).is_empty());
    let value = create_memo(move || {
        common_value(
            styled_entities(state)
                .iter()
                .map(|entity| entity.style.stroke_color),
        )
    });
    let actions = use_context::<CanvasActions>().expect("the canvas provides its actions");
    // Only what can be done with what is selected, so all of it fits across a phone.
    let shown = {
        let of = |action: &Action, when: Memo<bool>| (action.clone(), when);
        let can = |action: &Action| {
            let enabled = action.enabled();
            create_memo(move || enabled.get())
        };
        let locks = can(&actions.lock);
        [
            of(
                &actions.open,
                create_memo(move || state.selected_block().is_some()),
            ),
            of(&actions.duplicate, chosen),
            of(&actions.group, can(&actions.group)),
            of(&actions.ungroup, can(&actions.ungroup)),
            of(&actions.lock, locks),
            of(
                &actions.unlock,
                create_memo(move || chosen.get() && !locks.get()),
            ),
            of(&actions.front, locks),
            of(&actions.delete, can(&actions.delete)),
        ]
    };
    let bind_lines = actions.bind_lines.clone();
    let lining = create_memo(move || state.tool.get().draws_a_line());
    let tune = move || layout.open(&INSPECTOR);
    let bar = view! {
        <Frame
            fill=ColorRole::Surface
            border={Border::DEFAULT}
            radius=Radius::Card
            padding=Space::Sm
            @test_id={"infinite-canvas.selection-bar"}
        >
            <Toolbar label="Selection" direction={direction} spacing=Space::Xs>||
                <Show value={prototyping}>
                    <StylePopover state={state} />
                </Show>
                <Show value={lining}>|| {
                    let bind_lines = bind_lines.clone(); view! {
                        <ToggleButton
                            icon_only=true
                            action={bind_lines}
                            @test_id={"infinite-canvas.bind-lines"}
                        />
                    }
                }</Show>
                <Show value={colored}>
                    <List direction={direction} align=Align::Center spacing=Space::Xs2>
                        <ForEach value={(0..STROKES.len()).collect::<Vec<usize>>()}>|index: usize| {
                            let (name, color) = STROKES[index];
                            view! {
                                <Swatch
                                    kind="color"
                                    name
                                    color
                                    value
                                    on_pick={move |color| set_foreground(state, color)}
                                />
                            }
                        }</ForEach>
                    </List>
                </Show>
                <ForEach value={(0..shown.len()).collect::<Vec<usize>>()}>|index: usize| {
                    let (action, when) = shown[index].clone();
                    view! {
                        <Show value={when}>|| {
                            let action = action.clone(); view! {
                                <SelectionButton action />
                            }
                        }</Show>
                    }
                }</ForEach>
                <Show value={inspectable}>
                    <Button
                        icon_only=true
                        glyph=ICON_SLIDERS_HORIZONTAL
                        label="Inspector"
                        @test_id={"infinite-canvas.inspect"}
                        on_click={tune}
                    />
                </Show>
            </Toolbar>
        </Frame>
    };
    keep_clear(bar, KeptClear::Control);
    bar
}

#[component]
fn SelectionButton(action: Action) -> NodeId {
    let id = action
        .id()
        .replace("canvas.", "infinite-canvas.selection-bar.");
    view! {
        <Button icon_only=true @test_id={id} action />
    }
}

#[component]
pub(crate) fn Swatch(
    kind: &'static str,
    name: &'static str,
    color: CanvasColor,
    value: Memo<CommonValue<CanvasColor>>,
    on_pick: Callback<CanvasColor>,
) -> NodeId {
    let theme = use_theme();
    let fill =
        create_memo(move || resolve_color(color, beui::reactive::resolve_color(theme.text.get())));
    let chosen = create_memo(move || value.get() == CommonValue::Uniform(color));
    view! {
        <SwatchButton
            color={fill}
            label={format!("{name} {kind}")}
            selected={chosen}
            @test_id={format!("infinite-canvas.{kind}.{name}")}
            on_click={move || on_pick.call(color)}
        />
    }
}
