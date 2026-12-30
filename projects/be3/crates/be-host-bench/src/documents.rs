use be_block_client::ExportedEntry;
use be_block_client::transfer::{SavedBlock, encode};
use be_block_content::be_block_model::RichText;
use be_block_content::{BlockContent, BlockMetadata};
use be_block_keys::{RecoveryPhrase, RecoverySecret};
use be_type_chat::{ChatContent, ChatEntry};
use be_type_database::{
    Database, DatabaseContent, DatabaseSchema, DatabaseSchemaContent, DatabaseView,
    DatabaseViewContent,
    database::{DatabaseValue, Made},
    database_schema::DatabaseFieldType,
};
use be_type_deterministic_game::{DeterministicGame, DeterministicGameContent, GameModuleFile};
use be_type_image::{ImageContent, ImageHeader};
use be_type_infinite_canvas::{
    Canvas, CanvasContent, CanvasEntity, CanvasPathPoint, CanvasPoint, CanvasShape, CanvasTransform,
};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;
use uuid::Uuid;

/// The folder `large_and_small` puts everything in.
pub const FOLDER: &str = "Documents";
const COLUMNS: usize = 100;
pub const PARAGRAPH: &str = "Bread, milk and two lemons; the plumber comes on Thursday, before noon. \
    Ask whether the second key was ever found, and write to the landlord about it.\n\n";
const CHAT_APP: &str = "be3.chat";

/// Who wrote the messages of the chats: a device shows only those an account it can look up signed.
pub struct Author {
    pub account: Uuid,
    pub secret: RecoverySecret,
}

impl Author {
    /// The account that the words of `phrase` recover.
    pub fn of(account: Uuid, phrase: &[String]) -> Result<Self, String> {
        let phrase = RecoveryPhrase::parse(&phrase.join(" ")).map_err(|error| error.to_string())?;
        Ok(Self {
            account,
            secret: phrase.secret(),
        })
    }
}

/// A block file of a folder holding a small and a large block of each kind people open most:
/// what a gesture is timed in.
pub fn large_and_small(items: usize, author: &Author) -> Vec<u8> {
    let mut file = File::default();
    let folder = file.add::<FolderContent>(None, FOLDER, None);
    for (size, [bytes, shapes, rows, messages, children]) in [
        ("Small", [1_000, 100, 20, 20, 10]),
        ("Large", [1_000_000, 10_000, 10_000, 1_000, items]),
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
    encode(file.0)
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
        file.add_note(folder, &note_name(note), paragraphs);
    }
    file.fill_folders();
    encode(file.0)
}

/// A block file of a folder of texts, by their names.
pub fn texts_of(texts: &[(&str, TextBlock)]) -> Vec<u8> {
    let mut file = File::default();
    let folder = file.add::<FolderContent>(None, NOTES, None);
    for (name, text) in texts {
        file.add(Some(folder), name, Some(TextContent::new(text)));
    }
    file.fill_folders();
    encode(file.0)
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

    fn add_note(&mut self, folder: usize, name: &str, paragraphs: usize) {
        let text = format!("{name}\n\n{}", PARAGRAPH.repeat(paragraphs));
        let content = TextContent::new(&TextBlock::of(&text).root());
        self.add(Some(folder), name, Some(content));
    }

    fn add_database(&mut self, folder: usize, name: &str, rows: usize) -> usize {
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
            held.apply(&Database::add_row(Made::default(), values).1);
        }
        let shown = DatabaseViewContent::new(&DatabaseView::of(self.0[database].id));
        self.fill(view, &shown);
        self.fill(database, &held);
        view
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

/// A folder with one canvas of `count` things, as a person fills one: mostly shapes and strokes,
/// some text, and a picture, a note or a game now and then, the first game near the middle. Each
/// game is played with `rules`, a game module.
pub fn board(count: usize, rules: &[u8]) -> Result<Vec<u8>, String> {
    let mut file = File::default();
    let folder = file.add::<FolderContent>(None, FOLDER, None);
    let board = file.add::<CanvasContent>(Some(folder), "Board", None);
    let module = GameModuleFile::from_file("chess.wasm", rules.to_vec());
    let module = file.add(Some(board), "Chess", Some(module));
    let module = file.0[module].id;
    let picture = picture()?;
    let mut entities = Vec::with_capacity(count);
    for index in 0..count {
        let mut entity = thing(index);
        let block = match index % 100 {
            _ if index % 1_000 == GAME => {
                let game = DeterministicGameContent::new(&DeterministicGame::of(module));
                Some(file.add(Some(board), "Game", Some(game)))
            }
            30 | 70 => Some(file.add(Some(board), "Picture", Some(picture.clone()))),
            50 | 90 => {
                let note = TextContent::new(&TextBlock::of(&crate::text(400)).root());
                Some(file.add(Some(board), "Note", Some(note)))
            }
            _ => None,
        };
        if let Some(block) = block {
            entity.shape = match index % 100 {
                30 | 70 => CanvasShape::Image,
                _ => CanvasShape::Editor,
            };
            entity.block = Some(file.0[block].id);
        }
        entities.push(entity);
    }
    file.fill(board, &CanvasContent::new(&Canvas::with_entities(entities)));
    file.fill_folders();
    Ok(encode(file.0))
}

/// How many embeds the canvas of `embeds` shows.
pub const EMBEDS: usize = 50;

/// What the embeds of a canvas are.
#[derive(Clone, Copy)]
pub enum Embeds {
    Texts,
    Databases,
    Canvases,
}

impl Embeds {
    pub const ALL: [Self; 3] = [Self::Texts, Self::Databases, Self::Canvases];

    pub fn name(self) -> &'static str {
        match self {
            Self::Texts => "texts",
            Self::Databases => "databases",
            Self::Canvases => "canvases",
        }
    }
}

