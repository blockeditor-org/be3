use std::{
    fmt::Display,
    fs,
    io::{Cursor, Write as _},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use be_block_client::{Credentials, Peer, PeerConfig, RefsDb};
use be_block_content::{Along, BlockContent, BlockMetadata, MY_FILES, NAME};
use be_block_graph::{Access, BlockParent, PREFIXES_TYPE};
use be_block_keys::{Admits, RecoveryPhrase};
use be_block_protocol::{NotifyMode, OrganizationKind, OrganizationRole};
use be_block_store::{FileStore, MemoryStore, ObjectStore};
use be_lib_parts::ChunkerConfig;
use be_server::store::codes::{CodePurpose, CodeRequest};
use be_server::{
    ServerConfig,
    backup::{self, BackupKey, Directory},
};
use be_type_database::{DatabaseContent, DatabaseViewContent};
use be_type_image::{ImageContent, ImageHeader};
use be_type_text::{TextBlock, TextContent, TextIndentation, TextLanguage};
use be_type_workspace::{FileContent, FileHeader, FolderContent, WorkspaceContent};
use tokio::{net::TcpListener, sync::oneshot};
use uuid::Uuid;

use crate::{
    scene,
    snapshots::{Snapshot, Tables, Usage},
    tables,
};

const CLIENT: u64 = 0x6672_6f7a_656e;

/// A snapshot of the scene (`scene.rs`), made here, with its files zipped.
pub fn frozen(name: &str) -> Result<(Snapshot, Vec<u8>), String> {
    let root = std::env::temp_dir().join(format!("be-freeze-{}", Uuid::new_v4()));
    let [data, device, local, backup] =
        ["data", "device", "local", "backup"].map(|part| root.join(part));
    let frozen = freeze(name, &data, &device, &local, &backup);
    let _ = fs::remove_dir_all(&root);
    frozen
}

/// Makes the scene on a server of its own with its data in `data`, one device's in `device` and a
/// local account's in `local`, and answers what opens it, with the zip of them and of a backup of the
/// server's.
fn freeze(
    name: &str,
    data: &Path,
    device: &Path,
    local: &Path,
    target: &Path,
) -> Result<(Snapshot, Vec<u8>), String> {
    let mut snapshot = tokio::runtime::Runtime::new()
        .map_err(text)?
        .block_on(serve_scene(data, device, local))?;
    settle(&data.join("metadata.sqlite"))?;
    for kept in [device, local] {
        settle(&kept.join(scene::DEVICE_REFS))?;
    }

    let backup_key = BackupKey::generate();
    snapshot.name = kept(name);
    snapshot.backup_key = kept(backup_key.to_hex());
    let report = backup::backup(
        data,
        None,
        &Directory(target.to_path_buf()),
        &backup_key,
        SystemTime::now(),
    )
    .map_err(text)?;
    for entry in fs::read_dir(data).map_err(text)? {
        let path = entry.map_err(text)?.path();
        if path.extension().is_some_and(|extension| extension == "txt") {
            fs::remove_file(path).map_err(text)?;
        }
    }

    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    pack(&mut archive, data, "data")?;
    pack(&mut archive, device, "device")?;
    pack(&mut archive, local, "local")?;
    let backup = format!("databases/{}", report.snapshot);
    add(
        &mut archive,
        &format!("backup/{backup}"),
        &target.join(&backup),
    )?;
    let files = archive.finish().map_err(text)?.into_inner();
    Ok((snapshot, files))
}

/// `value` as a `Snapshot` holds it, never let go of: whoever makes one ends right after.
fn kept(value: impl Display) -> &'static str {
    value.to_string().leak()
}

async fn serve_scene(data: &Path, device: &Path, local: &Path) -> Result<Snapshot, String> {
    be_server::ServerStore::open(data).map_err(text)?;
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(text)?;
    let url = format!("http://{}", listener.local_addr().map_err(text)?);
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(be_server::serve_with_config(
        listener,
        data.to_path_buf(),
        ServerConfig::OPEN,
        stopped,
    ));
    let written = write_scene(&url, data, device, local).await;
    let _ = stop.send(());
    match tokio::time::timeout(Duration::from_secs(10), server).await {
        Ok(ended) => ended.map_err(text)?.map_err(text)?,
        Err(_) => return Err("the server did not stop in 10 s".to_owned()),
    }
    written
}

