use be_sdk_beui::account::Account;
use be_sdk_beui::be_block::DisplaySettings;
use be_sdk_beui::be_block::display_settings::GlassUse;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, ThemeKind};
use be_sdk_beui::{Editor, HostEffects, LayeredSettingsRow, LiveExt};

use super::ui::Settings;
use crate::custom::unlisted;
use beui::Extent;

#[component]
pub(super) fn AppearanceSection(
    editor: Editor,
    settings: Settings,
    read_only: Memo<bool>,
) -> NodeId {
    let sources = Account::of(editor).preference_sources().signal();
    let system = create_memo(move || sources.get().system.resolve());
    let developer = create_memo(move || sources.get().developer);
    // What this device comes to says nothing of the others, whose settings are shown here too.
    let here = settings.on_this_device();
    let automatic = move |value: &str| match here.get() {
        true => format!("Automatic ({value})"),
        false => "Automatic".to_owned(),
    };
    let theme = DisplaySettings::theme_setting().with_default(Some(system.get_untracked().theme));
    let motion =
        DisplaySettings::motion_setting().with_default(Some(system.get_untracked().motion));
    let chosen_theme = settings.value(&theme);
    let below_theme = settings.fallback(&theme);
    let chosen_motion = settings.value(&motion);
    let below_motion = settings.fallback(&motion);
    let theme_row = settings.row(&theme);
    let motion_row = settings.row(&motion);
    let set_theme = settings.setter(&theme);
    let set_motion = settings.setter(&motion);
    // Only where it does something: this host may draw no glass, and not every theme has glass.
    let offers_glass = create_memo(move || {
        let sources = sources.get();
        let theme = chosen_theme.get().or(below_theme.get());
        let theme = theme.unwrap_or(sources.system.resolve().theme);
        sources.effects != HostEffects::None && has_glass(theme)
    });
    let glass = DisplaySettings::glass_setting();
    let chosen_glass = settings.value(&glass);
    let below_glass = settings.fallback(&glass);
    let glass_row = settings.row(&glass);
    let set_glass = settings.setter(&glass);
    let scale = DisplaySettings::scale_setting();
    let chosen_scale = settings.value(&scale);
    let below_scale = settings.fallback(&scale);
    let inherited_scale_label = move || {
        format!(
            "Default ({}%)",
            below_scale.get().unwrap_or(DisplaySettings::DEFAULT_SCALE)
        )
    };
    let selected_scale = create_memo(move || Some(chosen_scale.get()));
    let custom_scale = unlisted(chosen_scale, |percent| {
        DisplaySettings::SCALES.contains(percent)
    });
    let scale_row = settings.row(&scale);
    let set_scale = settings.setter(&scale);
    let text_size = DisplaySettings::text_size_setting();
    let chosen_text = settings.value(&text_size);
    let below_text = settings.fallback(&text_size);
    let inherited_text_label = move || match below_text.get() {
        Some(points) => format!("Default ({points} pt)"),
        None => automatic(&format!("{} pt", system.get().text_scale.body())),
    };
    let selected_text = create_memo(move || Some(chosen_text.get()));
    let custom_text = unlisted(chosen_text, |points| {
        DisplaySettings::TEXT_SIZES.contains(points)
    });
    let text_row = settings.row(&text_size);
    let set_text = settings.setter(&text_size);
    let keyboard = DisplaySettings::keyboard_setting();
    let chosen_keyboard = settings.value(&keyboard);
    let below_keyboard = settings.fallback(&keyboard);
    let inherited_keyboard_label = move || {
        format!(
            "Default ({}%)",
            below_keyboard
                .get()
                .unwrap_or(DisplaySettings::DEFAULT_KEYBOARD_HEIGHT)
        )
    };
    let selected_keyboard = create_memo(move || Some(chosen_keyboard.get()));
    let custom_keyboard = unlisted(chosen_keyboard, |percent| {
        DisplaySettings::KEYBOARD_HEIGHTS.contains(percent)
    });
    let keyboard_row = settings.row(&keyboard);
    let set_keyboard = settings.setter(&keyboard);
    view! {
        <Section grouped=true title="Appearance">
            <LayeredSettingsRow
                setting={theme_row}
                label="Theme"
                description="The colors of the app and every editor in it."
                locked={read_only}
                overridden={move || developer.get().theme.is_some()}
                id={"display.theme".to_owned()}
            >||
                <ListItem grow=1.0>
                    <ThemeSelect
                        chosen={chosen_theme}
                        inherited={move || match below_theme.get() {
                            Some(theme) => format!("Default ({})", theme.name()),
                            None => automatic(system.get().theme.name()),
                        }}
                        on_change={set_theme}
                        disabled={read_only}
                        @test_id={"display.theme"}
                    />
                </ListItem>
            </LayeredSettingsRow>
            <LayeredSettingsRow
                setting={motion_row}
                label="Motion"
                description="Reduced motion finishes animations at once, and stops inertia and blinking carets."
                locked={read_only}
                overridden={move || developer.get().motion.is_some()}
                id={"display.motion".to_owned()}
            >||
                <ListItem grow=1.0>
                    <MotionSelect
                        chosen={chosen_motion}
                        inherited={move || match below_motion.get() {
                            Some(motion) => format!("Default ({})", motion.name()),
                            None => automatic(system.get().motion.name()),
                        }}
                        on_change={set_motion}
                        disabled={read_only}
                        @test_id={"display.motion"}
                    />
                </ListItem>
            </LayeredSettingsRow>
            <Show value={offers_glass}>
                <LayeredSettingsRow
                    setting={glass_row}
                    label="Glass"
                    description="Draws window frames, tabs and bars as glass. Automatic turns it off where only software would draw it."
                    locked={read_only}
                    id={"display.glass".to_owned()}
                >||
                    <ListItem grow=1.0>
                        <GlassSelect
                            chosen={chosen_glass}
                            inherited={move || {
                                format!("Default ({})", below_glass.get().unwrap_or_default().name())
                            }}
                            on_change={set_glass}
                            disabled={read_only}
                            @test_id={"display.glass"}
                        />
                    </ListItem>
                </LayeredSettingsRow>
            </Show>
            <LayeredSettingsRow
                setting={scale_row}
                label="Scale"
                description="How large the app draws everything, on top of the screen's own scale."
                locked={read_only}
                id={"display.scale".to_owned()}
            >||
                <ListItem grow=1.0>
                    <Select
                        width={Extent::fraction(1.0)}
                        options={view! {
                            <ChoiceItem value=None label={inherited_scale_label} />
                            <ForEach value={DisplaySettings::SCALES.to_vec()}>|percent: u32|
                                <ChoiceItem value={Some(percent)} label={format!("{percent}%")} />
                            </ForEach>
                            <ForEach value={custom_scale}>|percent: u32|
                                <ChoiceItem
                                    value={Some(percent)}
                                    label={format!("Custom ({percent}%)")}
                                />
                            </ForEach>
                        }}
                        selected={Binding::new(selected_scale, move |chosen: Option<Option<u32>>| {
                            if let Some(percent) = chosen {
                                set_scale.call(percent);
                            }
                        })}
                        label="Scale"
                        disabled={read_only}
                        @test_id={"display.scale"}
                    />
                </ListItem>
            </LayeredSettingsRow>
            <LayeredSettingsRow
                setting={text_row}
                label="Text size"
                description="How large text is, everything else staying as it is. Automatic goes by the system's own text size, and is larger where you touch the screen."
                locked={read_only}
                id={"display.text-size".to_owned()}
            >||
                <ListItem grow=1.0>
                    <Select
                        width={Extent::fraction(1.0)}
                        options={view! {
                            <ChoiceItem value=None label={inherited_text_label} />
                            <ForEach value={DisplaySettings::TEXT_SIZES.to_vec()}>|points: u32|
                                <ChoiceItem value={Some(points)} label={format!("{points} pt")} />
                            </ForEach>
                            <ForEach value={custom_text}>|points: u32|
                                <ChoiceItem
                                    value={Some(points)}
                                    label={format!("Custom ({points} pt)")}
                                />
                            </ForEach>
                        }}
                        selected={Binding::new(selected_text, move |chosen: Option<Option<u32>>| {
                            if let Some(points) = chosen {
                                set_text.call(points);
                            }
                        })}
                        label="Text size"
                        disabled={read_only}
                        @test_id={"display.text-size"}
                    />
                </ListItem>
            </LayeredSettingsRow>
            <LayeredSettingsRow
                setting={keyboard_row}
                label="On-screen keyboard height"
                description="How much of the screen the app's own on-screen keyboard covers."
                locked={read_only}
                id={"display.keyboard".to_owned()}
            >||
                <ListItem grow=1.0>
                    <Select
                        width={Extent::fraction(1.0)}
                        options={view! {
                            <ChoiceItem value=None label={inherited_keyboard_label} />
                            <ForEach
                                value={DisplaySettings::KEYBOARD_HEIGHTS.to_vec()}
                            >|percent: u32|
                                <ChoiceItem value={Some(percent)} label={format!("{percent}%")} />
                            </ForEach>
                            <ForEach value={custom_keyboard}>|percent: u32|
                                <ChoiceItem
                                    value={Some(percent)}
                                    label={format!("Custom ({percent}%)")}
                                />
                            </ForEach>
                        }}
                        selected={Binding::new(selected_keyboard, move |chosen: Option<Option<u32>>| {
                            if let Some(percent) = chosen {
                                set_keyboard.call(percent);
                            }
                        })}
                        label="On-screen keyboard height"
                        disabled={read_only}
                        @test_id={"display.keyboard"}
                    />
                </ListItem>
            </LayeredSettingsRow>
        </Section>
    }
}

