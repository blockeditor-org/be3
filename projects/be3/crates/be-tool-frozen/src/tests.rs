use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use be_block_client::{Credentials, Peer, PeerConfig};
use be_block_content::Root;
use be_block_content::be_block_model::{Document, Edit, List, ObjectId};
use be_block_store::MemoryStore;
use be_server::Running;
use be_tool_cli::tracker::Tracker;
use be_type_database::database::{DatabaseRow, DatabaseValue};
use be_type_database::database_schema::SchemaField;
use be_type_database::database_view::DatabaseViewKind;
use be_type_database::{Database, DatabaseContent, DatabaseView, DatabaseViewContent};
use be_type_text::{TextBlock, TextContent};
use uuid::Uuid;

use crate::snapshots::{SNAPSHOTS, Snapshot};
use crate::{scene, tables};

mod a_snapshot_made_now_serves_what_it_held;
mod every_kept_block_file_still_uploads_with_all_it_holds;
mod every_snapshot_of_a_servers_data_still_serves_what_it_held;

pub(crate) fn sources() -> be_tool_cli::tracker::Sources {
    Box::new(be_type_bundle::sources)
}

/// An open server that keeps every upload no block holds: a snapshot's are older than the
/// default grace, and the test checks they still count.
fn config() -> be_server::ServerConfig {
    be_server::ServerConfig {
        upload_grace: std::time::Duration::from_secs(100 * 365 * 24 * 60 * 60),
        ..be_server::ServerConfig::OPEN
    }
}

fn install() {
    be_lib_build_id::install("frozen");
}

async fn start(data: Option<PathBuf>) -> Running {
    install();
    match data {
        Some(data) => Running::at(data, config()).await,
        None => Running::start(config()).await,
    }
}

struct Unpacked {
    root: PathBuf,
    data: PathBuf,
    backup: PathBuf,
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn unpack(snapshot: &Snapshot, files: &[u8]) -> Unpacked {
    let root = std::env::temp_dir().join(format!("be-frozen-{}-{}", snapshot.name, Uuid::new_v4()));
    let unpacked = Unpacked {
        data: root.join("data"),
        backup: root.join("backup"),
        root,
    };
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(files)).unwrap();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.enclosed_name().unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        let mut targets = vec![unpacked.root.join(&name)];
        if let Ok(object) = name.strip_prefix("data")
            && object.starts_with("objects")
        {
            targets.push(unpacked.backup.join(object));
        }
        for target in targets {
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, &bytes).unwrap();
        }
    }
    outlast(&unpacked.data);
    unpacked
}

/// Has what ends by the clock (sessions that were not used for long, invitations) end a day from now
/// in the server's data unpacked at `data`: a snapshot says what later builds read, however old it
/// is. What is kept in the repository stays as it was written.
fn outlast(data: &Path) {
    let database = rusqlite::Connection::open(data.join("metadata.sqlite")).unwrap();
    let ends = "unixepoch() + 86400";
    for (table, column) in [("sessions", "expires"), ("links", "invite_expires")] {
        let moved = database
            .execute(
                &format!("UPDATE {table} SET {column} = {ends} WHERE {column} != 0"),
                [],
            )
            .unwrap();
        assert!(moved > 0, "the scene has {table} that end");
    }
}

/// The tables `held`, in the order `freeze::write_tables` gives, which name the text `linked`. They
/// take edits too.
async fn check_tables(peer: &Peer<MemoryStore>, held: &[Uuid], linked: Uuid) {
    let [people, tasks, views @ ..] = held else {
        panic!("the folder holds something else")
    };
    assert_eq!(views.len(), tables::VIEWS.len());
    let table: DatabaseContent = peer.open(*tasks).await.unwrap().unwrap();
    let named = tables::Named {
        people: *people,
        tasks: *tasks,
        page: table.root().rows[0].page().unwrap(),
        text: linked,
    };
    let page: TextContent = peer.open(named.page).await.unwrap().unwrap();
    assert_eq!(TextBlock::text(&page), tables::PAGE);
    let mut read = table.root();
    let own = read.view[0].value.clone();
    read.view = List::with_ids([(Database::VIEW_ID, keyed(&own))]);
    assert_eq!(read, tables::tasks(named));
    assert!(
        table.to_parts().children().len() > 1,
        "its rows are one part"
    );
    let linked: DatabaseContent = peer.open(*people).await.unwrap().unwrap();
    assert_eq!(linked.root(), tables::people(named));
    for (view, kind) in views.iter().zip(tables::VIEWS) {
        let content: DatabaseViewContent = peer.open(*view).await.unwrap().unwrap();
        assert_eq!(keyed(&content.root()), tables::view(kind, named));
    }

    let paper = DatabaseValue::String("Order paper".to_owned());
    let row = ObjectId::from_uuid(tables::SECOND);
    let removed = ObjectId::from_uuid(tables::THIRD);
    let edits = [
        Database::set_value(row, tables::TASK, Some(&paper)),
        SchemaField::rename(tables::COST, "Price"),
        DatabaseView::set_kind(Database::VIEW_ID, DatabaseViewKind::List),
        Database::remove_row(removed),
    ];
    let table = edited(peer, *tasks, table, &edits).await;
    let root = table.root();
    assert_eq!(root.rows.len(), tables::tasks(named).rows.len() - 1);
    assert_eq!(table.read::<DatabaseRow>(removed), None);
    let cell = table.read::<DatabaseRow>(row).unwrap();
    assert_eq!(cell.value(tables::TASK), Some(&paper));
    let mut fields = root.fields().into_iter();
    let renamed = fields.find(|field| field.id == tables::COST).unwrap();
    assert_eq!(renamed.name, "Price");
    assert_eq!(root.view[0].kind, DatabaseViewKind::List);

    let view: DatabaseViewContent = peer.open(views[0]).await.unwrap().unwrap();
    let kind = DatabaseView::set_kind(ObjectId::ROOT, DatabaseViewKind::List);
    let view = edited(peer, views[0], view, &[kind]).await;
    assert_eq!(view.root().kind, DatabaseViewKind::List);
}

/// `view` with what it has of each column under that column's own id: a copy keeps the ids that its
/// columns had, as an uploaded block file does.
fn keyed(view: &DatabaseView) -> DatabaseView {
    let hidden = DatabaseView::of_columns(&view.hidden);
    let widths = DatabaseView::of_columns(&view.widths);
    DatabaseView {
        hidden: hidden.into_iter().map(|(id, held)| (id, *held)).collect(),
        widths: widths
            .into_iter()
            .map(|(id, held)| (id, held.clone()))
            .collect(),
        ..view.clone()
    }
}

/// `content` as `block` is read once `edits` of it are saved.
async fn edited<M: Root + PartialEq + std::fmt::Debug>(
    peer: &Peer<MemoryStore>,
    block: Uuid,
    mut content: Document<M>,
    edits: &[Edit],
) -> Document<M> {
    let head = peer.summary(block).await.unwrap().head;
    for edit in edits {
        content.apply(edit);
    }
    let saved = peer.save(block, &content, head).await.unwrap();
    assert!(saved.published().is_some());
    let read: Document<M> = peer.open(block).await.unwrap().unwrap();
    assert_eq!(read.root(), content.root());
    read
}

fn id(text: &str) -> Uuid {
    Uuid::parse_str(text).unwrap()
}