async fn register(
    data: &Path,
    socket: &str,
    email: &str,
    name: &str,
    phrase: &RecoveryPhrase,
    organization: Option<Uuid>,
) -> Result<Peer<MemoryStore>, String> {
    Peer::connect(
        PeerConfig::new(
            socket,
            phrase.secret(),
            Credentials::Token(
                be_server::ServerStore::open(data)
                    .map_err(text)?
                    .register(email, name)
                    .await
                    .map_err(text)?
                    .1,
            ),
        )
        .organization(organization),
        MemoryStore::new(),
    )
    .await
    .map_err(text)
}

async fn reopen(
    socket: &str,
    peer: &Peer<MemoryStore>,
    organization: Uuid,
    chunker: ChunkerConfig,
) -> Result<Peer<MemoryStore>, String> {
    Peer::connect(
        PeerConfig::new(
            socket,
            peer.keys().identity().clone(),
            Credentials::Token(peer.token().to_owned()),
        )
        .organization(Some(organization))
        .chunker(chunker),
        MemoryStore::new(),
    )
    .await
    .map_err(text)
}

async fn text_block(peer: &Peer<MemoryStore>, parent: Uuid, body: &str) -> Result<Uuid, String> {
    let block = peer
        .create::<TextContent>(BlockParent::Block(parent))
        .await
        .map_err(text)?;
    peer.save(block, &TextBlock::of(body), None)
        .await
        .map_err(text)?
        .published()
        .ok_or("a save was rejected")?;
    Ok(block)
}

/// The scene's image.
pub(crate) fn picture() -> ImageContent {
    ImageContent::new(
        ImageHeader {
            source_name: scene::PICTURE.to_owned(),
            media_type: "image/png".to_owned(),
            width: 640,
            height: 480,
            thumbhash: Some(scene::THUMBHASH.to_vec()),
            ..ImageHeader::default()
        },
        scene::payload(1),
    )
}

/// The scene's file.
pub(crate) fn file() -> FileContent {
    FileContent::new(
        FileHeader {
            source_name: scene::FILE.to_owned(),
            media_type: "application/zip".to_owned(),
            ..FileHeader::default()
        },
        scene::payload(2),
    )
}

pub(crate) async fn blob<T: BlockContent>(
    peer: &Peer<MemoryStore>,
    parent: Uuid,
    content: &T,
) -> Result<Uuid, String> {
    let block = peer
        .create::<T>(BlockParent::Block(parent))
        .await
        .map_err(text)?;
    peer.save(block, content, None)
        .await
        .map_err(text)?
        .published()
        .ok_or("a save was rejected")?;
    Ok(block)
}

pub(crate) async fn folder(
    peer: &Peer<impl ObjectStore>,
    parent: BlockParent,
    name: &str,
    content_type: Uuid,
    metadata: Option<BlockMetadata>,
) -> Result<Uuid, String> {
    Ok(peer
        .create_block(
            Uuid::new_v4(),
            content_type,
            parent,
            &metadata.unwrap_or_else(|| BlockMetadata::named(name)),
            false,
        )
        .await
        .map_err(text)?
        .id)
}

pub(crate) async fn fill(
    peer: &Peer<impl ObjectStore>,
    block: Uuid,
    children: &[Uuid],
) -> Result<(), String> {
    let mut content = FolderContent::default();
    for child in children {
        let add = content.root().add(*child);
        content.apply(&add);
    }
    peer.save(block, &content, None)
        .await
        .map_err(text)?
        .published()
        .ok_or("a save was rejected")?;
    Ok(())
}

async fn fill_workspace(
    peer: &Peer<MemoryStore>,
    block: Uuid,
    children: &[Uuid],
) -> Result<(), String> {
    let head = peer.summary(block).await.map_err(text)?.head;
    let mut content: WorkspaceContent = peer.open(block).await.map_err(text)?.unwrap_or_default();
    for child in children {
        let add = content.root().add(*child);
        content.apply(&add);
    }
    peer.save(block, &content, head)
        .await
        .map_err(text)?
        .published()
        .ok_or("a save was rejected")?;
    Ok(())
}

