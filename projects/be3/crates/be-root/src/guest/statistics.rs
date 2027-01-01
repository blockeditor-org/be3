//! The panel of its host's statistics and the graph of its memory over time.

use super::*;
use beui::canvas::Drawing;
use beui::icons::ICON_COPY;

/// The host's statistics as its debug panels show them: a row a measurement, under headings,
/// its performance first and then its memory, scrolling, under the button that copies how the
/// host's last frames went.
#[component]
pub(super) fn StatisticsPanel(
    statistics: Signal<HostStatistics>,
    history: Signal<MemoryMinutes>,
    recording: Signal<Option<Recording>>,
    on_copy: Callback<()>,
    on_quit: Callback<()>,
) -> NodeId {
    let rows = create_memo(move || {
        statistics.with(|statistics| {
            let mut rows = statistics.performance.clone();
            rows.extend(statistics.memory.iter().cloned());
            rows
        })
    });
    let keys = create_memo(move || (0..rows.with(Vec::len)).collect::<Vec<_>>());
    let file = create_memo(move || {
        statistics.with(|statistics| {
            statistics
                .memory_file
                .as_ref()
                .map(|file| format!("Memory is written to {file}"))
                .unwrap_or_default()
        })
    });
    view! {
        <Page title=STATISTICS_TITLE>
            <List spacing=Space::Xs>
                <Toolbar>||
                    <Button
                        label="Copy performance report"
                        glyph=ICON_COPY
                        @test_id="performance.copy-report"
                        on_click={move || on_copy.call(())}
                    />
                </Toolbar>
                <Records recording={recording} on_quit={on_quit} />
                <MemoryGraph history={history} />
                <StatisticLine
                    row={create_memo(|| Some(StatisticRow {
                        heading: true,
                        name: "Measurement".to_owned(),
                        current: "Latest".to_owned(),
                        average: "Average".to_owned(),
                        peak: "Peak".to_owned(),
                    }))}
                />
                <ForEach value={keys}>|index: usize| {
                    let row = create_memo(move || rows.with(|rows| rows.get(index).cloned()));
                    view! {
                        <StatisticLine row />
                    }
                }</ForEach>
                <Text size=TextSize::Small color=TextColor::Muted>{file}</Text>
            </List>
        </Page>
    }
}

/// Whether the host records for bug reports, and the reports there are: nothing under a host that
/// cannot record.
#[component]
fn Records(recording: Signal<Option<Recording>>, on_quit: Callback<()>) -> NodeId {
    let can = create_memo(move || recording.with(Option::is_some));
    let on = create_memo(move || recording.get().is_some_and(|recording| recording.next));
    let starts = create_memo(move || {
        recording
            .get()
            .is_some_and(|recording| recording.next && !recording.now)
    });
    let record = Callback::new(move |on: bool| {
        recording.set(recording.get_untracked().map(|recording| Recording {
            now: recording.now && on,
            next: on,
        }));
        be_wasm_ops::guest::spawn(async move {
            // A host that cannot hear it has stopped, which the root hears from its frames.
            let _ = host::record(on).await;
        });
    });
    let show = || {
        be_wasm_ops::guest::spawn(async {
            let _ = host::show_reports().await;
        });
    };
    view! {
        <List spacing=Space::Sm>
            <Show value={can}>
                <List direction=Direction::Horizontal spacing=Space::Md wrap=true>
                    <Frame @test_id="performance.record">
                        <Switch label="Record for bug reports" on={Binding::new(on, record)} />
                    </Frame>
                    <Button label="Reports" @test_id="performance.reports" on_click={show} />
                </List>
            </Show>
            <Show value={starts}>
                <List direction=Direction::Horizontal spacing=Space::Md wrap=true>
                    <Text style=TextStyle::CAPTION>
                        "Recording begins when the app next starts. It keeps what is in the \
                         workspace, its keys and links too, so use one meant for testing."
                    </Text>
                    <Button
                        label="Quit now"
                        @test_id="performance.quit"
                        on_click={move || on_quit.call(())}
                    />
                </List>
            </Show>
        </List>
    }
}

/// The host's memory over time: resident, anonymous, shared and wasm memory a point a minute, each
/// line in its own colour role, against a top of the peak resident size rounded up to 64 MiB, a gap
/// of more than two minutes breaking a line, each line's name below it in its colour. Nothing shows
/// until a minute is measured.
#[component]
pub(super) fn MemoryGraph(history: Signal<MemoryMinutes>) -> NodeId {
    let measured = create_memo(move || history.with(|history| !history.points.is_empty()));
    view! {
        <Show
            value={measured}
            fallback={|| view! {
                <Frame />
            }}
        >
            <MemoryDrawing history={history} />
        </Show>
    }
}

