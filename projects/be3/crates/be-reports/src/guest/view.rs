//! What it shows: the strip, or the list over the whole window.

use be_wasm_root_api::Report;
use beui::{
    Align, Align2, Direction, Justify, NodeId, Overflow,
    datetime::{DateTime, HourCycle},
    icons::*,
    styled::*,
};

use super::*;

/// How long the strip says that a moment was marked.
const MARKED: Duration = Duration::from_secs(4);

/// What is in the reports, whose recordings reach back to `since`.
fn privacy(since: Option<String>) -> String {
    let since = since.map_or_else(String::new, |since| format!(" since {since}"));
    format!(
        "Each report holds a picture of the window, what you write here, how fast the app ran, the \
         device and the app's version, why anything stopped, and what you did and what was \
         open{since}: its text, names and pictures, contacts' names and emails, what you pasted, \
         and whatever a terminal showed, passwords typed there or in ordinary text included. Left \
         out are password fields, your account's keys, and an app once it is given a password or \
         key. The reports stay on this device until you save them somewhere or delete them."
    )
}

/// The moment `nanos` since the Unix epoch, by its day and time.
fn moment(nanos: u64, offset: i32) -> String {
    let at = local(nanos, offset);
    format!(
        "{} {}, {}",
        at.date.day,
        at.date.month_name(),
        at.time.format(HourCycle::H24)
    )
}

#[component]
pub(super) fn Reports(
    shown: Shown,
    on_pictured: Callback<u64>,
    on_save: Callback<Vec<u64>>,
) -> NodeId {
    let open = create_memo(move || shown.reporting.with(|reporting| reporting.open));
    create_effect_on_change(
        move || open.get(),
        move |open, _| {
            if !open {
                delete_now(shown);
            }
        },
    );
    view! {
        <Show
            value={open}
            fallback={move || view! {
                <Strip shown />
            }}
        >
            <Listed shown on_pictured={on_pictured} on_save={on_save} />
        </Show>
    }
}

/// Deletes what the person deleted since the list opened, which it offers no more to bring back.
fn delete_now(shown: Shown) {
    let deleted = shown.deleted.get_untracked();
    if !deleted.is_empty() {
        shown.deleted.set(BTreeSet::new());
        tell(reports::delete(deleted.into_iter().collect()));
    }
}

/// The strip: a tap on it marks a moment, and its end opens the list.
#[component]
fn Strip(shown: Shown) -> NodeId {
    let reporting = shown.reporting;
    let marked = create_memo(move || reporting.with(|reporting| reporting.marked));
    let says = create_signal(false);
    let over = create_timer(move || {
        says.set(false);
        None
    });
    create_effect_on_change(
        move || marked.get(),
        move |_, _| {
            says.set(true);
            over.restart(MARKED);
        },
    );
    let label = create_memo(move || match marked.get().filter(|_| says.get()) {
        Some(at) => format!(
            "Marked {}",
            local(at, shown.utc_offset.get())
                .time
                .format(HourCycle::H24)
        ),
        None => match reporting.with(|reporting| reporting.left_out.join(", ")) {
            none if none.is_empty() => "Tap here when something goes wrong".to_owned(),
            left_out => format!("Tap when something goes wrong. Not recorded: {left_out}"),
        },
    });
    let said = create_memo(move || match says.get() {
        true => label.get(),
        false => String::new(),
    });
    let color = create_memo(move || match says.get() {
        true => TextColor::Success,
        false => TextColor::Muted,
    });
    let count = create_memo(
        move || match reporting.with(|reporting| reporting.reports.len()) {
            0 => "Reports".to_owned(),
            count => format!("Reports ({count})"),
        },
    );
    view! {
        <Frame fill=ColorRole::Surface>
            <List direction=Direction::Horizontal spacing=Space::None>
                <ListItem grow=1.0>
                    <Pressable
                        label="Mark this moment"
                        radius=Radius::None
                        padding={Padding::symmetric(Space::Md, Space::None)}
                        @test_id="reports.mark"
                        on_click={move || tell(reports::mark())}
                    >|_handle|
                        <Line glyph=ICON_BUG label={label} color={color} />
                    </Pressable>
                </ListItem>
                <Status said={said} />
                <Pressable
                    label={count}
                    radius=Radius::None
                    padding={Padding::symmetric(Space::Md, Space::None)}
                    @test_id="reports.open"
                    on_click={move || tell(reports::open(true))}
                >|_handle|
                    <Frame align=Align2::CENTER>
                        <Text size=TextSize::Xs color=TextColor::Accent>{count}</Text>
                    </Frame>
                </Pressable>
            </List>
        </Frame>
    }
}