/// Makes the tables (`tables.rs`), one with a cell that links to `linked`, and the views of it, in a
/// folder of their own.
async fn write_tables(peer: &Peer<MemoryStore>, linked: Uuid) -> Result<Tables, String> {
    let (root, name) = (BlockParent::Root, tables::TABLES);
    let within = folder(peer, root, name, FolderContent::CONTENT_TYPE, None).await?;
    let people = blob(peer, within, &DatabaseContent::new(&tables::people())).await?;
    let tasks = peer
        .create::<DatabaseContent>(BlockParent::Block(within))
        .await
        .map_err(text)?;
    let page = text_block(peer, tasks, tables::PAGE).await?;
    let named = tables::Named {
        people,
        page,
        text: linked,
    };
    peer.save(tasks, &tables::saved_tasks(named), None)
        .await
        .map_err(text)?
        .published()
        .ok_or("a save was rejected")?;
    let mut views = [Uuid::nil(); 4];
    for (view, kind) in views.iter_mut().zip(tables::VIEWS) {
        let content = DatabaseViewContent::new(&tables::view(kind, tasks, named));
        *view = blob(peer, within, &content).await?;
    }
    let children: Vec<Uuid> = [people, tasks].into_iter().chain(views).collect();
    fill(peer, within, &children).await?;
    Ok(Tables {
        folder: kept(within),
        people: kept(people),
        tasks: kept(tasks),
        page: kept(page),
        views: views.map(kept),
    })
}

/// Leaves in `device` what a device of `owner`'s keeps that wrote a note in `team` and, once it had no
/// connection, wrote more in it, named it, moved it into `notes`, said something in its log and made
/// another note: the two notes.
async fn write_device(
    socket: &str,
    owner: &Peer<MemoryStore>,
    device: &Path,
    team: Uuid,
    notes: Uuid,
) -> Result<(Uuid, Uuid), String> {
    let config = || -> Result<PeerConfig, String> {
        let refs = RefsDb::open(device.join(scene::DEVICE_REFS)).map_err(text)?;
        Ok(PeerConfig::new(
            socket,
            owner.keys().identity().clone(),
            Credentials::Token(owner.token().to_owned()),
        )
        .organization(Some(owner.organization()))
        .refs(refs))
    };
    let store = || FileStore::open(device.join(scene::DEVICE_OBJECTS)).map_err(text);
    let online = Peer::connect(config()?, store()?).await.map_err(text)?;
    for block in [team, notes] {
        online.summary(block).await.map_err(text)?;
    }
    let away = online
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .map_err(text)?;
    let mut content = TextBlock::of(scene::AWAY[0]);
    let head = online
        .save(away, &content, None)
        .await
        .map_err(text)?
        .published();
    online.write_waiting().map_err(text)?;
    drop(online);

    let offline = Peer::cached(config()?, owner.account(), store()?).map_err(text)?;
    let added = &scene::AWAY[1][scene::AWAY[0].len()..];
    let edit = TextBlock::insert(&content, CLIENT, scene::AWAY[0].len(), added.as_bytes())
        .ok_or("the text took no insert")?;
    content.apply(&edit);
    offline.save(away, &content, head).await.map_err(text)?;
    offline
        .keep_definition(away, |metadata| {
            metadata.insert(&NAME, &scene::AWAY_NAME.to_owned());
        })
        .await
        .map_err(text)?;
    offline
        .keep_move(away, BlockParent::Block(notes))
        .map_err(text)?;
    for said in scene::AWAY_LOG {
        offline
            .append(away, scene::DEVICE_APP, said.as_bytes(), Along::default())
            .await
            .map_err(text)?;
    }
    let new = offline
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .map_err(text)?;
    offline
        .keep_definition(new, |metadata| {
            metadata.insert(&NAME, &scene::AWAY_NEW_NAME.to_owned());
        })
        .await
        .map_err(text)?;
    offline
        .save(new, &TextBlock::of(scene::AWAY_NEW), None)
        .await
        .map_err(text)?;
    offline.write_waiting().map_err(text)?;
    Ok((away, new))
}

/// What a local account has in `kept`: all of it is there.
pub(crate) fn local_peer(
    kept: &Path,
    account: Uuid,
    organization: Uuid,
    phrase: &RecoveryPhrase,
) -> Result<Peer<FileStore>, String> {
    let refs = RefsDb::open(kept.join(scene::DEVICE_REFS)).map_err(text)?;
    let objects = FileStore::open(kept.join(scene::DEVICE_OBJECTS)).map_err(text)?;
    let config = PeerConfig::new("", phrase.secret(), Credentials::Header).refs(refs);
    Peer::local(config, account, organization, objects).map_err(text)
}

struct Local {
    account: Uuid,
    organization: Uuid,
    phrase: RecoveryPhrase,
    workspace: Uuid,
    folder: Uuid,
    note: Uuid,
}

