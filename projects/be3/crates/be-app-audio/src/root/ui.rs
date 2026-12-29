use be_sdk_beui::beui::icons::{ICON_FILE_HEADPHONE, ICON_PAUSE, ICON_PLAY};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use be_lib_audio_play::{Player, Status};
use be_sdk_beui::beui::dock::{DockPane, DockSplit, DockTab, Docking};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, TextAlign};
use be_sdk_beui::{ContentExt, ContentFileReplace, Editor, EditorExt};

use super::{decode, filter, format_micros};
use be_type_audio::AudioContent;
use beui::Align;

const PADDING: Space = Space::Lg;
const SPACING: Space = Space::Md;
const SECOND_MICROS: u64 = 1_000_000;

fn played_to(status: &Status, since: Duration) -> u64 {
    let since = match status.playing {
        true => since.as_micros() as u64,
        false => 0,
    };
    let played = status.position_micros.saturating_add(since);
    status
        .duration_micros
        .map_or(played, |duration| played.min(duration))
}

#[component]
pub fn AudioView(editor: Editor) -> NodeId {
    let content = NodeRef::new();
    editor.frame(&content);
    view! {
        <Docking>
            <DockSplit>
                <DockPane stage=true>
                    <DockTab>
                        <Track @node_ref={&content} editor={editor} />
                    </DockTab>
                </DockPane>
                <DockPane chrome=true>
                    <DockTab title="Audio">
                        <ContentFileReplace
                            editor
                            label="Replace audio…"
                            id_prefix="audio"
                            filter={filter()}
                            import={decode}
                        />
                    </DockTab>
                </DockPane>
            </DockSplit>
        </Docking>
    }
}

#[component]
fn Track(editor: Editor) -> NodeId {
    let audio = editor.content::<AudioContent>(editor.block_id()).signal();
    let source = audio.project(|audio| audio.header().source_name.clone());
    // Decoded here and played through the sound output the root grants the app; its status
    // changes only as playback starts, pauses, ends or fails, and the position counts on the
    // editor's own clock between.
    let status = create_signal(Status::default());
    let player = Player::new(move |changed| status.set(changed.clone()));
    on_cleanup({
        let player = player.clone();
        move || player.reset()
    });

    let playing = create_memo(move || status.with(|status| status.playing));
    let received = create_memo(move || status.with(|_| now()));
    let clock = create_signal(now());
    let position = create_memo(move || {
        status.with(|status| {
            played_to(
                status,
                clock.get().saturating_duration_since(received.get()),
            )
        })
    });
    let ticking = create_timer(move || {
        let at = now();
        clock.set(at);
        status.with_untracked(|status| {
            let played = played_to(
                status,
                at.saturating_duration_since(received.get_untracked()),
            );
            let ended = status
                .duration_micros
                .is_some_and(|duration| played >= duration);
            (status.playing && !ended)
                .then(|| Duration::from_micros(SECOND_MICROS - played % SECOND_MICROS))
        })
    });
    create_effect(move || {
        if status.with(|status| status.playing) {
            ticking.restart(Duration::ZERO);
        } else {
            ticking.stop();
        }
    });
    let elapsed = create_memo(move || {
        let duration = status.with(|status| status.duration_micros);
        let duration = duration.map_or_else(|| "--:--".to_owned(), format_micros);
        format!("{} / {duration}", format_micros(position.get()))
    });
    let failed = create_memo(move || status.with(|status| status.error.is_some()));
    let reason =
        create_memo(move || status.with(|status| status.error.clone().unwrap_or_default()));

    let payload = audio.payload();
    let loaded = Rc::new(Cell::new(None::<u64>));
    create_effect({
        let player = player.clone();
        let loaded = Rc::clone(&loaded);
        move || {
            let revision = audio.revision().ok();
            if loaded.get().is_some_and(|held| Some(held) != revision) {
                loaded.set(None);
                player.reset();
            }
        }
    });
    let toggle = move || {
        let Ok(revision) = audio.revision() else {
            return;
        };
        if loaded.get() != Some(revision) {
            let Ok(media_type) = audio.read(|audio| audio.header().media_type.clone()) else {
                return;
            };
            let Ok(bytes) = payload.get_untracked() else {
                return;
            };
            player.load(media_type, bytes.to_vec());
            loaded.set(Some(revision));
        }
        player.toggle();
    };

    view! {
        <Frame padding=PADDING>
            <List spacing=SPACING>
                <Text size=TextSize::Xl4 align=TextAlign::Center>
                    <Icon glyph=ICON_FILE_HEADPHONE />
                </Text>
                <Text align=TextAlign::Center>{source}</Text>
                <ListItem align=Align::Center>
                    <Button
                        icon_only=true
                        glyph={move || if playing.get() { ICON_PAUSE } else { ICON_PLAY }}
                        label={move || if playing.get() { "Pause" } else { "Play" }.to_owned()}
                        @test_id={"audio.play"}
                        on_click={toggle}
                    />
                </ListItem>
                <Text style=TextStyle::CAPTION align=TextAlign::Center @test_id={"audio.position"}>
                    {elapsed}
                </Text>
                <Show value={failed}>
                    <Text
                        style=TextStyle::CAPTION
                        align=TextAlign::Center
                        color=TextColor::Danger
                        @test_id={"audio.error"}
                    >
                        {reason}
                    </Text>
                </Show>
            </List>
        </Frame>
    }
}