#[component]
fn Line(glyph: Glyph, label: Memo<String>, color: Memo<TextColor>) -> NodeId {
    view! {
        <List direction=Direction::Horizontal spacing=Space::Xs align=Align::Center>
            <Text size=TextSize::Xs color>
                <Icon glyph />
            </Text>
            <ListItem grow=1.0>
                <Text size=TextSize::Xs color overflow=Overflow::Ellipsis>{label}</Text>
            </ListItem>
        </List>
    }
}

/// The list, or what stopped with the list under it.
#[component]
fn Listed(shown: Shown, on_pictured: Callback<u64>, on_save: Callback<Vec<u64>>) -> NodeId {
    let reporting = shown.reporting;
    let stopped = create_memo(move || reporting.with(|reporting| reporting.stopped.clone()));
    let ids = create_memo(move || {
        reporting.with(|reporting| {
            let reports = reporting.reports.iter();
            reports.map(|report| report.id).collect::<Vec<_>>()
        })
    });
    let left_out = create_signal(BTreeSet::<u64>::new());
    let chosen = create_memo(move || {
        let mut ids = ids.get();
        left_out.with(|left_out| ids.retain(|id| !left_out.contains(id)));
        (shown.deleted).with(|deleted| ids.retain(|id| !deleted.contains(id)));
        ids
    });
    let some = create_memo(move || ids.with(|ids| !ids.is_empty()));
    let saving = create_memo(move || shown.save.with(|save| *save == Save::Asked));
    let shares = create_memo(move || reporting.with(|reporting| reporting.shares));
    let save_label = create_memo(move || {
        let does = if shares.get() { "Share" } else { "Save" };
        match chosen.with(Vec::len) {
            1 => format!("{does} 1 report"),
            count => format!("{does} {count} reports"),
        }
    });
    let holds = create_memo(move || {
        let since = reporting.with(|reporting| reporting.since);
        privacy(since.map(|since| moment(since, shown.utc_offset.get())))
    });
    view! {
        <Page
            title={move || match stopped.with(Option::is_some) {
                true => "The app stopped".to_owned(),
                false => "Reports".to_owned(),
            }}
            description={move || match stopped.get() {
                Some(why) => format!("It stopped because {why}. {}", holds.get()),
                None => holds.get(),
            }}
            narrow=true
        >
            <List
                direction=Direction::Horizontal
                spacing=Space::Sm
                justify=Justify::SpaceBetween
                wrap=true
            >
                <Show
                    value={move || stopped.with(Option::is_some)}
                    fallback={|| view! {
                        <Button
                            label="Back"
                            glyph=ICON_ARROW_LEFT
                            @test_id="reports.back"
                            on_click={|| tell(reports::open(false))}
                        />
                    }}
                >
                    <Button
                        label="Close the app"
                        glyph=ICON_X
                        @test_id="reports.close"
                        on_click={move || {
                            delete_now(shown);
                            tell(reports::close());
                        }}
                    />
                </Show>
                <Show value={some}>
                    <Button
                        label={save_label}
                        glyph={move || Some(if shares.get() { ICON_SHARE_2 } else { ICON_DOWNLOAD })}
                        role=ButtonRole::Primary
                        busy={saving}
                        disabled={move || chosen.with(Vec::is_empty)}
                        @test_id="reports.save"
                        on_click={move || on_save.call(chosen.get_untracked())}
                    />
                </Show>
            </List>
            <Saved shown />
            <Show
                value={some}
                fallback={move || view! {
                    <EmptyState
                        title="No reports yet"
                        message={move || match reporting.with(|reporting| reporting.recording) {
                            true => {
                                "Tap the strip at the top of the window when something goes wrong. \
                                 On a keyboard, Ctrl+Shift+F12 does the same."
                            }
                            false => {
                                "Turn on recording in the performance panel to mark when something \
                                 goes wrong."
                            }
                        }.to_owned()}
                    />
                }}
            >
                <List spacing=Space::Md>
                    <ForEach value={ids}>|id: u64|
                        <Row id shown left_out={left_out} on_pictured={on_pictured} />
                    </ForEach>
                </List>
            </Show>
        </Page>
    }
}

