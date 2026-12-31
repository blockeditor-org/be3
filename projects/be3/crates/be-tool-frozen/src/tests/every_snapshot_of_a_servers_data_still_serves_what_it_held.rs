use std::sync::Arc;

use be_block_client::ask;
use be_block_client::{Connection, RefsDb, contacts, share_links};
use be_block_content::be_block_model::List;
use be_block_content::{Along, MY_FILES, NAME};
use be_block_graph::BlockParent;
use be_block_keys::{InviteCode, RecoveryPhrase};
use be_block_protocol::{KeyKind, Listing, OrganizationKind, OrganizationRole, server};
use be_block_store::FileStore;
use be_server::backup::{self, BackupKey, Directory};
use be_server::store::codes::{CodePurpose, CodeRequest};
use be_tool_cli::session;
use be_type_database::{Database, DatabaseContent, DatabaseViewContent};
use be_type_image::ImageContent;
use be_type_text::{TextBlock, TextContent, TextIndentation, TextLanguage};
use be_type_workspace::{FileContent, FolderContent, WorkspaceContent};

use super::*;
use crate::snapshots::Tables;
use crate::tables;

#[tokio::test(flavor = "multi_thread")]
async fn every_snapshot_of_a_servers_data_still_serves_what_it_held() {
    for (snapshot, files) in SNAPSHOTS {
        // Too large for a test's stack.
        Box::pin(check(snapshot, files)).await;
    }
}

fn socket(server: &Running) -> String {
    be_block_client::socket_url(&server.url)
}

