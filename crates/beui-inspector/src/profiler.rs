use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use beui_components_styled::*;
use beui_core::performance::{FramePerformance, PerformanceTimings, SAMPLE_CAPACITY};
use beui_types::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Direction};

/// One 60 Hz frame: the line across the chart.
const BUDGET: Duration = Duration::from_micros(16_667);
const SPACING: Space = Space::Xs;

/// The phases of a frame the chart stacks, bottom first, with what each reads.
const PHASES: [(&str, fn(&PerformanceTimings) -> Duration); 5] = [
    ("Layout", |timings| timings.layout),
    ("Interaction", |timings| timings.interaction),
    ("Paint", |timings| timings.paint),
    ("Accessibility", |timings| timings.accessibility),
    ("Other", |timings| timings.other),
];

fn series() -> Vec<ChartSeries> {
    PHASES
        .iter()
        .zip(ColorRole::CHART)
        .map(|((label, _), color)| ChartSeries::new(*label, color))
        .collect()
}

fn milliseconds(duration: Duration) -> f32 {
    duration.as_secs_f32() * 1_000.0
}

/// The last frames a document showed, each a bar of the time its phases took, in milliseconds
/// against one 60 Hz frame. The frame pointed at is told of below the chart, else the one
/// picked (clicked, or reached by the keys), which stays told of as newer frames arrive, else
/// the newest. `paused` keeps the frames shown while the document goes on measuring.
#[component]
pub fn FrameProfiler(frames: Prop<Frames>, paused: Binding<bool>) -> NodeId {
    let shown = create_memo(move |last: Option<&Frames>| match (paused.get(), last) {
        (true, Some(last)) => last.clone(),
        _ => frames.get(),
    });
    let bars = create_memo(move || {
        shown.with(|frames| {
            frames
                .iter()
                .map(|frame| ChartBar {
                    key: frame.number,
                    values: PHASES
                        .iter()
                        .map(|(_, read)| milliseconds(read(&frame.timings)))
                        .collect(),
                })
                .collect::<Rc<[ChartBar]>>()
        })
    });
    let picked = create_signal(None::<u64>);
    let hovered = create_signal(None::<u64>);
    let told = create_memo(move || {
        let wanted = [hovered.get(), picked.get()];
        shown.with(|frames| {
            wanted
                .into_iter()
                .flatten()
                .find_map(|number| frames.iter().find(|frame| frame.number == number))
                .or_else(|| frames.last())
                .copied()
        })
    });
    let summary = create_memo(move || match told.get() {
        Some(frame) => format!(
            "Frame {}: {:.3} ms | {} layout passes | paint {} | {} nodes | {} shapes",
            frame.number,
            milliseconds(frame.timings.total),
            frame.layout_passes,
            if frame.painted { "ran" } else { "cached" },
            frame.nodes,
            frame.shapes
        ),
        None => "Waiting for a document update".to_owned(),
    });
    let values = create_memo(move || {
        told.get()
            .map(|frame| {
                PHASES
                    .iter()
                    .map(|(_, read)| format!("{:.3} ms", milliseconds(read(&frame.timings))))
                    .collect::<Vec<String>>()
            })
            .unwrap_or_default()
    });
    let pause_label = create_memo(move || match paused.get() {
        true => "Resume".to_owned(),
        false => "Pause".to_owned(),
    });
    let text = move |number: u64| {
        shown.with_untracked(|frames| {
            frames
                .iter()
                .find(|frame| frame.number == number)
                .map(|frame| {
                    format!(
                        "Frame {number}: {:.3} ms",
                        milliseconds(frame.timings.total)
                    )
                })
                .unwrap_or_default()
        })
    };
    view! {
        <List spacing=SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                <ListItem grow=1.0>
                    <Text style=TextStyle::HEADING>"Frames"</Text>
                </ListItem>
                <Button
                    @test_id={"inspector.performance.pause"}
                    label={pause_label}
                    variant=ButtonVariant::Secondary
                    on_click={move || paused.set(!paused.get_untracked())}
                />
            </List>
            <BarChart
                @test_id={"inspector.performance.frames"}
                bars
                series={series()}
                slots=SAMPLE_CAPACITY
                top={milliseconds(BUDGET) * 2.0}
                reference={Some(milliseconds(BUDGET))}
                picked={Binding::from(picked)}
                label="Frame times"
                text
                on_hover_change={hovered}
            />
            <Text style=TextStyle::CAPTION>
                "The line is one 60 Hz frame. Point at or click a frame, or use the arrow keys; Escape lets it go."
            </Text>
            <Text @test_id={"inspector.performance.frame"} style=TextStyle::CODE>{summary}</Text>
            <ChartLegend series={series()} values />
        </List>
    }
}

/// The frames a profiler shows, which compare by identity: each new set of frames is a snapshot
/// of its own (`PerformanceSnapshot::frames`), and the ones kept while paused are the same
/// snapshot, so a memo of them never compares every frame to tell.
#[derive(Clone)]
pub struct Frames(pub Arc<[FramePerformance]>);

impl PartialEq for Frames {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::ops::Deref for Frames {
    type Target = [FramePerformance];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