/// What came of saving, which offers to delete what was saved.
#[component]
fn Saved(shown: Shown) -> NodeId {
    let save = shown.save;
    let shares = move || shown.reporting.with(|reporting| reporting.shares);
    let says = create_memo(move || {
        save.with(|save| match save {
            Save::None | Save::Asked => None,
            Save::Done { saved, .. } => {
                let mut says = match &saved.kept {
                    Some(kept) => format!(
                        "The file could not be saved elsewhere ({}). It is at {}.",
                        kept.why, kept.path
                    ),
                    None if shares() => String::new(),
                    None => "Saved.".to_owned(),
                };
                let of = |ids: &[u64]| {
                    let offset = shown.utc_offset.get();
                    shown.reporting.with(|reporting| {
                        let mut reports = reporting.reports.clone();
                        reports.retain(|report| ids.contains(&report.id));
                        let of = reports.iter().map(|report| moment(report.marked, offset));
                        of.collect::<Vec<_>>().join("; ")
                    })
                };
                if !saved.without.is_empty() {
                    says += &format!(
                        " To keep the file small it has only some of the recordings of the \
                         reports of {}: take fewer at once to have more.",
                        of(&saved.without)
                    );
                }
                if !saved.small.is_empty() {
                    says += &format!(
                        " It has only small pictures in the reports of {}.",
                        of(&saved.small)
                    );
                }
                says += match shares() {
                    true => " Once they are sent, you can delete the reports from this device.",
                    false => " Delete the saved reports from this device?",
                };
                Some(says.trim_start().to_owned())
            }
            Save::Failed(why) => Some(format!("The reports could not be saved: {why}")),
        })
    });
    let done = create_memo(move || save.with(|save| matches!(save, Save::Done { .. })));
    let delete = move || {
        if let Save::Done { reports, .. } = save.get_untracked() {
            shown.deleted.update(|deleted| deleted.extend(reports));
        }
        save.set(Save::None);
    };
    view! {
        <List spacing=Space::None>
            <Show value={says}>|says: ReadSignal<String>|
                <Card>
                    <List spacing=Space::Md>
                        <Text @test_id="reports.saved">{says}</Text>
                        <List direction=Direction::Horizontal spacing=Space::Sm wrap=true>
                            <Show value={done}>
                                <Button
                                    label="Delete them"
                                    role=ButtonRole::Destructive
                                    @test_id="reports.saved.delete"
                                    on_click={delete}
                                />
                            </Show>
                            <Button
                                label={move || match done.get() {
                                    true => "Keep them".to_owned(),
                                    false => "Dismiss".to_owned(),
                                }}
                                @test_id="reports.saved.keep"
                                on_click={move || save.set(Save::None)}
                            />
                        </List>
                    </List>
                </Card>
            </Show>
        </List>
    }
}