/// A folder with one canvas of `EMBEDS` blocks of their own, in `columns` about its middle, each
/// `size` large and `apart` from the next.
pub fn embeds(kind: Embeds, columns: usize, apart: (f32, f32), size: (f32, f32)) -> Vec<u8> {
    let mut file = File::default();
    let folder = file.add::<FolderContent>(None, FOLDER, None);
    let board = file.add::<CanvasContent>(Some(folder), "Board", None);
    let rows = EMBEDS.div_ceil(columns);
    let from_middle = |place: usize, of: usize| place as f32 - (of - 1) as f32 / 2.0;
    let entities: Vec<CanvasEntity> = (0..EMBEDS)
        .map(|index| {
            let name = format!("Embed {index}");
            let block = match kind {
                Embeds::Texts => {
                    let text = TextBlock::of(&PARAGRAPH.repeat(10)).root();
                    file.add(Some(board), &name, Some(TextContent::new(&text)))
                }
                Embeds::Databases => file.add_database(board, &name, 50),
                Embeds::Canvases => {
                    let canvas = Canvas::with_entities((0..100).map(thing));
                    file.add(Some(board), &name, Some(CanvasContent::new(&canvas)))
                }
            };
            let center = CanvasPoint::new(
                from_middle(index % columns, columns) * apart.0,
                from_middle(index / columns, rows) * apart.1,
            );
            let transform = CanvasTransform::new(center, CanvasPoint::new(size.0, size.1), 0.0);
            let mut entity = CanvasEntity::new(CanvasShape::Editor, transform);
            entity.id = Uuid::from_u128(index as u128 + 1);
            entity.block = Some(file.0[block].id);
            entity
        })
        .collect();
    file.fill(board, &CanvasContent::new(&Canvas::with_entities(entities)));
    file.fill_folders();
    encode(file.0)
}

/// Which of every thousand things of a board is a game.
pub const GAME: usize = 4;

/// The `index`th thing of a board but for what shows a block, out from its middle.
fn thing(index: usize) -> CanvasEntity {
    let (column, row) = spiral(index);
    let center = CanvasPoint::new(column as f32 * 260.0, row as f32 * 200.0);
    let size = CanvasPoint::new(200.0, 150.0);
    let transform = CanvasTransform::new(center, size, 0.0);
    let world = |x: f32, y: f32| CanvasPoint::new(center.x + x * size.x, center.y + y * size.y);
    let mut entity = match index % 10 {
        0 | 1 | 5 => CanvasEntity::new(CanvasShape::Rectangle, transform),
        2 | 6 => CanvasEntity::new(CanvasShape::Ellipse, transform),
        3 => CanvasEntity::path(&[world(-0.5, 0.5), world(0.0, -0.5), world(0.5, 0.5)]),
        4 | 9 => {
            let mut text = CanvasEntity::new(CanvasShape::Text, transform);
            text.text = RichText::plain(format!("Thing {index}, as someone wrote it down"));
            text
        }
        _ => {
            let points = (0..40)
                .map(|step| {
                    let along = step as f32 / 39.0;
                    world(along - 0.5, (along * 9.0).sin() * 0.5)
                })
                .map(CanvasPathPoint::new)
                .collect::<Vec<_>>();
            let mut stroke = CanvasEntity::new(CanvasShape::Freehand, transform);
            stroke.pressures = vec![0.5; points.len()];
            stroke.set_world_points(points);
            stroke
        }
    };
    entity.id = Uuid::from_u128(index as u128 + 1);
    entity.style.seed = index as u32;
    entity
}

/// The `index`th place of a square spiral out from the middle.
fn spiral(index: usize) -> (i64, i64) {
    let ring = ((index as f64).sqrt() as i64 + 1) / 2;
    if ring == 0 {
        return (0, 0);
    }
    let side = 2 * ring;
    let along = index as i64 - (side - 1) * (side - 1);
    match along / side {
        0 => (ring, along - ring + 1),
        1 => (ring - 1 - (along - side), ring),
        2 => (-ring, ring - 1 - (along - 2 * side)),
        _ => (along - 3 * side - ring + 1, -ring),
    }
}

/// A picture of 640 by 480 that a photograph's worth of detail does not compress away.
fn picture() -> Result<ImageContent, String> {
    let (width, height) = (640, 480);
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|pixel| {
            let (x, y) = (pixel % width, pixel / width);
            [x / 3, y / 2, (x * y) / 700 + (x * 7 + y * 13) % 9].map(|channel| channel as u8)
        })
        .collect();
    let mut data = Vec::new();
    let mut encoder = png::Encoder::new(&mut data, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let written = |error: png::EncodingError| format!("could not write a picture: {error}");
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(written)?;
    let header = ImageHeader {
        source_name: "picture.png".to_owned(),
        media_type: "image/png".to_owned(),
        width,
        height,
        ..ImageHeader::default()
    };
    Ok(ImageContent::new(header, data))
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
            let signature = author.secret.sign(&be_block_client::entry_statement(
                Uuid::nil(),
                chat,
                id,
                said.hash(CHAT_APP),
            ));
            ExportedEntry {
                organization: Uuid::nil(),
                block: chat,
                seq: message as u64,
                id,
                author: author.account,
                arrival: time,
                said: Some(said),
                signature,
                rest: be_wasm_schema::Unknown::default(),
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