async fn portal_http(
    server: &Running,
    method: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let address = server.url.trim_start_matches("http://");
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    stream.write_all(format!("{method} {path} HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nCookie: be3-account={cookie}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await.unwrap();
    String::from_utf8(bytes).unwrap()
}
fn csrf(page: &str) -> &str {
    page.split("\"csrf\":\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
}
async fn sign_in(server: &Running, email: &str) -> (Arc<Connection>, String) {
    let Ok(be_block_protocol::DeviceLoginAnswer::Begun(be_block_protocol::BrowserLogin {
        code,
        secret,
        ..
    })) = be_block_client::call_once(&server.url, None, |peer| {
        server::client::device_login(peer, be_block_protocol::DeviceLoginStep::Begin)
    })
    .await
    else {
        panic!("browser sign-in does not start")
    };
    let store = be_server::ServerStore::open(&server.directory).unwrap();
    let entered = store
        .ask_and_enter_code(request(CodePurpose::SignIn, email, "", ""), config())
        .await
        .unwrap_or_else(|error| panic!("{email} no longer signs in by code: {error}"));
    let cookie = entered.session.unwrap();
    let cookie = cookie.as_str();
    let page = portal_http(server, "GET", &format!("/auth?code={code}"), cookie, "").await;
    let approved = portal_http(
        server,
        "POST",
        "/auth/approve",
        cookie,
        &format!("csrf={}&code={code}", csrf(&page)),
    )
    .await;
    assert!(approved.starts_with("HTTP/1.1 303"), "{approved}");
    let Ok(be_block_protocol::DeviceLoginAnswer::Polled(
        be_block_protocol::BrowserLoginState::Approved(be_block_protocol::Authenticated {
            token: be_block_protocol::Secret(token),
            ..
        }),
    )) = be_block_client::call_once(&server.url, None, |peer| {
        server::client::device_login(
            peer,
            be_block_protocol::DeviceLoginStep::Poll { code, secret },
        )
    })
    .await
    else {
        panic!("{email}'s browser sign-in was not approved")
    };
    let (connection, _) = Connection::connect(
        &socket(server),
        &be_block_client::Clock::real(),
        &Credentials::Token(token.clone()),
    )
    .await
    .expect("the token signs in");
    (connection, token)
}

async fn storage(connection: &Arc<Connection>) -> be_block_protocol::AccountStorage {
    ask(be_block_protocol::read::<
        be_block_protocol::AccountStorage,
        _,
    >(connection, None, be_block_protocol::Query::Storage))
    .await
    .unwrap()
}

/// A code request from the test's browser.
fn request<'a>(
    purpose: CodePurpose,
    email: &'a str,
    name: &'a str,
    invite: &'a str,
) -> CodeRequest<'a> {
    CodeRequest {
        purpose,
        email,
        account: None,
        display_name: name,
        invite,
        device_code: "",
        attempt: "",
        address: "192.0.2.7",
    }
}

async fn peer(
    server: &Running,
    phrase: &str,
    token: &str,
    organization: Uuid,
) -> Peer<MemoryStore> {
    Peer::connect(
        PeerConfig::new(
            socket(server),
            RecoveryPhrase::parse(phrase).unwrap().secret(),
            Credentials::Token(token.into()),
        )
        .organization(Some(organization)),
        MemoryStore::new(),
    )
    .await
    .unwrap()
}

async fn register(server: &Running, email: &str, organization: Uuid) -> Peer<MemoryStore> {
    Peer::connect(
        PeerConfig::new(
            socket(server),
            RecoveryPhrase::generate().secret(),
            Credentials::Token(server.register(email, email).await),
        )
        .organization(Some(organization)),
        MemoryStore::new(),
    )
    .await
    .unwrap()
}

async fn text<S: be_block_store::ObjectStore>(peer: &Peer<S>, block: &str) -> String {
    let content: TextContent = peer.open(id(block)).await.unwrap().unwrap();
    TextBlock::text(&content)
}

pub(super) async fn check(snapshot: &Snapshot, files: &[u8]) {
    let unpacked = unpack(snapshot, files);
    // One after the other, as both are too large for a test's stack at once.
    Box::pin(check_served(snapshot, &unpacked)).await;
    Box::pin(check_local(snapshot, &unpacked)).await;
}

/// The tables, which take an edit too.
async fn check_tables(snapshot: &Snapshot, held: &Tables, owner: &Peer<MemoryStore>) {
    let name = snapshot.name;
    let (people, tasks) = (id(held.people), id(held.tasks));
    let named = tables::Named {
        people,
        page: id(held.page),
        text: id(snapshot.shopping),
    };
    let folder: FolderContent = owner.open(id(held.folder)).await.unwrap().unwrap();
    let views = held.views.map(id);
    let children: Vec<Uuid> = [people, tasks].into_iter().chain(views).collect();
    assert_eq!(folder.root().blocks(), children);

    let content: DatabaseContent = owner.open(people).await.unwrap().unwrap();
    assert_eq!(content.root(), tables::people(), "{name}");
    let content: DatabaseContent = owner.open(tasks).await.unwrap().unwrap();
    assert_eq!(content.root(), tables::tasks(named), "{name}");
    assert_eq!(text(owner, held.page).await, tables::PAGE);
    for (view, kind) in views.into_iter().zip(tables::VIEWS) {
        let content: DatabaseViewContent = owner.open(view).await.unwrap().unwrap();
        assert_eq!(content.root(), tables::view(kind, tasks, named), "{name}");
    }

    let head = owner.summary(tasks).await.unwrap().head;
    let mut edited = content;
    let first = edited.root().rows[0].id;
    edited.apply(&Database::remove_row(first));
    let saved = owner.save(tasks, &edited, head).await.unwrap();
    assert!(saved.published().is_some());
    let content: DatabaseContent = owner.open(tasks).await.unwrap().unwrap();
    let mut left = tables::tasks(named);
    left.rows = List::with_ids((left.rows.iter().skip(1)).map(|row| (row.id, row.value.clone())));
    assert_eq!(content.root(), left, "{name}: a table takes no edit");
}

/// What the server held, its device and its backup.
async fn check_served(snapshot: &Snapshot, unpacked: &Unpacked) {
    let name = snapshot.name;
    check_records(name, &unpacked.data);
    let server = start(Some(unpacked.data.clone())).await;
    let organization = id(snapshot.organization);
    let personal = id(snapshot.personal);

    let (by_code, owner_token) = sign_in(&server, scene::OWNER_EMAIL).await;
    // Before a device of theirs starts, which writes in its account's own block.
    let owner_storage = storage(&by_code).await;
    assert_eq!(
        (owner_storage.held, owner_storage.pending),
        (snapshot.usage.owner_held, snapshot.usage.owner_pending),
        "{name}: the owner's usage is counted another way, which no format holds: unless that was meant, a kept row was misread"
    );
    let store = be_server::ServerStore::open(&server.directory).unwrap();
    assert!(
        store.resolve_token(snapshot.owner_token).await.is_ok(),
        "{name}: the owner's session was not kept"
    );
    assert!(
        store.resolve_token(snapshot.friend_token).await.is_ok(),
        "{name}: the friend's session was not kept"
    );
    let Ok(be_block_protocol::RecoveryKey { public, .. }) = ask(be_block_protocol::read::<
        be_block_protocol::RecoveryKey,
        _,
    >(
        &by_code,
        None,
        be_block_protocol::Query::RecoveryKey,
    ))
    .await
    else {
        panic!("{name}: the owner's recovery key was not sent");
    };
    assert_eq!(
        public,
        Some(
            RecoveryPhrase::parse(snapshot.owner_phrase)
                .unwrap()
                .secret()
                .public()
                .0
        ),
        "{name}: the owner's phrase no longer matches its recovery key"
    );
    let Ok(organizations) = ask(be_block_protocol::read::<
        Vec<be_block_protocol::Organization>,
        _,
    >(
        &by_code, None, be_block_protocol::Query::Organizations
    ))
    .await
    else {
        panic!("{name}: the owner's organizations were not listed");
    };
    let kinds: Vec<_> = organizations
        .iter()
        .map(|listed| (listed.id, listed.kind, listed.role))
        .collect();
    assert!(kinds.contains(&(
        organization,
        OrganizationKind::Company,
        OrganizationRole::Administrator
    )));
    assert!(kinds.contains(&(
        personal,
        OrganizationKind::Personal,
        OrganizationRole::Editor
    )));

    let owner = peer(&server, snapshot.owner_phrase, &owner_token, organization).await;
    check_storage(snapshot, &server, &store, &owner).await;
    let metadata = |block: &str| {
        let owner = &owner;
        let block = id(block);
        async move {
            owner
                .metadata(&owner.summary(block).await.unwrap())
                .unwrap()
        }
    };
    let my_files = metadata(snapshot.my_files).await;
    assert_eq!(my_files.get(&NAME).as_deref(), Some(scene::MY_FILES));
    assert_eq!(my_files.get(&MY_FILES), Some(true));
    assert_eq!(
        metadata(snapshot.team).await.get(&NAME).as_deref(),
        Some(scene::TEAM)
    );
    assert_eq!(
        metadata(snapshot.notes).await.get(&NAME).as_deref(),
        Some(scene::NOTES)
    );
    assert_eq!(
        metadata(snapshot.archive).await.get(&NAME).as_deref(),
        Some(scene::ARCHIVE)
    );
    let mine: WorkspaceContent = owner.open(id(snapshot.my_files)).await.unwrap().unwrap();
    assert_eq!(mine.root().blocks(), [id(snapshot.notes)]);
    let notes: FolderContent = owner.open(id(snapshot.notes)).await.unwrap().unwrap();
    assert_eq!(
        notes.root().blocks(),
        [snapshot.shopping, snapshot.program, snapshot.archive].map(id)
    );
    let team: WorkspaceContent = owner.open(id(snapshot.team)).await.unwrap().unwrap();
    assert_eq!(
        team.root().blocks(),
        [snapshot.picture, snapshot.file, snapshot.plan].map(id)
    );

    let shopping: TextContent = owner.open(id(snapshot.shopping)).await.unwrap().unwrap();
    assert_eq!(TextBlock::text(&shopping), scene::SHOPPING[2]);
    let history = owner.history(id(snapshot.shopping)).await.unwrap();
    assert_eq!(history.len(), 3);
    assert!(history[0].pinned);
    assert_eq!(history[0].parents, [history[1].commit]);
    let first: TextContent = owner
        .open_commit(id(snapshot.shopping), history[2].commit)
        .await
        .unwrap();
    assert_eq!(TextBlock::text(&first), scene::SHOPPING[0]);

    let log = owner.read_log(id(snapshot.shopping), 0, 10).await.unwrap();
    let said: Vec<_> = log.entries.iter().map(|entry| entry.bytes()).collect();
    assert_eq!(said, [Some(scene::SHOPPING_LOG.as_bytes())], "{name}");

    let program: TextContent = owner.open(id(snapshot.program)).await.unwrap().unwrap();
    assert_eq!(TextBlock::text(&program), scene::PROGRAM);
    assert_eq!(program.root().language, TextLanguage::of("rs"));
    assert_eq!(program.root().indentation, Some(TextIndentation::Tabs));

    if let Some(tables) = &snapshot.tables {
        Box::pin(check_tables(snapshot, tables, &owner)).await;
    }

    let archive: FolderContent = owner.open(id(snapshot.archive)).await.unwrap().unwrap();
    assert_eq!(archive.root().blocks(), [id(snapshot.long)]);
    assert_eq!(text(&owner, snapshot.long).await, scene::long_text());
    let long = owner.manifest(id(snapshot.long)).await.unwrap().unwrap();
    assert!(owner.objects_of(&long).await.unwrap().len() > 1);

    let picture: ImageContent = owner.open(id(snapshot.picture)).await.unwrap().unwrap();
    assert_eq!(picture, crate::freeze::picture());
    let file: FileContent = owner.open(id(snapshot.file)).await.unwrap().unwrap();
    assert_eq!(file, crate::freeze::file());

    assert_eq!(text(&owner, snapshot.plan).await, scene::PLAN[1]);
    let plan_history = owner.history(id(snapshot.plan)).await.unwrap();
    assert_eq!(plan_history.len(), 2);
    let before: TextContent = owner
        .open_commit(id(snapshot.plan), plan_history[1].commit)
        .await
        .unwrap();
    assert_eq!(
        TextBlock::text(&before),
        scene::PLAN[0],
        "{name}: what was written before the rotation no longer opens"
    );
    assert_eq!(
        owner
            .keys()
            .keys_of(id(snapshot.team), KeyKind::Scope)
            .len(),
        // The first, one since the administrator's demotion and one since the revoked grant.
        3,
        "{name}: the team's scope key lost an epoch"
    );
    assert!(owner.keys().keys_of(id(snapshot.plan), KeyKind::Data).len() >= 2);

    let work = owner.key_work().await.unwrap();
    assert_eq!(work.escrows.len(), 2, "{name}: the escrow chain changed");
    let latest = work
        .escrows
        .iter()
        .max_by_key(|escrow| escrow.epoch)
        .cloned();
    assert_eq!(owner.keys().escrow(), latest);
    assert_eq!(owner.keys().escrow_warning(), None);

    let contacts = owner.refresh_contacts().await.unwrap();
    let friend_public = RecoveryPhrase::parse(snapshot.friend_phrase)
        .unwrap()
        .secret()
        .public();
    let friend = contacts
        .iter()
        .find(|contact| contact.email == scene::FRIEND_EMAIL)
        .expect("the friend is still a contact");
    assert_eq!(
        friend.public(),
        Some(friend_public),
        "{name}: the friend's change of phrase was not followed"
    );
    for email in [scene::EDITOR_EMAIL, scene::FRIEND_EMAIL] {
        assert!(
            contacts
                .iter()
                .any(|contact| contact.email == email && contact.record.is_some()),
            "{name}: {email} is no longer a verified contact"
        );
    }
    assert!(
        contacts
            .iter()
            .any(|contact| contact.display_name == scene::AGENT_NAME && contact.record.is_some())
    );

    let agent = session::connect(&session::Settings {
        server: server.url.clone(),
        organization: Some(organization),
        token: snapshot.agent_token.into(),
        phrase: snapshot.agent_phrase.into(),
        authorization: None,
        cache: unpacked.root.join("cache"),
        boat_id: None,
    })
    .await
    .unwrap();
    assert_eq!(agent.keys().escrow(), latest);
    assert_eq!(text(&agent, snapshot.plan).await, scene::PLAN[1]);
    assert!(
        !agent
            .summary(id(snapshot.shopping))
            .await
            .is_ok_and(|summary| summary.access.can_view())
    );

    let (_, editor_token) = sign_in(&server, scene::EDITOR_EMAIL).await;
    let editor = peer(&server, snapshot.editor_phrase, &editor_token, organization).await;
    assert_eq!(editor.role(), OrganizationRole::Editor);
    assert!(
        editor.summary(id(snapshot.plan)).await.is_err(),
        "{name}: the editor taken off the team still sees it"
    );
    assert_eq!(editor.keys().escrow(), latest);

    let (by_code, friend_token) = sign_in(&server, scene::FRIEND_EMAIL).await;
    assert_eq!(
        storage(&by_code).await.held,
        snapshot.usage.friend_held,
        "{name}: the friend is charged for a block in the owner's tree"
    );
    let friend = peer(&server, snapshot.friend_phrase, &friend_token, personal).await;
    assert_eq!(
        text(&friend, snapshot.holiday_note).await,
        scene::HOLIDAY_NOTE
    );
    assert!(friend.summary(id(snapshot.recipes)).await.is_err());
    let offered: Vec<Uuid> = (friend.owner_offers().await.unwrap().iter())
        .map(|offer| offer.block)
        .collect();
    assert_eq!(offered, [id(snapshot.holiday_note)], "{name}");
    let owner_personal = peer(&server, snapshot.owner_phrase, &owner_token, personal).await;
    assert_eq!(
        text(&owner_personal, snapshot.usage.friend_note).await,
        scene::FRIEND_NOTE
    );
    let muted = be_block_protocol::BlockMute {
        block: id(snapshot.holiday),
        mode: be_block_protocol::NotifyMode::Mentions,
    };
    assert_eq!(owner_personal.mutes().await.unwrap(), [muted], "{name}");
    let holiday = owner_personal.summary(id(snapshot.holiday)).await.unwrap();
    let holiday_note = owner_personal
        .summary(id(snapshot.holiday_note))
        .await
        .unwrap();
    let friend_note = owner_personal
        .summary(id(snapshot.usage.friend_note))
        .await
        .unwrap();
    assert!(friend_note.size > 0);
    assert_eq!(
        holiday.tree_size,
        holiday.size + holiday_note.tree_size + friend_note.tree_size,
        "{name}: what the friend made in the owner's folder is not in its tree"
    );
    assert_eq!(
        text(&owner_personal, snapshot.holiday_note).await,
        scene::HOLIDAY_NOTE
    );
    assert_eq!(
        text(&owner_personal, snapshot.recipes).await,
        scene::RECIPES
    );
    let personal_files: WorkspaceContent = owner_personal
        .open(id(snapshot.personal_files))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        personal_files.root().blocks(),
        [snapshot.holiday, snapshot.recipes].map(id)
    );

    let taker = register(&server, "taker@example.com", personal).await;
    let code = InviteCode::parse(snapshot.link_code).unwrap();
    let me = contacts::card(
        taker.account(),
        taker.keys().identity(),
        "Taker",
        "taker@example.com",
    );
    let (_, card) = contacts::accept_link(
        &taker.connection(),
        taker.keys().identity(),
        &me,
        &code,
        be_block_client::contacts::Expected::Contact,
        &Default::default(),
    )
    .await
    .unwrap_or_else(|error| panic!("{name}: the pending link no longer opens: {error}"));
    assert_eq!(card.email, scene::OWNER_EMAIL);

    let code = InviteCode::parse(snapshot.share_code).unwrap();
    share_links::open_share_link(
        &taker.connection(),
        taker.keys().identity(),
        taker.account(),
        &code,
        None,
    )
    .await
    .unwrap_or_else(|error| panic!("{name}: the share link no longer opens: {error}"));
    assert_eq!(text(&taker, snapshot.recipes).await, scene::RECIPES);

    let invited = register(&server, scene::INVITED_EMAIL, personal).await;
    let me = contacts::card(
        invited.account(),
        invited.keys().identity(),
        "Invited",
        scene::INVITED_EMAIL,
    );
    let code = InviteCode::parse(snapshot.invite_code).unwrap();
    let (link, _) = contacts::accept_link(
        &invited.connection(),
        invited.keys().identity(),
        &me,
        &code,
        be_block_client::contacts::Expected::Invitation,
        &Default::default(),
    )
    .await
    .unwrap_or_else(|error| panic!("{name}: the invitation no longer opens: {error}"));
    assert!(
        matches!(&link.kind, be_block_protocol::LinkKind::Invitation(invitation)
            if invitation.organization == organization),
        "{name}: {link:?}"
    );
    let invited = Peer::connect(
        PeerConfig::new(
            socket(&server),
            invited.keys().identity().clone(),
            Credentials::Token(invited.token().to_owned()),
        )
        .organization(Some(organization)),
        MemoryStore::new(),
    )
    .await
    .unwrap();
    assert_eq!(
        invited.keys().escrow(),
        latest,
        "{name}: the escrow key the invitation pinned no longer leads to the newest"
    );

    let mut edited = shopping.clone();
    let end = scene::SHOPPING[2].len();
    edited.apply(&TextBlock::insert(&shopping, 7, end, b"- bread\n").unwrap());
    assert!(
        owner
            .save(id(snapshot.shopping), &edited, Some(history[0].commit))
            .await
            .unwrap()
            .published()
            .is_some()
    );
    assert_eq!(
        text(&owner, snapshot.shopping).await,
        format!("{}- bread\n", scene::SHOPPING[2])
    );
    check_logs(snapshot, &owner, &owner_personal).await;
    assert_eq!(text(&friend, snapshot.party).await, scene::PARTY);
    check_device(snapshot, unpacked, &server, &owner).await;
    drop((owner, owner_personal, friend, editor, agent, taker, invited));
    server.stop().await;

    let restored = unpacked.root.join("restored");
    let report = backup::restore(
        &Directory(unpacked.backup.clone()),
        &BackupKey::from_hex(snapshot.backup_key).unwrap(),
        &restored,
        None,
        None,
    )
    .unwrap_or_else(|error| panic!("{name}: the backup no longer restores: {error}"));
    assert!(report.objects > 0);
    assert!(backup::verify(&restored, None).unwrap().missing.is_empty());
    let server = start(Some(restored)).await;
    let (_, owner_token) = sign_in(&server, scene::OWNER_EMAIL).await;
    let owner = peer(&server, snapshot.owner_phrase, &owner_token, organization).await;
    assert_eq!(text(&owner, snapshot.shopping).await, scene::SHOPPING[2]);
    assert_eq!(text(&owner, snapshot.plan).await, scene::PLAN[1]);
    drop(owner);
    server.stop().await;
}

