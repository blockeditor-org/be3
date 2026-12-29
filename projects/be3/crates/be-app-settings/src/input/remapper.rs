use be_block_input::input_settings::RemapperChoice;
use be_block_input::{InputRemapper, InputRemapperContent, InputSettings};
use be_sdk_beui::be_block_content::Root;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{BlockParent, Editor, LayeredSettingsRow, LiveExt, NewBlock, OpenRequest};

use uuid::Uuid;

use super::ui::Settings;
use beui::Extent;

#[component]
pub(super) fn RemapperSetting(editor: Editor, settings: Settings, read_only: Memo<bool>) -> NodeId {
    let effective = settings.effective();
    let remapper = InputSettings::remapper_setting();
    let set_remapper = settings.setter(&remapper);
    let row = settings.row(&remapper);
    let remappers = create_memo(move || {
        editor
            .block_types()
            .get()
            .editors_for(InputRemapper::CONTENT_TYPE, None)
            .into_iter()
            .filter(|entry| entry.edits == be_sdk_beui::Edits::Type(InputRemapper::CONTENT_TYPE))
            .map(|entry| (entry.editor, entry.name.clone()))
            .collect::<Vec<(Uuid, String)>>()
    });
    let keys = create_memo(move || {
        remappers.with(|remappers| remappers.iter().map(|(id, _)| *id).collect::<Vec<Uuid>>())
    });
    let chosen = create_memo(move || effective.get().remapper);
    let selected = create_memo(move || chosen.get().map(|choice| choice.editor));
    let set_here = row.modified();
    let none = create_memo(move || keys.with(Vec::is_empty));
    let link_off = move || none.get() || (read_only.get() && chosen.get().is_none());
    let detail = move || {
        let name = |editor: Uuid| {
            remappers.with(|remappers| {
                remappers
                    .iter()
                    .find(|(id, _)| *id == editor)
                    .map(|(_, name)| name.clone())
            })
        };
        match chosen.get() {
            Some(choice) => format!("Edited with {}.", name(choice.editor).unwrap_or_default()),
            None if none.get() => "No app here remaps input.".to_owned(),
            None => "None yet: opening them makes them.".to_owned(),
        }
    };
    let create = move |remapper: Uuid| {
        let name = remappers.with_untracked(|remappers| {
            remappers
                .iter()
                .find(|(id, _)| *id == remapper)
                .map(|(_, name)| name.clone())
                .unwrap_or_default()
        });
        let parent = settings.block_for(&InputSettings::remapper_setting())?;
        let block = editor.create_block(
            NewBlock::of(&InputRemapperContent::default(), BlockParent::Block(parent)).named(name),
        );
        let choice = RemapperChoice {
            block,
            editor: remapper,
        };
        set_remapper.call(Some(choice));
        Some(choice)
    };
    let choose = move |picked: Option<Uuid>| {
        let Some(remapper) = picked else {
            return;
        };
        if chosen.get_untracked().map(|choice| choice.editor) != Some(remapper) {
            create(remapper);
        }
    };
    let open = move || {
        let choice = match chosen.get_untracked() {
            Some(choice) => choice,
            None => match keys.with_untracked(|keys| keys.first().copied()) {
                Some(remapper) if !read_only.get_untracked() => match create(remapper) {
                    Some(choice) => choice,
                    None => return,
                },
                _ => return,
            },
        };
        editor.open(OpenRequest {
            editor: Some(choice.editor),
            ..OpenRequest::of(choice.block, InputRemapper::CONTENT_TYPE)
        });
    };
    let reset = move || {
        set_remapper.call(None);
    };
    let asking = create_signal(false);
    let row = row.with_reset(Callback::new(move |()| asking.set(true)));
    let confirmed = move || {
        asking.set(false);
        reset();
    };
    view! {
        <List spacing=Space::None>
            <Section grouped=true title="Remaps">
                <LayeredSettingsRow
                    setting={row}
                    label="Remapper"
                    description="The app that changes keys, buttons and wheel turns in a Linux session."
                    locked={read_only}
                    id={"input.remapper".to_owned()}
                >||
                    <ListItem grow=1.0>
                        <Select
                            width={Extent::fraction(1.0)}
                            options={view! {
                                <ForEach value={keys}>|remapper: Uuid| {
                                    let label = create_memo(move || {
                                        remappers.with(|remappers| {
                                            remappers
                                                .iter()
                                                .find(|(id, _)| *id == remapper)
                                                .map(|(_, name)| name.clone())
                                                .unwrap_or_default()
                                        })
                                    });
                                    view! {
                                        <ChoiceItem value=remapper label={label} />
                                    }
                                }</ForEach>
                            }}
                            selected={Binding::new(selected, choose)}
                            label="Remapper"
                            disabled={read_only}
                            @test_id={"input.remapper"}
                        />
                    </ListItem>
                </LayeredSettingsRow>
                <GroupedRow modified={set_here}>
                    <ActionRow
                        label="Remaps"
                        detail={detail}
                        trailing=RowTrailing::Chevron
                        disabled={link_off}
                        @test_id={"input.remaps"}
                        on_click={open}
                    />
                </GroupedRow>
            </Section>
            <Dialog
                open={asking}
                kind=DialogKind::Alert
                title="Reset the remapper?"
                id="input.remapper.reset"
                actions={vec![DialogAction::destructive("Reset", confirmed), DialogAction::cancel("Cancel")]}
                on_dismiss={move || asking.set(false)}
            >
                <DialogMessage
                    text="Resetting deletes the remaps made here, and this device follows the ones its other settings pick, if any."
                />
            </Dialog>
        </List>
    }
}
