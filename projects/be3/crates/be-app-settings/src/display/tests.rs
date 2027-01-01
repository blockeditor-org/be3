use be_sdk_api::{DesktopBarWatch, DeviceWatch, DisplaysWatch, PowerWatch};
use be_sdk_beui::be_block::display_settings::{DisplayMode, GlassUse, Rotation, ScreenOff};
use be_sdk_beui::be_block::{
    DisplaySettings, DisplaySettingsContent, Settings, SettingsContent, SettingsProfile,
    SettingsProfileContent, ThemeKind,
};
use be_sdk_beui::be_block_content::{BlockContent, Root};
use be_sdk_beui::beui::native::Document;
use be_sdk_beui::beui::native::Shape;
use be_sdk_beui::beui::{Color32, Key, Modifiers, Vec2};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{
    BlockInfo, BlockParent, HostDevice, HostDisplay, HostEffects, PowerAvailability,
};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use uuid::Uuid;

use crate::display::DisplaySettingsRoot;

mod a_carried_display_fits_the_arrangement_to_every_place;
mod a_carried_display_grabbed_by_its_corner_snaps_by_the_rect_it_is_drawn_at;
mod a_carried_display_reaches_the_areas_far_corner;
mod a_carried_display_snaps_where_it_lines_up_with_another;
mod a_carried_display_stays_under_the_pointer_where_it_was_grabbed;
mod a_change_here_goes_to_every_device_and_a_toast_says_so;
mod a_display_carried_from_the_keyboard_reaches_a_place_past_the_fit;
mod a_display_turned_off_or_made_main_is_kept_on_this_device;
mod a_focused_display_steps_to_the_next_place_from_the_keyboard;
mod a_profile_shows_the_theme_it_inherits;
mod a_scale_no_option_holds_is_shown_as_custom;
mod a_screen_known_by_its_connector_is_this_devices_alone;
mod a_setting_a_newer_build_changed_is_not_written_and_the_person_is_told;
mod a_text_size_is_chosen_in_points_and_automatic_says_what_it_comes_to;
mod choosing_a_display_scale_stores_it_and_the_default_suits_the_display;
mod choosing_a_keyboard_height_keeps_it_on_this_device;
mod choosing_a_refresh_rate_stores_the_mode;
mod choosing_a_resolution_uses_its_fastest_refresh_rate;
mod choosing_a_rotation_stores_it_and_the_turned_screen_marks_it_now;
mod choosing_a_scale_stores_it;
mod choosing_a_theme_stores_it;
mod choosing_never_keeps_the_screens_on;
mod dragging_a_display_rearranges_the_desktop;
mod each_tile_is_drawn_turned_from_the_rotation_shown_now;
mod escape_returns_the_arrangement_to_its_fit;
mod in_a_windowed_desktop_only_the_keyboard_button_goes_in_the_bar;
mod keeping_a_setting_copies_it_here_and_later_changes_stay_here;
mod keeping_makes_this_devices_display_block_when_it_has_none;
mod outside_a_session_only_the_appearance_is_shown;
mod resetting_a_display_returns_it_to_its_default;
mod resetting_a_kept_setting_clears_it_here;
mod the_glass_setting_shows_only_where_it_does_something;
mod the_keyboard_button_in_the_bar_is_turned_on_and_reset;
mod the_lock_follows_the_screens_until_given_a_time_of_its_own;
mod the_rotate_button_in_the_bar_is_turned_on_and_reset;
mod the_rotations_are_named_from_how_the_panel_is_built;
mod the_toast_keeps_every_change_in_the_block_it_makes_for_this_device;
mod the_toast_keeps_every_change_on_this_device_only;
mod the_toast_undoes_every_change;

const SESSION_HEIGHT: f32 = 1360.0;
const MONITOR: &str = "DEL|DELL AW2524H|7XQ2B34";
const THEME: &str = "display.theme";
const GLASS: &str = "display.glass";
const SCALE: &str = "display.scale";
const TEXT_SIZE: &str = "display.text-size";
const KEYBOARD: &str = "display.keyboard";
const RESOLUTION: &str = "display.DP-1.resolution";
const REFRESH: &str = "display.DP-1.refresh";
const SCREEN: &str = "display.DP-1";
const ROTATION: &str = "display.DP-1.rotation";
const DISPLAY_SCALE: &str = "display.DP-1.scale";
const ROTATE_IN_BAR: &str = "display.rotate-in-bar";
const KEYBOARD_IN_BAR: &str = "display.keyboard-in-bar";
const SCREEN_OFF: &str = "display.screen-off";
const LOCK_AFTER: &str = "display.lock-after";

struct Harness {
    editor: BeuiTest<DisplaySettingsRoot>,
    block: Uuid,
    client: Uuid,
    profile: Uuid,
    here: Option<Uuid>,
}

impl Harness {
    fn new() -> Self {
        Self::with_host(Host::default())
    }