/// That the access logs the server kept hold one record of each kind, and one whose signer's right
/// comes from each place it can: a record signed once has to check in every later build, which
/// `check_logs` is of, so none is to be missing here.
fn check_records(name: &str, data: &Path) {
    use be_block_keys::{Authority, Level, Record};
    let database = rusqlite::Connection::open(data.join("metadata.sqlite")).unwrap();
    let mut statement = database
        .prepare("SELECT entry FROM access_log UNION ALL SELECT entry FROM organization_log")
        .unwrap();
    let entries = statement
        .query_map([], |row| row.get::<_, Vec<u8>>(0))
        .unwrap();
    let mut held = std::collections::BTreeSet::new();
    for entry in entries {
        let entry = be_block_keys::Entry::decode(&entry.unwrap())
            .unwrap_or_else(|_| panic!("{name}: an entry of an access log no longer reads"));
        held.insert(match &entry.record {
            Record::Root(_) => "root",
            Record::Grant(grant) if grant.level == Level::None => "revocation",
            Record::Grant(_) => "grant",
            Record::Opening(_) => "opening",
            Record::ShareLink(_) => "share link",
            Record::Opened(_) => "opened share link",
            Record::Ban(_) => "ban",
            Record::Parent(_) => "parent",
            Record::Owner(owner) if owner.account == entry.signer => "owner",
            Record::Owner(_) => "offer",
            Record::Retirement(_) => "retirement",
            Record::Invitation(_) => "invitation",
            Record::Administrator(made) if made.administrator => "administrator",
            Record::Administrator(_) => "demotion",
            Record::Member(member) if member.member && member.agent => "agent",
            Record::Member(member) if member.agent => "agent signed out",
            Record::Member(member) if member.member => "member",
            Record::Member(_) => "member signed out",
        });
        held.extend(entry.record.authority().map(|authority| match authority {
            Authority::Log => "by the log",
            Authority::Inherited(_) => "by a block above",
            Authority::Organization(_) => "by the organization",
        }));
    }
    let all = [
        "administrator",
        "agent",
        "agent signed out",
        "ban",
        "by a block above",
        "by the log",
        "by the organization",
        "demotion",
        "grant",
        "invitation",
        "member",
        "member signed out",
        "offer",
        "opened share link",
        "opening",
        "owner",
        "parent",
        "retirement",
        "revocation",
        "root",
        "share link",
    ];
    assert!(held.iter().eq(all.iter()), "{name}: {held:?}");
}