/// Makes a local account in `kept`: a workspace with a folder in it, and a note saved twice, named,
/// moved from the one into the other, and with entries in its log.
async fn write_local(kept: &Path) -> Result<Local, String> {
    let (account, organization) = (Uuid::new_v4(), Uuid::new_v4());
    let phrase = RecoveryPhrase::generate();
    let peer = local_peer(kept, account, organization, &phrase)?;
    let (root, named) = (BlockParent::Root, scene::LOCAL);
    let workspace = folder(&peer, root, named, WorkspaceContent::CONTENT_TYPE, None).await?;
    let (within, named) = (BlockParent::Block(workspace), scene::LOCAL_FOLDER);
    let garden = folder(&peer, within, named, FolderContent::CONTENT_TYPE, None).await?;
    let note = peer.create::<TextContent>(within).await.map_err(text)?;
    let mut head = None;
    for saved in scene::LOCAL_NOTE {
        let saved = peer.save(note, &TextBlock::of(saved), head).await;
        head = saved.map_err(text)?.published();
    }
    peer.define(note, |metadata| {
        metadata.insert(&NAME, &scene::LOCAL_NAME.to_owned());
    })
    .await
    .map_err(text)?;
    fill(&peer, garden, &[note]).await?;
    fill(&peer, workspace, &[garden]).await?;
    peer.keep_move(note, BlockParent::Block(garden))
        .map_err(text)?;
    for said in scene::LOCAL_LOG {
        peer.append(note, scene::DEVICE_APP, said.as_bytes(), Along::default())
            .await
            .map_err(text)?;
    }
    peer.write_waiting().map_err(text)?;
    Ok(Local {
        account,
        organization,
        phrase,
        workspace,
        folder: garden,
        note,
    })
}

fn card(peer: &Peer<MemoryStore>, name: &str, email: &str) -> be_block_keys::ContactCard {
    be_block_client::contacts::card(peer.account(), peer.keys().identity(), name, email)
}

async fn invite(
    owner: &Peer<MemoryStore>,
    card: &be_block_keys::ContactCard,
) -> Result<be_block_keys::InviteCode, String> {
    be_block_client::contacts::invite(
        &owner.connection(),
        owner.keys().identity(),
        card,
        owner.organization(),
        &owner.keys().pins(),
        &owner
            .checked_organization()
            .await
            .map_err(text)?
            .ok_or("the organization has a log")?,
    )
    .await
    .map_err(text)
}

/// Has the owner invite `person` into the organization, and `person` accept.
async fn join(
    owner: &Peer<MemoryStore>,
    owner_card: &be_block_keys::ContactCard,
    person: &Peer<MemoryStore>,
    name: &str,
    email: &str,
) -> Result<(), String> {
    be_block_client::contacts::accept_link(
        &person.connection(),
        person.keys().identity(),
        &card(person, name, email),
        &invite(owner, owner_card).await?,
        be_block_client::contacts::Expected::Invitation,
        &Default::default(),
    )
    .await
    .map_err(text)?;
    owner.finish_links().await.map_err(text)?;
    owner.refresh_contacts().await.map_err(text)?;
    Ok(())
}

/// Makes an agent of the owner's whose keys `phrase` makes: its account and its token.
async fn make_agent(
    owner: &Peer<MemoryStore>,
    owner_card: &be_block_keys::ContactCard,
    name: &str,
    phrase: &RecoveryPhrase,
) -> Result<(Uuid, String), String> {
    let secret = phrase.secret();
    let account = Uuid::from_bytes(be_block_keys::agent_account(
        owner.account().into_bytes(),
        &secret.identity(),
    ));
    let card = be_block_keys::ContactCard {
        account: account.into_bytes(),
        public: secret.public(),
        signing: secret.signing(),
        display_name: name.into(),
        email: be_block_protocol::agent_email(account),
        rest: Default::default(),
    };
    let made = ask(
        be_block_protocol::write::<be_block_protocol::CreatedAgent, _>(
            &owner.connection(),
            Some(owner.organization()),
            be_block_protocol::Op::CreateAgent {
                account,
                name: name.into(),
                recovery: secret.public().0,
                signing: secret.signing().0,
                contact: be_block_client::contacts::OwnContact::new(owner_card.clone(), 0)
                    .seal(&secret),
                record: be_block_client::contacts::OwnContact::new(card, 0)
                    .seal(owner.keys().identity()),
                escrow: be_block_client::contacts::seal_pin(
                    &secret,
                    owner.organization(),
                    &owner.keys().pins(),
                ),
                bound_to: None,
                member: owner
                    .agent_record(account, secret.identity())
                    .await
                    .map_err(text)?,
            },
        ),
    )
    .await?;
    Ok((account, made.token.0))
}

