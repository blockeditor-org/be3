use std::collections::BTreeMap;

use be_sdk_beui::be_block_content::{BlockContent, Misread, ObjectId};
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{EditorExt, LiveExt, OpenRequest};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_database::{DatabaseValueEditor, RowValues, ValueLabels, watch_fields};
use be_sdk_ui_database::DatabaseValueChange;
use be_type_database::database::{CellValue, DatabaseValue};
use be_type_database::database_schema::{DatabaseSchema, DatabaseSchemaContent};
use uuid::Uuid;

use super::state::{
    CanvasState, attach_component, clear_damaged_value, remove_component, set_component_value,
};
use beui::{Align, Direction};

const SPACING: Space = Space::Md;

#[component]
pub(crate) fn CanvasComponents(state: CanvasState) -> NodeId {
    let open = create_signal(true);
    let schemas = create_memo(move || {
        let mut seen = Vec::new();
        for entity in state.selected_entities().iter() {
            for component in &entity.components {
                if !seen.contains(&component.schema_id) {
                    seen.push(component.schema_id);
                }
            }
        }
        seen
    });
    let add_button = NodeRef::new();
    let add = move || state.open_component_picker(add_button);
    view! {
        <Disclosure title="Components" open={open}>
            <List spacing=SPACING>
                <ForEach value={schemas}>|schema_id: Uuid|
                    <ComponentRow state schema_id />
                </ForEach>
                <List direction=Direction::Horizontal spacing=Space::None>
                    <Button
                        @node_ref={&add_button}
                        label="Add component…"
                        @test_id={"infinite-canvas.add-component"}
                        on_click={add}
                    />
                    <Spacer />
                </List>
            </List>
        </Disclosure>
    }
}

#[component]
fn ComponentRow(state: CanvasState, schema_id: Uuid) -> NodeId {
    let schema = state
        .editor()
        .content_signal::<DatabaseSchemaContent>(schema_id);
    let fields = watch_fields(schema.objects(ObjectId::ROOT, DatabaseSchema::FIELDS));
    let named = create_memo(move || {
        state
            .label_of(schema_id)
            .map(|label: BlockLabel| label.name)
            .unwrap_or_else(|| "Component".to_owned())
    });
    let attached = create_memo(move || {
        state
            .selected_entities()
            .iter()
            .filter(|entity| {
                entity
                    .components
                    .iter()
                    .any(|component| component.schema_id == schema_id)
            })
            .count()
    });
    let selected = create_memo(move || state.selected_entities().len());
    let partial = create_memo(move || attached.get() != selected.get());
    let coverage =
        create_memo(move || format!("Attached to {} of {}", attached.get(), selected.get()));
    let values = create_memo(move || {
        let mut shared: Option<RowValues> = None;
        for entity in state.selected_entities().iter() {
            let Some(component) = entity
                .components
                .iter()
                .find(|component| component.schema_id == schema_id)
            else {
                continue;
            };
            shared = Some(match shared {
                None => component.values.clone(),
                Some(held) => held
                    .into_iter()
                    .filter(|(field, value)| {
                        component
                            .values
                            .get(field)
                            .is_some_and(|held| held == value)
                    })
                    .collect(),
            });
        }
        shared.unwrap_or_default()
    });
    let unread = create_memo(move || {
        let selected = state.selected_entities();
        let components = selected.iter().flat_map(|entity| &entity.components);
        components
            .filter(|component| component.schema_id == schema_id)
            .flat_map(|component| component.unread.clone())
            .collect::<BTreeMap<Uuid, Misread>>()
    });
    let labels = create_memo(move || {
        let mut labels = ValueLabels::new();
        for entity in state.selected_entities().iter() {
            for component in &entity.components {
                for value in component.values.values() {
                    if let CellValue::Value(DatabaseValue::Block(reference)) = value
                        && let Some(label) = state.label_of(*reference)
                    {
                        labels.blocks.insert(*reference, label);
                    }
                }
            }
        }
        labels
    });
    let read_only = create_memo(move || {
        !state.editor().editable().get()
            || state
                .selected_entities()
                .iter()
                .any(|entity| entity.is_newer())
    });
    let add_all = move || {
        state.edit_components(|entities, selected| {
            attach_component(entities, selected, schema_id);
        });
    };
    let remove = move || {
        state.edit_components(|entities, selected| {
            remove_component(entities, selected, schema_id);
        });
    };
    let open_schema = move || {
        state.editor().open(OpenRequest::of(
            schema_id,
            DatabaseSchemaContent::CONTENT_TYPE,
        ));
    };
    let changed = move |change: DatabaseValueChange| {
        // Where one is shown as unread, all there is to do is clear it.
        let clears = unread.with_untracked(|unread| unread.contains_key(&change.field_id));
        state.edit_components(|entities, selected| match clears {
            true => clear_damaged_value(entities, selected, schema_id, change.field_id),
            false => {
                set_component_value(entities, selected, schema_id, change.field_id, change.value);
            }
        });
    };
    let picked = move |request: DatabaseBlockPickRequest| {
        state.open_value_picker(schema_id, request);
    };
    let prefix = format!("infinite-canvas.component.{schema_id:?}");
    let add_id = format!("{prefix}.add-to-all");
    let open_id = format!("{prefix}.open");
    let remove_id = format!("{prefix}.remove");
    view! {
        <List spacing=Space::Sm>
            <Text style=TextStyle::CAPTION>{named}</Text>
            <Show value={partial}>|| {
                let add_id = add_id.clone(); view! {
                    <List spacing=Space::Sm>
                        <Text style=TextStyle::CAPTION>{coverage}</Text>
                        <List direction=Direction::Horizontal spacing=Space::Xs>
                            <Button label="Add to all" @test_id={add_id} on_click={add_all} />
                            <Spacer />
                        </List>
                    </List>
                }
            }</Show>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs wrap=true>
                <Button label="Open schema" @test_id={open_id} on_click={open_schema} />
                <Button label="Remove" @test_id={remove_id} on_click={remove} />
            </List>
            <Show value={move || !partial.get()}>
                <DatabaseValueEditor
                    fields={fields}
                    values={values}
                    unread={unread}
                    labels={Reader::from(labels)}
                    disabled={read_only}
                    prefix={prefix.clone()}
                    on_change={changed}
                    on_pick={picked}
                />
            </Show>
            <Separator />
        </List>
    }
}