/// That every log this device sees still checks from its root, and says what the scene made of it.
async fn check_logs(snapshot: &Snapshot, owner: &Peer<MemoryStore>, personal: &Peer<MemoryStore>) {
    let name = snapshot.name;
    let checked =
        async |peer: &Peer<MemoryStore>, block: &str| match peer.checked_access(id(block)).await {
            Ok((_, checked)) => checked,
            Err(error) => panic!("{name}: the access log of {block} is refused: {error}"),
        };
    owner
        .checked_organization()
        .await
        .unwrap_or_else(|error| panic!("{name}: the organization's log is refused: {error}"));
    for block in [snapshot.shopping, snapshot.plan, snapshot.usage.agent_note] {
        checked(owner, block).await;
    }
    let prefixes = checked(owner, snapshot.prefixes).await;
    assert_eq!(prefixes.open_inside, be_block_keys::Level::View, "{name}");
    let team = checked(owner, snapshot.team).await;
    assert_eq!(team.banned.len(), 1, "{name}");
    let party = checked(personal, snapshot.party).await;
    assert!(party.owner.is_some() && party.owner != Some(owner.account().into_bytes()));
    let offered = checked(personal, snapshot.holiday_note).await;
    assert_eq!(
        offered.offered.map(|(account, _)| account),
        party.owner,
        "{name}"
    );
    for block in [
        snapshot.recipes,
        snapshot.holiday,
        snapshot.usage.friend_note,
    ] {
        checked(personal, block).await;
    }
}