    fn in_a_session(displays: Vec<HostDisplay>) -> Self {
        let host = Host::default();
        host.set_watched::<DisplaysWatch>(&displays);
        host.set_watched::<DesktopBarWatch>(&true);
        host.set_watched::<PowerWatch>(&PowerAvailability::default());
        let mut harness = Self::with_host(host);
        harness.editor.set_size(Vec2::new(800.0, SESSION_HEIGHT));
        harness
    }

    fn in_a_window() -> Self {
        let host = Host::default();
        host.set_watched::<DesktopBarWatch>(&true);
        let mut harness = Self::with_host(host);
        harness.editor.set_size(Vec2::new(800.0, SESSION_HEIGHT));
        harness
    }

    fn with_host(host: Host) -> Self {
        let block = Uuid::new_v4();
        let client = Uuid::new_v4();
        host.set_editable(true);
        host.set_client_id(client);
        let editor = open(&host, block);
        let mut harness = Self {
            editor: BeuiTest::new(editor),
            block,
            client,
            profile: Uuid::new_v4(),
            here: None,
        };
        harness.editor.hold(None, DisplaySettingsContent::default());
        harness.run();
        harness
    }

    fn in_a_profile_over(mut self, defaults: ThemeKind) -> Self {
        let store = self.editor.store();
        let (settings, profile, shared) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        store.add_block(BlockInfo::new(
            settings,
            Settings::CONTENT_TYPE,
            BlockParent::Root,
        ));
        let mut held = SettingsContent::default();
        held.apply(&Settings::set_kind(DisplaySettings::CONTENT_TYPE, shared));
        held.apply(&Settings::add_profile(self.client, profile));
        store.hold(Some(settings), held);
        let mut own = SettingsProfileContent::default();
        own.apply(&SettingsProfile::set_kind(
            DisplaySettings::CONTENT_TYPE,
            self.block,
        ));
        store.add_block(BlockInfo::new(
            profile,
            SettingsProfile::CONTENT_TYPE,
            BlockParent::Block(settings),
        ));
        store.hold(Some(profile), own);
        let mut lower = DisplaySettingsContent::default();
        lower.apply(&DisplaySettings::set_theme(Some(defaults)));
        store.add_block(BlockInfo::new(
            shared,
            DisplaySettings::CONTENT_TYPE,
            BlockParent::Block(settings),
        ));
        store.hold(Some(shared), lower);
        self.run();
        self
    }

    fn on_this_device(self) -> Self {
        self.on_this_device_with(Some(DisplaySettingsContent::default()))
    }

    fn on_this_device_with(mut self, here: Option<DisplaySettingsContent>) -> Self {
        let store = self.editor.store();
        let settings = Uuid::new_v4();
        store.add_block(BlockInfo::new(
            settings,
            Settings::CONTENT_TYPE,
            BlockParent::Root,
        ));
        store.add_block(BlockInfo::new(
            self.profile,
            SettingsProfile::CONTENT_TYPE,
            BlockParent::Block(settings),
        ));
        let mut held = SettingsContent::default();
        held.apply(&Settings::set_kind(
            DisplaySettings::CONTENT_TYPE,
            self.block,
        ));
        held.apply(&Settings::add_profile(self.client, self.profile));
        store.hold(Some(settings), held);
        let mut profile = SettingsProfileContent::default();
        if let Some(content) = here {
            let block = Uuid::new_v4();
            profile.apply(&SettingsProfile::set_kind(
                DisplaySettings::CONTENT_TYPE,
                block,
            ));
            store.add_block(BlockInfo::new(
                block,
                DisplaySettings::CONTENT_TYPE,
                BlockParent::Block(self.profile),
            ));
            store.hold(Some(block), content);
            self.here = Some(block);
        }
        store.hold(Some(self.profile), profile);
        self.run();
        self
    }

    fn here(&self) -> DisplaySettings {
        let block = self.here.or_else(|| {
            self.editor
                .content::<SettingsProfileContent>(Some(self.profile))
                .root()
                .kind(DisplaySettings::CONTENT_TYPE)
        });
        block.map_or_else(DisplaySettings::default, |block| {
            self.editor
                .content::<DisplaySettingsContent>(Some(block))
                .root()
        })
    }

    fn every_device(&self) -> DisplaySettings {
        self.content().root()
    }

    fn open_menu(&mut self, row: &str) {
        self.editor.click(format!("{row}.menu"));
        self.run();
    }

    fn keep(&mut self, row: &str) {
        self.open_menu(row);
        self.editor.click(format!("{row}.keep"));
        self.run();
    }

    fn reset(&mut self, row: &str) {
        self.open_menu(row);
        self.editor.click(format!("{row}.reset"));
        self.run();
    }

    fn run(&mut self) {
        self.editor.run();
    }

    fn content(&self) -> DisplaySettingsContent {
        self.editor.content(None)
    }

