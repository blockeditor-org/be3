use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::icons::{
    ICON_MIC, ICON_MIC_OFF, ICON_PLAY, ICON_SKIP_BACK, ICON_SKIP_FORWARD, ICON_SQUARE, ICON_SUN,
    ICON_SUN_DIM, ICON_VOLUME_1, ICON_VOLUME_2, ICON_VOLUME_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{Frame, Level, LevelToast};
use be_sdk_beui::beui::{Key, NodeId, Rect};
use be_sdk_beui::desktop;
use be_sdk_beui::{Editor, MediaLevel, MediaLevels, MediaRequest, MediaWatch, PlayerCommand};
use beui::KeyAt;
use beui::styled::{Action, Chord};

pub(crate) const VOLUME_STEP: f32 = 0.05;
pub(crate) const BRIGHTNESS_STEP: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaKey {
    VolumeUp,
    VolumeDown,
    Mute,
    MicMute,
    BrightnessUp,
    BrightnessDown,
    PlayPause,
    Next,
    Previous,
    Stop,
}

/// The one place that says which key does what. Bound as intercepting actions, so they reach the
/// shell while a program has the keyboard and while the screen is locked.
pub(crate) const BINDINGS: [(Key, MediaKey); 10] = [
    (Key::VolumeUp, MediaKey::VolumeUp),
    (Key::VolumeDown, MediaKey::VolumeDown),
    (Key::VolumeMute, MediaKey::Mute),
    (Key::MicMute, MediaKey::MicMute),
    (Key::BrightnessUp, MediaKey::BrightnessUp),
    (Key::BrightnessDown, MediaKey::BrightnessDown),
    (Key::MediaPlayPause, MediaKey::PlayPause),
    (Key::MediaNext, MediaKey::Next),
    (Key::MediaPrevious, MediaKey::Previous),
    (Key::MediaStop, MediaKey::Stop),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Volume,
    Microphone,
    Brightness,
}

impl MediaKey {
    fn id(self) -> &'static str {
        match self {
            Self::VolumeUp => "desktop.media.volume_up",
            Self::VolumeDown => "desktop.media.volume_down",
            Self::Mute => "desktop.media.mute",
            Self::MicMute => "desktop.media.mic_mute",
            Self::BrightnessUp => "desktop.media.brightness_up",
            Self::BrightnessDown => "desktop.media.brightness_down",
            Self::PlayPause => "desktop.media.play_pause",
            Self::Next => "desktop.media.next",
            Self::Previous => "desktop.media.previous",
            Self::Stop => "desktop.media.stop",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::VolumeUp => "Turn the volume up",
            Self::VolumeDown => "Turn the volume down",
            Self::Mute => "Mute or unmute the sound",
            Self::MicMute => "Mute or unmute the microphone",
            Self::BrightnessUp => "Brighten the screen",
            Self::BrightnessDown => "Dim the screen",
            Self::PlayPause => "Play or pause",
            Self::Next => "Next track",
            Self::Previous => "Previous track",
            Self::Stop => "Stop playing",
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            Self::VolumeUp => ICON_VOLUME_2,
            Self::VolumeDown => ICON_VOLUME_1,
            Self::Mute => ICON_VOLUME_X,
            Self::MicMute => ICON_MIC_OFF,
            Self::BrightnessUp => ICON_SUN,
            Self::BrightnessDown => ICON_SUN_DIM,
            Self::PlayPause => ICON_PLAY,
            Self::Next => ICON_SKIP_FORWARD,
            Self::Previous => ICON_SKIP_BACK,
            Self::Stop => ICON_SQUARE,
        }
    }

    fn request(self) -> (MediaRequest, Option<Shown>) {
        match self {
            Self::VolumeUp => (MediaRequest::StepVolume(VOLUME_STEP), Some(Shown::Volume)),
            Self::VolumeDown => (MediaRequest::StepVolume(-VOLUME_STEP), Some(Shown::Volume)),
            Self::Mute => (MediaRequest::ToggleMute, Some(Shown::Volume)),
            Self::MicMute => (MediaRequest::ToggleMicMute, Some(Shown::Microphone)),
            Self::BrightnessUp => (
                MediaRequest::StepBrightness(BRIGHTNESS_STEP),
                Some(Shown::Brightness),
            ),
            Self::BrightnessDown => (
                MediaRequest::StepBrightness(-BRIGHTNESS_STEP),
                Some(Shown::Brightness),
            ),
            Self::PlayPause => (MediaRequest::Player(PlayerCommand::PlayPause), None),
            Self::Next => (MediaRequest::Player(PlayerCommand::Next), None),
            Self::Previous => (MediaRequest::Player(PlayerCommand::Previous), None),
            Self::Stop => (MediaRequest::Player(PlayerCommand::Stop), None),
        }
    }
}