/// What a device of the owner's held as it lost its connection: it reads all of it with none, and
/// sends what waited once it has one again.
async fn check_device(
    snapshot: &Snapshot,
    unpacked: &Unpacked,
    server: &Running,
    owner: &Peer<MemoryStore>,
) {
    let name = snapshot.name;
    let kept = unpacked.root.join("device");
    let device = Peer::cached(
        PeerConfig::new(
            snapshot.device_url,
            owner.keys().identity().clone(),
            Credentials::Token(owner.token().to_owned()),
        )
        .organization(Some(owner.organization()))
        .refs(RefsDb::open(kept.join(scene::DEVICE_REFS)).unwrap()),
        owner.account(),
        FileStore::open(kept.join(scene::DEVICE_OBJECTS)).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{name}: what a device kept no longer opens: {error}"));
    let away = id(snapshot.away);
    let waiting = device.outbox_front(usize::MAX);
    let new = id(snapshot.away_new);
    assert_eq!(
        waiting,
        [
            ("publish", away),
            ("publish", away),
            ("move", away),
            ("append", away),
            ("append", away),
            ("create", new),
            ("define", new),
            ("publish", new),
        ],
        "{name}"
    );
    assert_eq!(text(&device, snapshot.away).await, scene::AWAY[1]);
    assert_eq!(text(&device, snapshot.away_new).await, scene::AWAY_NEW);
    assert_eq!(text(owner, snapshot.away).await, scene::AWAY[0]);

    let (connection, signed_in) = Connection::connect(
        &socket(server),
        &be_block_client::Clock::real(),
        &Credentials::Token(owner.token().to_owned()),
    )
    .await
    .unwrap();
    device.attach(connection, signed_in.token.0).await.unwrap();
    let drained = device.drain(|_| false).await.unwrap();
    assert_eq!(
        device.pending(),
        Default::default(),
        "{name}: not all of what waited was sent: {drained:?}"
    );
    assert_eq!(text(owner, snapshot.away).await, scene::AWAY[1]);
    assert_eq!(text(owner, snapshot.away_new).await, scene::AWAY_NEW);
    let summary = owner.summary(away).await.unwrap();
    for (block, named) in [(away, scene::AWAY_NAME), (new, scene::AWAY_NEW_NAME)] {
        let metadata = owner.metadata(&owner.summary(block).await.unwrap());
        assert_eq!(metadata.unwrap().get(&NAME).as_deref(), Some(named));
    }
    assert_eq!(
        summary.parent.and_then(|parent| parent.block()),
        Some(id(snapshot.notes))
    );
    let log = owner.read_log(away, 0, 10).await.unwrap();
    let said: Vec<_> = log.entries.iter().map(|entry| entry.bytes()).collect();
    assert_eq!(said, scene::AWAY_LOG.map(|said| Some(said.as_bytes())));
}

/// What a local account had, which no server has: all of it opens, and more is written on it.
async fn check_local(snapshot: &Snapshot, unpacked: &Unpacked) {
    let name = snapshot.name;
    let kept = unpacked.root.join("local");
    let phrase = RecoveryPhrase::parse(snapshot.local_phrase).unwrap();
    let open = || {
        let (account, organization) = (snapshot.local_account, snapshot.local_organization);
        crate::freeze::local_peer(&kept, id(account), id(organization), &phrase)
            .unwrap_or_else(|error| panic!("{name}: a local account no longer opens: {error}"))
    };
    let (workspace, folder, note) = (
        id(snapshot.local_workspace),
        id(snapshot.local_folder),
        id(snapshot.local_note),
    );
    let peer = open();
    for (block, parent, named) in [
        (workspace, BlockParent::Root, scene::LOCAL),
        (folder, BlockParent::Block(workspace), scene::LOCAL_FOLDER),
        (note, BlockParent::Block(folder), scene::LOCAL_NAME),
    ] {
        assert_eq!(peer.unread(block), None, "{name}: {named}");
        let listed = peer.listing(Listing::Children(parent)).await.unwrap();
        assert_eq!(listed.lacks, None, "{name}: {named}");
        let ids: Vec<Uuid> = listed.blocks.iter().map(|summary| summary.id).collect();
        assert_eq!(ids, [block], "{name}: {named}");
        let metadata = peer.metadata(&listed.blocks[0]).unwrap();
        assert_eq!(metadata.get(&NAME).as_deref(), Some(named), "{name}");
    }
    let home: WorkspaceContent = peer.open(workspace).await.unwrap().unwrap();
    assert_eq!(home.root().blocks(), [folder], "{name}");
    let garden: FolderContent = peer.open(folder).await.unwrap().unwrap();
    assert_eq!(garden.root().blocks(), [note], "{name}");
    let [first, last] = scene::LOCAL_NOTE;
    assert_eq!(text(&peer, snapshot.local_note).await, last, "{name}");
    let history = peer.history(note).await.unwrap();
    let oldest = history.last().expect("it was saved").commit;
    let oldest: TextContent = peer.open_commit(note, oldest).await.unwrap();
    assert_eq!(TextBlock::text(&oldest), first, "{name}");

    let head = peer.newest_head(note).await.unwrap();
    let saved = peer.save(note, &TextBlock::of("Leeks\n"), head).await;
    assert!(saved.unwrap().published().is_some(), "{name}");
    peer.append(note, scene::DEVICE_APP, b"Dug", Along::default())
        .await
        .unwrap();
    peer.write_waiting().unwrap();
    drop(peer);
    let peer = open();
    assert_eq!(text(&peer, snapshot.local_note).await, "Leeks\n", "{name}");
    let log = peer.read_log(note, 0, 10).await.unwrap();
    let said: Vec<_> = log.entries.iter().map(|entry| entry.bytes()).collect();
    let [sown, watered] = scene::LOCAL_LOG.map(str::as_bytes);
    assert_eq!(said, [sown, watered, b"Dug"].map(Some), "{name}");
}

/// Storage accounting: block and subtree sizes, usage, an agent's charges, and
/// invite codes.
async fn check_storage(
    snapshot: &Snapshot,
    server: &Running,
    store: &be_server::ServerStore,
    owner: &Peer<MemoryStore>,
) {
    let name = snapshot.name;
    let summary = |block: &str| {
        let block = id(block);
        async move { owner.summary(block).await.unwrap() }
    };
    let (my_files, notes, shopping, program, archive, long) = (
        summary(snapshot.my_files).await,
        summary(snapshot.notes).await,
        summary(snapshot.shopping).await,
        summary(snapshot.program).await,
        summary(snapshot.archive).await,
        summary(snapshot.long).await,
    );
    for leaf in [&shopping, &program, &long] {
        assert!(leaf.size > 0, "{name}: a block's objects were not counted");
        assert_eq!(
            leaf.tree_size, leaf.size,
            "{name}: a leaf's tree is more than itself"
        );
    }
    assert_eq!(archive.tree_size, archive.size + long.tree_size, "{name}");
    assert_eq!(
        notes.tree_size,
        notes.size + shopping.tree_size + program.tree_size + archive.tree_size,
        "{name}: a folder's tree is not itself and its children's"
    );
    assert_eq!(
        my_files.tree_size,
        my_files.size + notes.tree_size,
        "{name}"
    );
    let held = storage(&owner.connection()).await;
    assert!(
        held.held >= long.size,
        "{name}: the owner is charged less than one of its blocks holds"
    );

    let usage = &snapshot.usage;
    assert!(
        usage.owner_pending >= scene::PENDING_UPLOAD.len() as u64,
        "{name}: the upload no block holds no longer counts"
    );
    assert_eq!(my_files.tree_size, usage.my_files_tree_size, "{name}");
    let team = summary(snapshot.team).await;
    assert_eq!(
        (team.size, team.tree_size),
        (usage.team_size, usage.team_tree_size),
        "{name}: the team's sizes are counted another way, which no format holds: unless that was meant, a kept row was misread"
    );
    assert_eq!(text(owner, usage.agent_note).await, scene::AGENT_NOTE);
    let (agent, _) = Connection::connect(
        &socket(server),
        &be_block_client::Clock::real(),
        &Credentials::Token(snapshot.agent_token.to_owned()),
    )
    .await
    .unwrap();
    let charged = storage(&agent).await;
    assert_eq!(
        (charged.held, charged.pending),
        (held.held, held.pending),
        "{name}: the agent is no longer charged to the account that created it"
    );

    let enter = |purpose, email: &'static str, invite: &'static str| async move {
        store
            .ask_and_enter_code(request(purpose, email, email, invite), config())
            .await
    };
    let register = |email, invite| enter(CodePurpose::Register, email, invite);
    assert!(
        register("again@example.com", usage.used_invite)
            .await
            .is_err(),
        "{name}: a used-up invite code registered another account"
    );
    register("unused@example.com", usage.unused_invite)
        .await
        .unwrap_or_else(|error| panic!("{name}: the unused invite code was refused: {error}"));
    assert!(
        register("third@example.com", usage.unused_invite)
            .await
            .is_err(),
        "{name}: an invite code registered more accounts than it allows"
    );
    assert!(
        enter(CodePurpose::SignIn, scene::REGISTERED_EMAIL, "")
            .await
            .is_ok(),
        "{name}: the account the used code made no longer signs in"
    );
}