async fn write_scene(
    url: &str,
    data: &Path,
    device: &Path,
    local: &Path,
) -> Result<Snapshot, String> {
    let socket = be_block_client::socket_url(url);
    let owner_phrase = RecoveryPhrase::generate();
    let owner = Peer::connect(
        PeerConfig {
            organization_name: scene::ORGANIZATION.into(),
            ..PeerConfig::new(
                &socket,
                owner_phrase.secret(),
                Credentials::Token(
                    be_server::ServerStore::open(data)
                        .map_err(text)?
                        .register(scene::OWNER_EMAIL, scene::OWNER_NAME)
                        .await
                        .map_err(text)?
                        .1,
                ),
            )
        },
        MemoryStore::new(),
    )
    .await
    .map_err(text)?;
    let organization = owner.organization();
    let owner_token = owner.token().to_owned();
    let organizations = ask(be_block_protocol::read::<
        Vec<be_block_protocol::Organization>,
        _,
    >(
        &owner.connection(),
        None,
        be_block_protocol::Query::Organizations,
    ))
    .await?;
    let personal = organizations
        .iter()
        .find(|listed| listed.kind == OrganizationKind::Personal)
        .ok_or("registering joined no personal organization")?
        .id;
    let owner_card = card(&owner, scene::OWNER_NAME, scene::OWNER_EMAIL);

    let editor_phrase = RecoveryPhrase::generate();
    let editor = register(
        data,
        &socket,
        scene::EDITOR_EMAIL,
        scene::EDITOR_NAME,
        &editor_phrase,
        Some(personal),
    )
    .await?;
    join(
        &owner,
        &owner_card,
        &editor,
        scene::EDITOR_NAME,
        scene::EDITOR_EMAIL,
    )
    .await?;
    // An invitation joins as an editor; the owner then makes the contact an administrator.
    owner
        .set_role(editor.account(), OrganizationRole::Administrator)
        .await
        .map_err(text)?;
    let editor = reopen(&socket, &editor, organization, ChunkerConfig::DEFAULT).await?;
    owner.tend().await.map_err(text)?;
    let editor_public = owner
        .verified_identity(editor.account())
        .ok_or("the invitation did not make the editor a contact")?;

    let former = register(
        data,
        &socket,
        scene::FORMER_EMAIL,
        scene::FORMER_NAME,
        &RecoveryPhrase::generate(),
        Some(personal),
    )
    .await?;
    join(
        &owner,
        &owner_card,
        &former,
        scene::FORMER_NAME,
        scene::FORMER_EMAIL,
    )
    .await?;
    owner.remove_member(former.account()).await.map_err(text)?;
    let invite_code = invite(&owner, &owner_card).await?;

    let agent_phrase = RecoveryPhrase::generate();
    let (agent, agent_token) =
        make_agent(&owner, &owner_card, scene::AGENT_NAME, &agent_phrase).await?;
    let left = make_agent(
        &owner,
        &owner_card,
        scene::LEFT_AGENT_NAME,
        &RecoveryPhrase::generate(),
    )
    .await?
    .0;
    owner.remove_member(left).await.map_err(text)?;
    owner.refresh_contacts().await.map_err(text)?;

    let mut mine = BlockMetadata::named(scene::MY_FILES);
    mine.insert(&MY_FILES, &true);
    let my_files = folder(
        &owner,
        BlockParent::Root,
        scene::MY_FILES,
        WorkspaceContent::CONTENT_TYPE,
        Some(mine),
    )
    .await?;
    let team = folder(
        &owner,
        BlockParent::Root,
        scene::TEAM,
        WorkspaceContent::CONTENT_TYPE,
        None,
    )
    .await?;
    let notes = folder(
        &owner,
        BlockParent::Block(my_files),
        scene::NOTES,
        FolderContent::CONTENT_TYPE,
        None,
    )
    .await?;
    let shopping = owner
        .create::<TextContent>(BlockParent::Block(notes))
        .await
        .map_err(text)?;
    let mut content = TextBlock::of(scene::SHOPPING[0]);
    // Bookmarked, as the server keeps only some of the others made within a minute.
    let mut head = owner
        .bookmark(shopping, &content, None, "")
        .await
        .map_err(text)?
        .published();
    for pair in scene::SHOPPING.windows(2) {
        let added = pair[1]
            .strip_prefix(pair[0])
            .ok_or("each list extends the last")?;
        let edit = TextBlock::insert(&content, CLIENT, pair[0].len(), added.as_bytes())
            .ok_or("the text took no insert")?;
        content.apply(&edit);
        head = owner
            .bookmark(shopping, &content, head, "")
            .await
            .map_err(text)?
            .published();
    }
    head.ok_or("a save was rejected")?;
    let said = scene::SHOPPING_LOG.as_bytes();
    owner
        .append(shopping, scene::DEVICE_APP, said, Along::default())
        .await
        .map_err(text)?;

    let program = owner
        .create::<TextContent>(BlockParent::Block(notes))
        .await
        .map_err(text)?;
    let mut content = TextBlock::of(scene::PROGRAM);
    content.apply(&TextBlock::set_language(TextLanguage::of("rs")));
    content.apply(&TextBlock::set_indentation(TextIndentation::Tabs));
    owner
        .save(program, &content, None)
        .await
        .map_err(text)?
        .published()
        .ok_or("a save was rejected")?;

    let archive = folder(
        &owner,
        BlockParent::Block(notes),
        scene::ARCHIVE,
        FolderContent::CONTENT_TYPE,
        None,
    )
    .await?;
    let chunked = reopen(&socket, &owner, organization, ChunkerConfig::SMALL).await?;
    let long = text_block(&chunked, archive, &scene::long_text()).await?;
    fill(&owner, archive, &[long]).await?;
    fill(&owner, notes, &[shopping, program, archive]).await?;
    fill_workspace(&owner, my_files, &[notes]).await?;

    let picture = blob(&chunked, team, &picture()).await?;
    let file = blob(&chunked, team, &file()).await?;
    owner
        .share(team, agent, Access::Edit, &agent_phrase.secret().identity())
        .await
        .map_err(text)?;
    let agent_peer = Peer::connect(
        PeerConfig::new(
            &socket,
            agent_phrase.secret(),
            Credentials::Token(agent_token.clone()),
        )
        .organization(Some(organization)),
        MemoryStore::new(),
    )
    .await
    .map_err(text)?;
    let agent_note = text_block(&agent_peer, team, scene::AGENT_NOTE).await?;
    drop(agent_peer);

    // The owner manages what is in this only as an administrator of the organization.
    let shelf = folder(
        &editor,
        BlockParent::Root,
        scene::SHELF,
        WorkspaceContent::CONTENT_TYPE,
        None,
    )
    .await?;
    fill_workspace(&editor, shelf, &[]).await?;
    let owner_public = editor
        .verified_identity(owner.account())
        .ok_or("the invitation did not make the owner a contact")?;
    editor
        .share(shelf, owner.account(), Access::Edit, &owner_public)
        .await
        .map_err(text)?;
    let prefixes = folder(
        &editor,
        BlockParent::Block(shelf),
        scene::PREFIXES,
        PREFIXES_TYPE,
        None,
    )
    .await?;
    // Which gets the owner the key.
    let held: Option<WorkspaceContent> = owner.open(shelf).await.map_err(text)?;
    held.ok_or("the owner reads nothing in the shelf")?;
    owner
        .open_inside(prefixes, Access::View)
        .await
        .map_err(text)?;

    owner
        .set_role(editor.account(), OrganizationRole::Editor)
        .await
        .map_err(text)?;
    owner.tend().await.map_err(text)?;

    let plan = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .map_err(text)?;
    let before = owner
        .bookmark(plan, &TextBlock::of(scene::PLAN[0]), None, "")
        .await
        .map_err(text)?
        .published()
        .ok_or("a save was rejected")?;
    fill_workspace(&owner, team, &[picture, file, plan]).await?;
    owner
        .share(team, editor.account(), Access::Edit, &editor_public)
        .await
        .map_err(text)?;
    owner
        .grant(team, editor.account(), Access::None)
        .await
        .map_err(text)?;
    owner.tend().await.map_err(text)?;
    owner
        .save(plan, &TextBlock::of(scene::PLAN[1]), Some(before))
        .await
        .map_err(text)?
        .published()
        .ok_or("a save after the rotation was rejected")?;
    let (away, away_new) = write_device(&socket, &owner, device, team, notes).await?;
    let local = write_local(local).await?;

    let owner_personal = reopen(&socket, &owner, personal, ChunkerConfig::DEFAULT).await?;
    let friend_phrase = RecoveryPhrase::generate();
    let friend = register(
        data,
        &socket,
        scene::FRIEND_EMAIL,
        scene::FRIEND_NAME,
        &friend_phrase,
        Some(personal),
    )
    .await?;
    let friend_token = friend.token().to_owned();
    let link = be_block_client::contacts::make_link(
        &owner_personal.connection(),
        owner_personal.keys().identity(),
        &owner_card,
    )
    .await
    .map_err(text)?;
    be_block_client::contacts::accept_link(
        &friend.connection(),
        friend.keys().identity(),
        &card(&friend, scene::FRIEND_NAME, scene::FRIEND_EMAIL),
        &link,
        be_block_client::contacts::Expected::Contact,
        &Default::default(),
    )
    .await
    .map_err(text)?;
    owner_personal.finish_links().await.map_err(text)?;
    owner_personal.refresh_contacts().await.map_err(text)?;
    let friend_public = owner_personal
        .verified_identity(friend.account())
        .ok_or("the link did not make the friend a contact")?;

    let mut mine = BlockMetadata::named(scene::MY_FILES);
    mine.insert(&MY_FILES, &true);
    let personal_files = folder(
        &owner_personal,
        BlockParent::Root,
        scene::MY_FILES,
        WorkspaceContent::CONTENT_TYPE,
        Some(mine),
    )
    .await?;
    let holiday = folder(
        &owner_personal,
        BlockParent::Block(personal_files),
        scene::HOLIDAY,
        FolderContent::CONTENT_TYPE,
        None,
    )
    .await?;
    let holiday_note = text_block(&owner_personal, holiday, scene::HOLIDAY_NOTE).await?;
    fill(&owner_personal, holiday, &[holiday_note]).await?;
    let recipes = text_block(&owner_personal, personal_files, scene::RECIPES).await?;
    fill_workspace(&owner_personal, personal_files, &[holiday, recipes]).await?;
    owner_personal
        .share(holiday, friend.account(), Access::Edit, &friend_public)
        .await
        .map_err(text)?;
    let friend_editing = reopen(&socket, &friend, personal, ChunkerConfig::DEFAULT).await?;
    // What it pays for is its account's own block.
    let before = storage(&friend).await?.held;
    let friend_note = text_block(&friend_editing, holiday, scene::FRIEND_NOTE).await?;
    let after = storage(&friend).await?.held;
    if after != before {
        return Err(format!(
            "the friend pays {} bytes for a note in the owner's folder",
            after - before
        ));
    }
    // The friend owns its note: the owner shares it by the log of the folder above.
    let held: Option<TextContent> = owner_personal.open(friend_note).await.map_err(text)?;
    held.ok_or("the owner reads nothing in the friend's note")?;
    owner_personal
        .share(friend_note, editor.account(), Access::View, &editor_public)
        .await
        .map_err(text)?;
    let party = text_block(&owner_personal, personal_files, scene::PARTY).await?;
    let code = owner_personal
        .make_share_link(party, Access::View, Admits::Members)
        .await
        .map_err(text)?;
    be_block_client::share_links::open_share_link(
        &friend.connection(),
        friend.keys().identity(),
        friend.account(),
        &code,
        None,
    )
    .await
    .map_err(text)?;
    owner_personal
        .transfer(party, friend.account())
        .await
        .map_err(text)?;
    friend_editing.accept_ownership(party).await.map_err(text)?;
    drop(friend_editing);
    owner.ban(team, friend.account()).await.map_err(text)?;
    owner_personal
        .transfer(holiday_note, friend.account())
        .await
        .map_err(text)?;
    owner_personal
        .set_mute(holiday, NotifyMode::Mentions)
        .await
        .map_err(text)?;
    let share_code = owner_personal
        .make_share_link(recipes, Access::View, Admits::Members)
        .await
        .map_err(text)?;
    let link_code = be_block_client::contacts::make_link(
        &owner_personal.connection(),
        owner_personal.keys().identity(),
        &owner_card,
    )
    .await
    .map_err(text)?;

    let fresh = RecoveryPhrase::generate();
    be_block_client::contacts::set_recovery_key(
        &friend.connection(),
        friend.account(),
        Some(friend.keys().identity()),
        &fresh.secret(),
        &friend.contact_pins(),
    )
    .await
    .map_err(text)?
    .map_err(|_| "the friend's old phrase did not open what was sealed to it")?;

    let upload = ask(be_block_protocol::write::<
        Vec<Option<be_block_protocol::UploadUrl>>,
        _,
    >(
        &owner.connection(),
        Some(owner.organization()),
        be_block_protocol::Op::ReserveUploads(vec![be_block_protocol::ObjectLength {
            hash: be_lib_parts::Hash::of(scene::PENDING_UPLOAD),
            length: Some(scene::PENDING_UPLOAD.len() as u64),
        }]),
    ))
    .await?
    .pop()
    .flatten()
    .ok_or("the server answered no upload URL")?;
    let headers: Vec<(String, String)> = upload
        .headers
        .into_iter()
        .map(|header| (header.name, header.value))
        .collect();
    be_block_client::http::put(&upload.url, &headers, scene::PENDING_UPLOAD.to_vec(), None)
        .await
        .map_err(text)?;
    let (used_invite, _) =
        be_server::store::invite_codes::create(data, Some(1), None).map_err(text)?;
    let (unused_invite, _) =
        be_server::store::invite_codes::create(data, Some(1), None).map_err(text)?;
    let store = be_server::ServerStore::open(data).map_err(text)?;
    store
        .ask_and_enter_code(
            CodeRequest {
                purpose: CodePurpose::Register,
                email: scene::REGISTERED_EMAIL,
                account: None,
                display_name: scene::REGISTERED_NAME,
                invite: &used_invite,
                device_code: "",
                attempt: "",
                address: "127.0.0.1",
            },
            ServerConfig::OPEN,
        )
        .await
        .map_err(text)?;
    let tables = Box::pin(write_tables(&owner, shopping)).await?;
    let held = storage(&owner).await?;
    let size = |block: Uuid| {
        let owner = &owner;
        async move { owner.summary(block).await.map_err(text) }
    };
    let team_summary = size(team).await?;
    let usage = Usage {
        used_invite: kept(used_invite),
        unused_invite: kept(unused_invite),
        agent_note: kept(agent_note),
        friend_note: kept(friend_note),
        friend_held: storage(&friend).await?.held,
        owner_held: held.held,
        owner_pending: held.pending,
        my_files_tree_size: size(my_files).await?.tree_size,
        team_size: team_summary.size,
        team_tree_size: team_summary.tree_size,
    };

    Ok(Snapshot {
        name: "",
        backup_key: "",
        device_url: kept(socket),
        organization: kept(organization),
        personal: kept(personal),
        owner_token: kept(owner_token),
        owner_phrase: kept(owner_phrase),
        editor_phrase: kept(editor_phrase),
        friend_token: kept(friend_token),
        friend_phrase: kept(fresh),
        agent_token: kept(agent_token),
        agent_phrase: kept(agent_phrase),
        link_code: kept(link_code),
        invite_code: kept(invite_code),
        my_files: kept(my_files),
        team: kept(team),
        notes: kept(notes),
        shopping: kept(shopping),
        program: kept(program),
        archive: kept(archive),
        long: kept(long),
        picture: kept(picture),
        file: kept(file),
        plan: kept(plan),
        prefixes: kept(prefixes),
        away: kept(away),
        away_new: kept(away_new),
        local_account: kept(local.account),
        local_organization: kept(local.organization),
        local_phrase: kept(local.phrase),
        local_workspace: kept(local.workspace),
        local_folder: kept(local.folder),
        local_note: kept(local.note),
        personal_files: kept(personal_files),
        holiday: kept(holiday),
        holiday_note: kept(holiday_note),
        recipes: kept(recipes),
        party: kept(party),
        share_code: kept(share_code),
        tables: Some(tables),
        usage,
    })
}