/// The graph itself, drawn each time the minutes or the theme change.
#[component]
pub(super) fn MemoryDrawing(history: Signal<MemoryMinutes>) -> NodeId {
    let theme = use_theme();
    let draw: Prop<Draw> = Prop::dynamic(move || {
        let history = history.get();
        let colors = [
            theme.accent.get(),
            theme.success.get(),
            theme.warning.get(),
            theme.danger.get(),
        ];
        let border = theme.border.get();
        Rc::new(move |painter: &Painter, rect: Rect| {
            draw_memory(painter, rect, &history, colors, border);
        }) as Draw
    });
    view! {
        <List spacing=Space::Xs2>
            <Frame height={Size::Custom(MEMORY_GRAPH_HEIGHT)}>
                <Drawing draw />
            </Frame>
            <List direction=Direction::Horizontal spacing=Space::Md>
                <Text size=TextSize::Small color=TextColor::Accent>"Resident"</Text>
                <Text size=TextSize::Small color=TextColor::Success>"Anonymous"</Text>
                <Text size=TextSize::Small color=TextColor::Warning>"Shared"</Text>
                <Text size=TextSize::Small color=TextColor::Danger>"Wasm"</Text>
            </List>
        </List>
    }
}

/// The memory graph's height, in points.
pub(super) const MEMORY_GRAPH_HEIGHT: f32 = 60.0;

pub(super) fn draw_memory(
    painter: &Painter,
    rect: Rect,
    history: &MemoryMinutes,
    colors: [beui::Color; 4],
    border: beui::Color,
) {
    painter.rect_stroke(rect, 0.0, 1.0, border);
    let Some(first) = history.points.first() else {
        return;
    };
    const STEP: u64 = 64 << 20;
    let peak = history
        .points
        .iter()
        .map(|point| point.resident)
        .max()
        .unwrap_or(0);
    let top = peak.div_ceil(STEP).max(1) * STEP;
    let span = history.now.saturating_sub(first.at).max(60) as f32;
    let at = |point: &be_wasm_root_api::MemoryPoint, value: u64| {
        pos2(
            rect.left() + rect.width() * point.at.saturating_sub(first.at) as f32 / span,
            rect.bottom() - rect.height() * value as f32 / top as f32,
        )
    };
    let lines: [fn(&be_wasm_root_api::MemoryPoint) -> u64; 4] = [
        |point| point.resident,
        |point| point.anonymous,
        |point| point.shared,
        |point| point.wasm,
    ];
    for (line, color) in lines.into_iter().zip(colors).rev() {
        let mut path = beui::Path::new();
        let mut previous: Option<u64> = None;
        for point in &history.points {
            let spot = at(point, line(point));
            path = match previous {
                Some(before) if point.at.saturating_sub(before) <= 120 => path.line_to(spot),
                _ => path.move_to(spot),
            };
            previous = Some(point.at);
        }
        if let [only] = history.points.as_slice() {
            path = path.line_to(pos2(rect.right(), at(only, line(only)).y));
        }
        painter.stroke_path(
            &path,
            &beui::Stroke::new(1.5).join(beui::LineJoin::Round),
            color,
        );
    }
}

/// One row of the host's statistics: its name, and its latest value, average and peak, each
/// right-aligned in a column of its own.
#[component]
pub(super) fn StatisticLine(row: Memo<Option<StatisticRow>>) -> NodeId {
    let cell = |read: fn(&StatisticRow) -> String| {
        create_memo(move || row.with(|row| row.as_ref().map(read).unwrap_or_default()))
    };
    let name = cell(|row| row.name.clone());
    let current = cell(|row| row.current.clone());
    let average = cell(|row| row.average.clone());
    let peak = cell(|row| row.peak.clone());
    let weight =
        create_memo(
            move || match row.with(|row| row.as_ref().is_some_and(|row| row.heading)) {
                true => Weight::Semibold,
                false => Weight::Regular,
            },
        );
    view! {
        <List direction=Direction::Horizontal spacing=Space::Sm>
            <ListItem grow=1.0>
                <Text overflow=Overflow::Ellipsis size=TextSize::Small weight={weight}>{name}</Text>
            </ListItem>
            <StatisticCell value={current} weight={weight} />
            <StatisticCell value={average} weight={weight} />
            <StatisticCell value={peak} weight={weight} />
        </List>
    }
}

/// One value of a row, right-aligned in its column.
#[component]
pub(super) fn StatisticCell(value: Memo<String>, weight: Memo<Weight>) -> NodeId {
    view! {
        <Frame width=Size::Xl3>
            <Text size=TextSize::Small family=Family::Mono weight={weight} align=TextAlign::End>
                {value}
            </Text>
        </Frame>
    }
}
