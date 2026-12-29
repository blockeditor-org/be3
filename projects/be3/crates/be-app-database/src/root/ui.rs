use be_sdk_beui::be_block_content::{BlockContent, ObjectId};
use be_sdk_beui::beui::dock::{DockPane, DockSplit, DockTab, Docking};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, Vec2};
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, LiveExt};
use be_sdk_beui::{BlockLink, ChildBlock, ChildMode, ChildTarget, Editor};
use be_type_database::DatabaseSchemaContent;
use be_type_database::database::{Database, DatabaseContent};
use be_type_database::database_view::{self, DatabaseViewContent};
use beui::Direction;
use uuid::Uuid;

const INTRINSIC_WIDTH: f32 = 400.0;
const ROW_HEIGHT: f32 = 24.0;
const CHROME_HEIGHT: f32 = 90.0;

#[component]
pub fn DatabaseEditor(editor: Editor) -> NodeId {
    let database = editor.block_content::<DatabaseContent>();
    let rows = watch_views(editor);
    let schema_ref = database.field(ObjectId::ROOT, Database::SCHEMA);
    let schema = create_memo(move || schema_ref.get().map(Uuid::from));

    create_effect(move || {
        let height = CHROME_HEIGHT + ROW_HEIGHT * rows.with(Vec::len) as f32;
        editor.set_intrinsic_size(Vec2::new(INTRINSIC_WIDTH, height));
    });

    let read_only = create_memo(move || !editor.editable().get());
    let block_id = editor.block_id();
    let new_view = move || {
        let blocks = editor.blocks();
        let parent_of = |block: Uuid| blocks.info(block).get().and_then(|info| info.parent);
        let container = match parent_of(block_id) {
            Some(BlockParent::Block(above))
                if blocks
                    .info(above)
                    .get()
                    .is_some_and(|info| info.block_type == DatabaseViewContent::CONTENT_TYPE) =>
            {
                parent_of(above)
            }
            other => other,
        };
        let container = container.and_then(BlockParent::block);
        let created = blocks.create(
            &DatabaseViewContent::new(&database_view::DatabaseView::of(block_id)),
            match container {
                Some(_) => BlockParent::Detached,
                None => BlockParent::Unfiled,
            },
        );
        if let Some(container) = container {
            editor.host().place_block(
                created,
                DatabaseViewContent::CONTENT_TYPE,
                BlockParent::Block(container),
                false,
            );
        }
    };

    let content = NodeRef::new();
    editor.content(&content);
    view! {
        <Docking>
            <DockSplit>
                <DockPane stage=true>
                    <DockTab>
                        <Page @node_ref={&content} title="Views">
                            <ListItem sticky=true gap={Some(Space::Lg.px())}>
                                <Frame
                                    fill=ColorRole::Background
                                    padding={Padding::vertical(Space::Md)}
                                >
                                    <List direction=Direction::Horizontal spacing=Space::None>
                                        <Button
                                            label="New view"
                                            role=ButtonRole::Primary
                                            disabled={read_only}
                                            @test_id={"database.new-view"}
                                            on_click={new_view}
                                        />
                                        <Spacer />
                                    </List>
                                </Frame>
                            </ListItem>
                            <ViewLinks editor={editor} rows={rows} />
                        </Page>
                    </DockTab>
                </DockPane>
                <DockPane chrome=true>
                    <DockTab title="Schema" bare=true>
                        <SchemaPanel @test_id={"database.schema"} editor={editor} schema={schema} />
                    </DockTab>
                </DockPane>
            </DockSplit>
        </Docking>
    }
}

#[component]
fn ViewLinks(editor: Editor, rows: Memo<Vec<BlockInfo>>) -> NodeId {
    let keys =
        create_memo(move || rows.with(|rows| rows.iter().map(|row| row.id).collect::<Vec<Uuid>>()));
    view! {
        <List spacing=Space::Xs>
            <ForEach
                value={keys}
                fallback={|| view! {
                    <EmptyState title="This database has no views yet." />
                }}
            >|id: Uuid| {
                let target = Some(ChildTarget::new(id, DatabaseViewContent::CONTENT_TYPE));
                view! {
                    <BlockLink
                        editor={editor}
                        block={target}
                        @test_id={format!("database.view.{id}")}
                    />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn SchemaPanel(editor: Editor, schema: Memo<Option<Uuid>>) -> NodeId {
    let target = create_memo(move || {
        schema
            .get()
            .map(|id| ChildTarget::new(id, DatabaseSchemaContent::CONTENT_TYPE))
    });
    view! {
        <List spacing=Space::None>
            <Show value={move || schema.get().is_none()}>
                <Frame padding={Padding::all(Space::Md)}>
                    <Text style=TextStyle::CAPTION>"This database has no schema."</Text>
                </Frame>
            </Show>
            <ListItem grow=1.0>
                <ChildBlock editor={editor} block={target} mode=ChildMode::Live />
            </ListItem>
        </List>
    }
}

fn watch_views(editor: Editor) -> Memo<Vec<BlockInfo>> {
    let references = editor
        .blocks()
        .blocks(BlockQuery::Backrefs(editor.block_id()));
    hold(create_memo(move || {
        references.get().map(|references| {
            references
                .into_iter()
                .filter(|reference| reference.block_type == DatabaseViewContent::CONTENT_TYPE)
                .collect()
        })
    }))
}