async fn storage(peer: &Peer<MemoryStore>) -> Result<be_block_protocol::AccountStorage, String> {
    ask(be_block_protocol::read::<
        be_block_protocol::AccountStorage,
        _,
    >(
        &peer.connection(),
        None,
        be_block_protocol::Query::Storage,
    ))
    .await
}

async fn ask<T>(
    pending: impl Future<Output = Result<Result<T, be_block_protocol::Error>, be_wasm_ops::OpError>>,
) -> Result<T, String> {
    be_block_client::ask(pending).await.map_err(text)
}

fn settle(database: &Path) -> Result<(), String> {
    let connection = rusqlite::Connection::open(database).map_err(text)?;
    connection
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode = DELETE; VACUUM;")
        .map_err(text)?;
    drop(connection);
    for suffix in ["-wal", "-shm"] {
        let mut path = database.as_os_str().to_owned();
        path.push(suffix);
        let _ = fs::remove_file(PathBuf::from(path));
    }
    Ok(())
}

fn pack(
    archive: &mut zip::ZipWriter<Cursor<Vec<u8>>>,
    from: &Path,
    prefix: &str,
) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(from)
        .map_err(text)?
        .collect::<Result<_, _>>()
        .map_err(text)?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        if entry.file_type().map_err(text)?.is_dir() {
            pack(archive, &entry.path(), &name)?;
        } else {
            add(archive, &name, &entry.path())?;
        }
    }
    Ok(())
}

fn add(
    archive: &mut zip::ZipWriter<Cursor<Vec<u8>>>,
    name: &str,
    from: &Path,
) -> Result<(), String> {
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    archive.start_file(name, options).map_err(text)?;
    archive
        .write_all(&fs::read(from).map_err(text)?)
        .map_err(text)
}

pub(crate) fn text(error: impl Display) -> String {
    error.to_string()
}
