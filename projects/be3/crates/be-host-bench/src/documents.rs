use be_block_client::ExportedEntry;
use be_block_client::transfer::{SavedBlock, encode};
use be_block_content::{BlockContent, BlockMetadata};
use be_block_keys::RecoverySecret;
use be_type_chat::{ChatContent, ChatEntry};
use be_type_database::{
    Database, DatabaseContent, DatabaseSchema, DatabaseSchemaContent, DatabaseView,
    DatabaseViewContent, database::DatabaseValue, database_schema::DatabaseFieldType,
};
use be_type_infinite_canvas::{
    Canvas, CanvasContent, CanvasEntity, CanvasPoint, CanvasShape, CanvasTransform,
};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;
use uuid::Uuid;

/// The folder `large_and_small` puts everything in.
pub const FOLDER: &str = "Documents";
const COLUMNS: usize = 100;
const CHAT_APP: &str = "be3.chat";

/// Who wrote the messages of the chats: a device shows only those an account it can look up signed.
pub struct Author {
    pub account: Uuid,
    pub secret: RecoverySecret,
}

/// A block file of a folder holding a small and a large block of each kind people open most:
/// what a gesture is timed in.
pub fn large_and_small(items: usize, author: &Author) -> Vec<u8> {
    let mut file = File::default();
    let folder = file.add::<FolderContent>(None, FOLDER, None);
    for (size, [bytes, shapes, rows, messages, children]) in [
        ("Small", [1_000, 100, 20, 20, 10]),
        ("Large", [1_000_000, 10_000, 10_000, 10_000, items]),
    ] {
        let named = |kind: &str| format!("{size} {kind}");
        file.add(
            Some(folder),
            &named("text"),
            Some(TextContent::new(&TextBlock::of(&crate::text(bytes)).root())),
        );
        let canvas = Canvas::with_entities((0..shapes).map(shape));
        file.add(
            Some(folder),
            &named("canvas"),
            Some(CanvasContent::new(&canvas)),
        );
        file.add_database(folder, &named("database"), rows);
        let chat = file.add::<ChatContent>(Some(folder), &named("chat"), None);
        file.0[chat].log = messages_in(file.0[chat].id, messages, author);
        let inner = file.add::<FolderContent>(Some(folder), &named("folder"), None);
        for item in 0..children {
            file.add::<FolderContent>(Some(inner), &format!("Item {item}"), None);
        }
    }
    file.fill_folders();
    encode(&file.0)
}

/// The folder `notes` puts them in.
pub const NOTES: &str = "Notes";

/// A block file of a folder of `count` notes, as a person keeps them: named by their first line,
/// a few paragraphs each and every tenth a long one.
pub fn notes(count: usize) -> Vec<u8> {
    let mut file = File::default();
    let folder = file.add::<FolderContent>(None, NOTES, None);
    for note in 0..count {
        let paragraphs = match note % 10 {
            0 => 60,
            _ => 3 + note % 4,
        };
        let name = note_name(note);
        let paragraph = "Bread, milk and two lemons; the plumber comes on Thursday, before noon. \
            Ask whether the second key was ever found, and write to the landlord about it.\n\n";
        let text = format!("{name}\n\n{}", paragraph.repeat(paragraphs));
        let content = TextContent::new(&TextBlock::of(&text).root());
        file.add(Some(folder), &name, Some(content));
    }
    file.fill_folders();
    encode(&file.0)
}

pub fn note_name(note: usize) -> String {
    format!("Note {note}")
}

#[derive(Default)]
struct File(Vec<SavedBlock>);

impl File {
    fn add<C: BlockContent>(
        &mut self,
        parent: Option<usize>,
        name: &str,
        content: Option<C>,
    ) -> usize {
        self.0.push(SavedBlock {
            id: Uuid::now_v7(),
            block_type: C::CONTENT_TYPE,
            parent,
            metadata: BlockMetadata::named(name),
            references: content.as_ref().map_or(Vec::new(), C::references),
            content: content.as_ref().map(C::encode),
            log: Vec::new(),
        });
        self.0.len() - 1
    }

    fn add_database(&mut self, folder: usize, name: &str, rows: usize) {
        let view = self.add::<DatabaseViewContent>(Some(folder), name, None);
        let database = self.add::<DatabaseContent>(Some(view), name, None);
        let mut columns = DatabaseSchemaContent::default();
        let (title, add_title) = DatabaseSchema::add_field("Title", DatabaseFieldType::String);
        let (count, add_count) = DatabaseSchema::add_field("Count", DatabaseFieldType::Number);
        columns.apply(&add_title);
        columns.apply(&add_count);
        let schema = self.add(Some(database), "", Some(columns));

        let mut held = DatabaseContent::new(&Database::with_schema(self.0[schema].id));
        for row in 0..rows {
            let values = [
                (title, DatabaseValue::String(format!("Row {row}"))),
                (count, DatabaseValue::Number(row as f64)),
            ];
            held.apply(&Database::add_row(values).1);
        }
        let shown = DatabaseViewContent::new(&DatabaseView::of(self.0[database].id));
        self.fill(view, &shown);
        self.fill(database, &held);
    }

    /// Has each folder list what was put in it.
    fn fill_folders(&mut self) {
        for folder in 0..self.0.len() {
            if self.0[folder].block_type != FolderContent::CONTENT_TYPE {
                continue;
            }
            let mut listed = FolderContent::default();
            for child in self.0.iter().filter(|block| block.parent == Some(folder)) {
                listed.apply(&listed.root().add(child.id));
            }
            self.fill(folder, &listed);
        }
    }

    fn fill<C: BlockContent>(&mut self, block: usize, content: &C) {
        self.0[block].references = content.references();
        self.0[block].content = Some(content.encode());
    }
}

/// The log of `chat`, as `author` wrote it.
fn messages_in(chat: Uuid, count: usize, author: &Author) -> Vec<ExportedEntry> {
    let start = 1_770_000_000_000;
    (0..count)
        .map(|message| {
            let time = start + message as i64 * 60_000;
            let body = format!("Message {message}: the quick brown fox jumps over the lazy dog");
            let entry = ChatEntry::Message {
                time,
                body,
                reply_to: None,
                attachments: Vec::new(),
            };
            let id = Uuid::now_v7();
            let said = be_block_client::Said {
                salt: Default::default(),
                bytes: entry.encode(),
            };
            let signed = be_block_protocol::log_signed(id, said.hash(CHAT_APP));
            let signature = author.secret.sign_authored(chat.into_bytes(), &signed);
            ExportedEntry {
                block: chat,
                seq: message as u64,
                id,
                author: author.account,
                arrival: time,
                said: Some(said),
                signature,
            }
        })
        .collect()
}

fn shape(index: usize) -> CanvasEntity {
    let (row, column) = (index / COLUMNS, index % COLUMNS);
    let kind = match index % 2 {
        0 => CanvasShape::Rectangle,
        _ => CanvasShape::Ellipse,
    };
    let center = CanvasPoint::new(column as f32 * 80.0, row as f32 * 60.0);
    let transform = CanvasTransform::new(center, CanvasPoint::new(60.0, 40.0), 0.0);
    CanvasEntity::new(kind, transform)
}