/// One report: whether it is saved with the others, its picture, when it is of, and what the
/// person writes of it.
#[component]
fn Row(
    id: u64,
    shown: Shown,
    left_out: Signal<BTreeSet<u64>>,
    on_pictured: Callback<u64>,
) -> NodeId {
    let report = create_memo(move || {
        shown.reporting.with(|reporting| {
            let mut reports = reporting.reports.iter();
            reports.find(|report| report.id == id).cloned()
        })
    });
    let of =
        move |part: fn(&Report) -> bool| report.with(|report| report.as_ref().is_some_and(part));
    let pictured = create_memo(move || of(|report| report.pictured));
    create_effect(move || {
        if pictured.get() {
            on_pictured.call(id);
        }
    });
    let picture = create_memo(move || shown.pictures.with(|pictures| pictures.get(&id).cloned()));
    let when = create_memo(move || {
        let marked = report.with(|report| report.as_ref().map_or(0, |report| report.marked));
        moment(marked, shown.utc_offset.get())
    });
    let fault = create_memo(move || report.with(|report| report.as_ref()?.fault.clone()));
    let lost = create_memo(move || of(|report| report.lost));
    let text = create_signal(
        report
            .with_untracked(|report| report.as_ref().map(|report| report.text.clone()))
            .unwrap_or_default(),
    );
    let chosen = create_memo(move || left_out.with(|left_out| !left_out.contains(&id)));
    let choose = move |chosen: bool| {
        left_out.update(|left_out| {
            match chosen {
                true => left_out.remove(&id),
                false => left_out.insert(id),
            };
        });
    };
    let write = move |written: String| {
        text.set(written.clone());
        tell(reports::write(id, written));
    };
    let deleted = create_memo(move || shown.deleted.with(|deleted| deleted.contains(&id)));
    let delete = move || {
        shown.deleted.update(|deleted| {
            deleted.insert(id);
        });
    };
    let undo = move || {
        shown.deleted.update(|deleted| {
            deleted.remove(&id);
        });
    };
    let gone = create_memo(move || format!("Deleted: {}", when.get()));
    let kept = move || {
        view! {
            <Card>
                <List spacing=Space::Md>
                    <List direction=Direction::Horizontal spacing=Space::Md align=Align::Center>
                        <ListItem grow=1.0>
                            <Checkbox
                                label={when}
                                checked={Binding::new(chosen, Callback::new(choose))}
                                @test_id={format!("reports.{id}.chosen")}
                            />
                        </ListItem>
                        <Button
                            label="Delete this report"
                            icon_only=true
                            glyph=ICON_TRASH
                            @test_id={format!("reports.{id}.delete")}
                            on_click={delete}
                        />
                    </List>
                    <Show value={fault}>|fault: ReadSignal<String>|
                        <Text style=TextStyle::CAPTION color=TextColor::Danger>{fault}</Text>
                    </Show>
                    <Show value={lost}>
                        <Text style=TextStyle::CAPTION color=TextColor::Muted>
                            "What was recorded of it is gone, or part of it, to make room for newer \
                             recordings."
                        </Text>
                    </Show>
                    <Show value={move || picture.with(Option::is_some)}>
                        <Frame height={Size::Custom(PICTURE)}>
                            <Picture image={picture} radius=Radius::Md />
                        </Frame>
                    </Show>
                    <TextInput
                        value={Binding::new(text, Callback::new(write))}
                        label="What went wrong"
                        placeholder="What went wrong? You can leave this empty."
                        @test_id={format!("reports.{id}.text")}
                    />
                </List>
            </Card>
        }
    };
    view! {
        <Show value={deleted} fallback={kept}>
            <Card>
                <List direction=Direction::Horizontal spacing=Space::Md align=Align::Center>
                    <ListItem grow=1.0>
                        <Text color=TextColor::Muted>{gone}</Text>
                    </ListItem>
                    <Button label="Undo" @test_id={format!("reports.{id}.undo")} on_click={undo} />
                </List>
            </Card>
        </Show>
    }
}

/// A picture's height in the list, in points.
const PICTURE: f32 = 160.0;

/// `nanos` since the Unix epoch as the time of day `offset` seconds east of UTC.
fn local(nanos: u64, offset: i32) -> DateTime {
    let seconds = i64::try_from(nanos / 1_000_000_000).unwrap_or(0);
    DateTime::from_unix(seconds + i64::from(offset))
}