pub(crate) fn volume_glyph(level: MediaLevel) -> Glyph {
    match level.level {
        _ if level.muted || level.level <= 0.0 => ICON_VOLUME_X,
        volume if volume < 0.5 => ICON_VOLUME_1,
        _ => ICON_VOLUME_2,
    }
}

fn osd_level(shown: Shown, levels: MediaLevels) -> Level {
    match shown {
        Shown::Volume => match levels.output {
            Some(level) => Level {
                glyph: volume_glyph(level).to_owned(),
                label: "Volume".to_owned(),
                value: Some(level.level),
                muted: level.muted,
            },
            None => Level {
                glyph: ICON_VOLUME_X.to_owned(),
                label: "No audio device".to_owned(),
                value: None,
                muted: true,
            },
        },
        Shown::Microphone => match levels.input {
            Some(level) => Level {
                glyph: match level.muted {
                    true => ICON_MIC_OFF,
                    false => ICON_MIC,
                }
                .to_owned(),
                label: "Microphone".to_owned(),
                value: Some(level.level),
                muted: level.muted,
            },
            None => Level {
                glyph: ICON_MIC_OFF.to_owned(),
                label: "No microphone".to_owned(),
                value: None,
                muted: true,
            },
        },
        Shown::Brightness => match levels.brightness {
            Some(level) => Level {
                glyph: match level < 0.5 {
                    true => ICON_SUN_DIM,
                    false => ICON_SUN,
                }
                .to_owned(),
                label: "Brightness".to_owned(),
                value: Some(level),
                muted: false,
            },
            None => Level {
                glyph: ICON_SUN_DIM.to_owned(),
                label: "No backlight".to_owned(),
                value: None,
                muted: true,
            },
        },
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Osd {
    level: Memo<Level>,
    shown: Signal<Shown>,
    shows: Trigger,
}

impl Osd {
    pub(crate) fn new(editor: Editor) -> Self {
        let levels = editor.watch::<MediaWatch>();
        let shown = create_signal(Shown::Volume);
        let level = create_memo(move || osd_level(shown.get(), levels.get()));
        Self {
            level,
            shown,
            shows: create_trigger(),
        }
    }

    fn show(self, showing: Shown) {
        self.shown.set(showing);
        self.shows.notify();
    }
}

#[component]
pub(super) fn MediaKeys(editor: Editor, osd: Osd) -> NodeId {
    for (key, media_key) in BINDINGS {
        Action::new(media_key.id(), media_key.label(), move || {
            let (request, showing) = media_key.request();
            editor.act(move || desktop::media::guest::request(request).detach());
            if let Some(showing) = showing {
                osd.show(showing);
            }
        })
        .glyph(media_key.glyph())
        .shortcut(Chord::key(key))
        .at(KeyAt::Window)
        .capture()
        .register();
    }
    view! {
        <Frame />
    }
}

#[component]
pub(super) fn LevelDisplay(osd: Osd, area: Memo<Rect>, display: u32) -> NodeId {
    view! {
        <LevelToast
            level={osd.level}
            shown={osd.shows}
            area
            most={MediaLevel::LOUDEST}
            id={format!("desktop.osd.{display}")}
        />
    }
}