#[component]
fn ThemeSelect(
    chosen: Prop<Option<ThemeKind>>,
    inherited: Prop<String>,
    on_change: Callback<Option<ThemeKind>>,
    disabled: Prop<bool>,
) -> NodeId {
    view! {
        <PreferenceSelect
            choices={ThemeKind::ALL.to_vec()}
            name={ThemeKind::name as fn(_) -> _}
            inherited
            chosen
            on_change
            label="Theme"
            disabled
        />
    }
}

#[component]
fn MotionSelect(
    chosen: Prop<Option<Motion>>,
    inherited: Prop<String>,
    on_change: Callback<Option<Motion>>,
    disabled: Prop<bool>,
) -> NodeId {
    view! {
        <PreferenceSelect
            choices={Motion::ALL.to_vec()}
            name={Motion::name as fn(_) -> _}
            inherited
            chosen
            on_change
            label="Motion"
            disabled
        />
    }
}

#[component]
fn GlassSelect(
    chosen: Prop<Option<GlassUse>>,
    inherited: Prop<String>,
    on_change: Callback<Option<GlassUse>>,
    disabled: Prop<bool>,
) -> NodeId {
    view! {
        <PreferenceSelect
            choices={GlassUse::ALL.to_vec()}
            name={GlassUse::name as fn(_) -> _}
            inherited
            chosen
            on_change
            label="Glass"
            disabled
        />
    }
}

#[component]
fn PreferenceSelect<V>(
    choices: Vec<V>,
    name: fn(V) -> &'static str,
    inherited: Prop<String>,
    chosen: Prop<Option<V>>,
    on_change: Callback<Option<V>>,
    label: &'static str,
    disabled: Prop<bool>,
) -> NodeId
where
    V: Copy + PartialEq + Eq + std::hash::Hash + 'static,
{
    let selected = create_memo(move || Some(chosen.get()));
    view! {
        <Select
            width={Extent::fraction(1.0)}
            options={view! {
                <ChoiceItem value=None label={inherited} />
                <ForEach value={choices}>|choice: V|
                    <ChoiceItem value={Some(choice)} label={name(choice).to_owned()} />
                </ForEach>
            }}
            selected={Binding::new(selected, move |picked: Option<Option<V>>| {
                if let Some(picked) = picked {
                    on_change.call(picked);
                }
            })}
            label
            disabled
        />
    }
}