    fn choose(&mut self, select: &str, index: usize) {
        self.editor.click(select);
        self.run();
        // From the last of the longest.
        for _ in 0..2 {
            self.editor.key(Key::PageUp, Modifiers::NONE);
            self.run();
        }
        for _ in 0..index {
            self.editor.key(Key::ArrowDown, Modifiers::NONE);
            self.run();
        }
        self.editor.key(Key::Enter, Modifiers::NONE);
        self.run();
    }

    fn says(&self, words: &str) -> bool {
        let document = self.editor.document();
        document
            .root()
            .is_some_and(|root| find_text(&document, root, words, Match::Contains).is_some())
    }
}

fn turned(rotation: Rotation) -> HostDisplay {
    HostDisplay {
        rotation,
        ..gaming_monitor()
    }
}

fn tile(rotation: Rotation) -> String {
    format!("display.DP-1.rotation.{}", rotation.degrees())
}

fn turns_within(document: &Document, tile: &str) -> Option<u8> {
    let screen = document.find_test_id(&format!("{tile}.screen"))?;
    let (_, rotate) = document
        .node_properties(screen)
        .into_iter()
        .find(|(name, _)| *name == "rotate")?;
    let quarters = rotate.parse::<f32>().ok()? / std::f32::consts::FRAC_PI_2;
    Some(quarters.round() as u8 % 4)
}

fn mode(width: u32, height: u32, refresh_millihertz: u32) -> DisplayMode {
    DisplayMode {
        width,
        height,
        refresh_millihertz,
    }
}

fn saved(width: u32, height: u32, refresh_millihertz: u32) -> DisplayMode {
    DisplayMode {
        width,
        height,
        refresh_millihertz,
    }
}

const LAPTOP: &str = "BOE|NE135A1M-NY1|0";

fn laptop_beside(monitor: HostDisplay) -> Vec<HostDisplay> {
    let laptop = HostDisplay {
        id: LAPTOP.to_owned(),
        name: "Built-in display".to_owned(),
        connector: "eDP-1".to_owned(),
        modes: vec![mode(2560, 1600, 60_000)],
        default: mode(2560, 1600, 60_000),
        current: mode(2560, 1600, 60_000),
        rect: be_sdk_beui::Rect::from_min_size(
            be_sdk_beui::beui::pos2(0.0, 280.0),
            Vec2::new(1280.0, 800.0),
        ),
        scale: 2.0,
        default_scale: 2.0,
        ..gaming_monitor()
    };
    let monitor = HostDisplay {
        rect: be_sdk_beui::Rect::from_min_size(
            be_sdk_beui::beui::pos2(1280.0, 0.0),
            Vec2::new(2560.0, 1440.0) / monitor.scale,
        ),
        ..monitor
    };
    vec![laptop, monitor]
}

fn gaming_monitor() -> HostDisplay {
    HostDisplay {
        id: MONITOR.to_owned(),
        name: "DELL AW2524H".to_owned(),
        connector: "DP-1".to_owned(),
        modes: vec![
            mode(2560, 1440, 239_970),
            mode(2560, 1440, 143_998),
            mode(2560, 1440, 59_951),
            mode(1920, 1080, 240_000),
            mode(1920, 1080, 60_000),
        ],
        default: mode(2560, 1440, 239_970),
        current: mode(2560, 1440, 59_951),
        rotation: Rotation::Normal,
        rect: be_sdk_beui::Rect::ZERO,
        scale: 1.0,
        default_scale: 1.0,
    }
}

fn filled_rects(editor: &BeuiTest<DisplaySettingsRoot>) -> Vec<(be_sdk_beui::Rect, Color32)> {
    let output = editor.drawn().expect("the settings have drawn");
    output
        .shapes()
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect {
                rect,
                stroke_width,
                color,
                ..
            } if stroke_width == 0.0 => Some((rect, color)),
            _ => None,
        })
        .collect()
}

/// The fill of the arrangement's tile `test_id`, as it is drawn where it is laid out.
fn tile_fill(editor: &BeuiTest<DisplaySettingsRoot>, test_id: &str) -> Color32 {
    let laid = editor.rect_of(test_id);
    filled_rects(editor)
        .into_iter()
        .find(|(rect, _)| {
            (rect.min - laid.min).length() < 0.5 && (rect.max - laid.max).length() < 0.5
        })
        .map(|(_, color)| color)
        .unwrap_or_else(|| panic!("{test_id} is drawn filled where it is laid out"))
}

/// Where the one tile filled with `fill` is drawn in the arrangement: a carried tile keeps
/// its place, drawing nothing there, and is drawn where its carry is, above the window.
fn drawn_tile(editor: &BeuiTest<DisplaySettingsRoot>, fill: Color32) -> be_sdk_beui::Rect {
    let area = editor.rect_of("display.arrangement").expand(1.0);
    let drawn: Vec<_> = filled_rects(editor)
        .into_iter()
        .filter(|(rect, color)| *color == fill && area.contains_rect(*rect))
        .map(|(rect, _)| rect)
        .collect();
    match drawn.as_slice() {
        [rect] => *rect,
        _ => panic!("one tile in the arrangement is drawn in {fill:?}, not {drawn:?}"),
    }
}
