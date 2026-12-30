use super::*;
use crate::{fake_provider::Grant, keys, notifications, share_links, store};

/// `words` are what `write` puts in a column for each value, and what `read` takes them for.
fn hold<T: Copy + std::fmt::Debug + PartialEq>(
    words: &[(&str, T)],
    write: impl Fn(T) -> Option<&'static str>,
    read: impl Fn(&str) -> Option<T>,
) {
    for (word, value) in words {
        assert_eq!(write(*value), Some(*word));
        assert_eq!(read(word), Some(*value), "{word}");
    }
}

/// The different words `column` holds.
fn words_in(harness: &Harness, table: &str, column: &str) -> Vec<String> {
    let database = metadata_database(&harness.directory);
    let mut query = database
        .prepare(&format!(
            "SELECT DISTINCT {column} FROM {table} ORDER BY {column}"
        ))
        .unwrap();
    let words = query.query_map([], |row| row.get(0)).unwrap();
    words.collect::<Result<_, _>>().unwrap()
}

/// No type and no lock holds a word or number the server writes into a column by hand, and a
/// database already out there holds it: a new value gets a new word here, and the one of a value
/// never changes. What a sign-in under way holds (`CodePurpose`, `Intent`) lasts minutes.
#[tokio::test]
async fn the_words_in_the_servers_columns_never_change() {
    use be_block_graph::Access;
    use be_block_keys::Admits;
    use be_block_protocol::{Letter, LogKind, NotifyMode, OrganizationKind, PushService};
    use store::identity_changes::ChangeKind;

    hold(
        &[
            ("know_exists", Access::KnowExists),
            ("join", Access::Join),
            ("view", Access::View),
            ("edit", Access::Edit),
            ("manage", Access::Manage),
        ],
        store::encode_access,
        |word| store::decode_access(word).ok(),
    );
    assert_eq!(store::encode_access(Access::None), None);
    hold(
        &[
            ("administrator", OrganizationRole::Administrator),
            ("editor", OrganizationRole::Editor),
            ("guest", OrganizationRole::Guest),
        ],
        |role| Some(store::encode_role(role)),
        |word| store::decode_role(word).ok(),
    );
    hold(
        &[
            ("data", KeyKind::Data),
            ("scope", KeyKind::Scope),
            ("escrow", KeyKind::Escrow),
        ],
        |kind| Some(keys::encode_kind(kind)),
        |word| keys::decode_kind(word).ok(),
    );
    hold(
        &[
            ("block", LogKind::Block),
            ("organization", LogKind::Organization),
        ],
        |kind| Some(keys::log_kind_name(kind)),
        |word| keys::parse_log_kind(word).ok(),
    );
    hold(
        &[
            ("members", Admits::Members),
            ("anyone", Admits::Anyone),
            ("one", Admits::One),
        ],
        |admits| Some(share_links::encode_admits(admits)),
        |word| share_links::decode_admits(word).ok(),
    );
    hold(
        &[
            ("all", NotifyMode::All),
            ("mentions", NotifyMode::Mentions),
            ("off", NotifyMode::Off),
        ],
        |mode| Some(notifications::mute_name(mode)),
        |word| notifications::mute_of(word).ok(),
    );
    hold(
        &[
            ("web-push", PushService::WebPush),
            ("fcm", PushService::Fcm),
        ],
        |service| Some(notifications::service_name(service)),
        |word| notifications::service_of(word).ok(),
    );
    hold(
        &[
            ("added", ChangeKind::Added),
            ("removed", ChangeKind::Removed),
            ("email", ChangeKind::Email),
        ],
        |kind| Some(kind.stored()),
        |word| Some(ChangeKind::read(word)),
    );

    let id = Uuid::from_u128(7);
    let named = id.to_string();
    for (kind, block, parent) in [
        (0, None, BlockParent::Detached),
        (1, None, BlockParent::Root),
        (2, Some(named.clone()), BlockParent::Block(id)),
    ] {
        assert_eq!(store::encode_parent(parent), (kind, block.clone()));
        assert_eq!(store::decode_parent(kind, block).ok(), Some(parent));
    }
    for (word, by) in [
        (named.clone(), WrappedBy::Key(id)),
        (format!("account:{named}"), WrappedBy::Account(id)),
    ] {
        assert_eq!(keys::encode_wrapped_by(by), word);
        assert_eq!(keys::decode_wrapped_by(&word).ok(), Some(by));
    }

    // A letter's word only bounds and holds it, and the letter itself says its case.
    let words: std::collections::BTreeSet<&str> = <Letter as be_wasm_schema::Encode>::examples(0)
        .iter()
        .map(store::mailbox::kind)
        .collect();
    let expected = [
        "accepted",
        "contact",
        "key-change",
        "notice",
        "pinned",
        "removed",
    ];
    for word in expected {
        assert!(words.contains(word), "{word} is not among {words:?}");
    }

    // Those that are written out in the SQL alone.
    for (word, kind) in [
        ("company", OrganizationKind::Company),
        ("personal", OrganizationKind::Personal),
    ] {
        assert_eq!(store::decode_kind(word).ok(), Some(kind));
    }
    let (harness, provider) = with_provider(true).await;
    let mut member = harness.member("ada@example.com").await;
    member.organization("Company").await;
    let mut ada = Browser::default();
    ada.sign_in_by_code(&harness, "ada@example.com").await;
    let grant = Grant::new("ada-at-provider");
    ada.provider_sign_in(&harness, &provider, "test", "?intent=link", grant)
        .await;
    assert_eq!(words_in(&harness, "identities", "kind"), ["email", "oidc"]);
    let sessions = words_in(&harness, "sessions", "kind");
    assert_eq!(sessions, ["app", "browser"]);
    let organizations = words_in(&harness, "organizations", "kind");
    assert_eq!(organizations, ["company", "personal"]);

    let harness = Harness::start().await;
    harness.member("ada@example.com").await;
    let mut ada = Browser::at_localhost(&harness);
    ada.sign_in_by_code(&harness, "ada@example.com").await;
    ada.add_passkey(&harness).await;
    let identities = words_in(&harness, "identities", "kind");
    assert_eq!(identities, ["email", "passkey"]);
}
