use be_sdk_beui::be_block::{
    Allowance, LinkSharing, LostAccess, OfflinePolicy, OfflineSettings, OrganizationPolicies,
    Settings, SettingsContent, WhoMay,
};
use be_sdk_beui::be_block_content::be_block_model::Document;
use be_sdk_beui::be_block_content::{
    BlockContent, BlockMetadata, Edit, LiveEdit, Misread, Root, Setting,
};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    BlockParent, ContentExt, Editor, LayeredSettings, LiveExt, NewBlock, SettingsExt,
};
use uuid::Uuid;

use super::block::name_of;
use super::ui::workspaces;
use beui::Extent;

const ABOUT: &str = "Applies to every member. Only its administrators change it, and the server reads it to enforce sharing, workspaces, history and storage.";
const OFFLINE_ABOUT: &str = "Whether this device keeps a workspace's blocks so they open without a connection. When off, this device forgets them when the app closes, except edits that have not reached the server yet.";
const FIXED: &str = "Set by your organization";

/// What holds until a policy that may not read does: mostly the strictest there is
/// (be-block's organization.rs).
const STRICTEST: &str = "Until then it is as strict as it can be, and nothing is deleted.";
const NO_LIMIT: &str = "Until then there is no limit.";

/// What is said of a policy that is unset while something beside it does not read, as `misread`
/// says: it may be the one, so `until` holds.
fn unread_policy(misread: Misread, until: &str) -> String {
    let why = match misread {
        Misread::Newer => "May be set by a newer version. Update this device to see it.",
        Misread::Damaged => "This may be damaged. Choose it again.",
    };
    format!("{why} {until}")
}

const GIGABYTE: u64 = 1_000_000_000;

/// One row of a policy page: a select over the policy's own values, each named beside its
/// label, read from and written to the policy block of kind `R`.
struct Policy<R, V: 'static> {
    key: &'static str,
    label: &'static str,
    description: &'static str,
    until_read: &'static str,
    options: &'static [(V, &'static str)],
    get: fn(&R) -> V,
    set: fn(V) -> Edit,
}

/// The stored form of a choice whose default is held as no value.
fn unless_default<T: Default + PartialEq>(value: T) -> Option<T> {
    (value != T::default()).then_some(value)
}

const SHARING: Policy<OrganizationPolicies, Allowance> = Policy {
    key: "sharing",
    label: "Sharing outside the organization",
    description: "Blocks are shared only with members. Blocked also refuses links that carry access, since a link reaches whoever holds it.",
    until_read: STRICTEST,
    options: &[
        (Allowance::Allowed, "Allowed"),
        (Allowance::Blocked, "Blocked"),
    ],
    get: |policies| policies.outside_sharing.unwrap_or_default(),
    set: |value| OrganizationPolicies::set_outside_sharing(unless_default(value)),
};

const SHARE_LINKS: Policy<OrganizationPolicies, LinkSharing> = Policy {
    key: "share-links",
    label: "Who share links admit",
    description: "Anyone with a block's link may open it as its maker chose, within this. Anyone with an account joins as a guest, who sees only what links share; it needs sharing outside allowed. Narrowing this leaves grants already made.",
    until_read: STRICTEST,
    options: &[
        (LinkSharing::Members, "Members"),
        (LinkSharing::Anyone, "Anyone with an account"),
        (LinkSharing::Off, "No share links"),
    ],
    get: |policies| policies.link_sharing.unwrap_or_default(),
    set: |value| OrganizationPolicies::set_link_sharing(unless_default(value)),
};

const WORKSPACES: Policy<OrganizationPolicies, WhoMay> = Policy {
    key: "workspaces",
    label: "Who makes workspaces",
    description: "Each member still makes one workspace of their own: My files, where the app keeps what they make outside any workspace.",
    until_read: STRICTEST,
    options: &[
        (WhoMay::Everyone, "Every member"),
        (WhoMay::Administrators, "Administrators"),
    ],
    get: |policies| policies.workspace_creation.unwrap_or_default(),
    set: |value| OrganizationPolicies::set_workspace_creation(unless_default(value)),
};

const HISTORY: Policy<OrganizationPolicies, Option<u32>> = Policy {
    key: "history",
    label: "Keep every version for",
    description: "Nobody's pruning removes a version younger than this.",
    until_read: STRICTEST,
    options: &[
        (None, "As each block's history thins"),
        (Some(7), "7 days"),
        (Some(30), "30 days"),
        (Some(90), "90 days"),
        (Some(365), "A year"),
    ],
    get: |policies| policies.history_days,
    set: OrganizationPolicies::set_history_days,
};

const QUOTA: Policy<OrganizationPolicies, Option<u64>> = Policy {
    key: "quota",
    label: "Storage quota",
    description: "The bytes of encrypted objects the server keeps for this organization. Uploads past it are refused.",
    until_read: NO_LIMIT,
    options: &[
        (None, "No limit"),
        (Some(10 * GIGABYTE), "10 GB"),
        (Some(100 * GIGABYTE), "100 GB"),
        (Some(1_000 * GIGABYTE), "1 TB"),
    ],
    get: |policies| policies.storage_quota,
    set: OrganizationPolicies::set_storage_quota,
};

const OFFLINE: Policy<OfflineSettings, OfflinePolicy> = Policy {
    key: "offline",
    label: "Keeping workspaces offline",
    description: "Whether members' devices keep workspaces so they open without a connection.",
    until_read: STRICTEST,
    options: &[
        (OfflinePolicy::Allowed, "Each member chooses"),
        (OfflinePolicy::Required, "Required"),
        (OfflinePolicy::Blocked, "Blocked"),
    ],
    get: |offline| offline.policy.unwrap_or_default(),
    set: |value| OfflineSettings::set_policy(unless_default(value)),
};

const LOST_ACCESS: Policy<OfflineSettings, LostAccess> = Policy {
    key: "lost-access",
    label: "When a member loses access",
    description: "What their devices do with what they kept. Personal accounts never delete anything by themselves.",
    until_read: STRICTEST,
    options: &[
        (LostAccess::Keep, "Keep it"),
        (LostAccess::Delete, "Delete it"),
    ],
    get: |offline| offline.on_lost_access.unwrap_or_default(),
    set: |value| OfflineSettings::set_on_lost_access(unless_default(value)),
};

const GRACE: Policy<OfflineSettings, Option<u32>> = Policy {
    key: "grace",
    label: "Unsent edits wait for",
    description: "How long edits that could not reach the server wait before they are deleted.",
    until_read: STRICTEST,
    options: &[(Some(1), "1 day"), (None, "7 days"), (Some(30), "30 days")],
    get: |offline| offline.grace_days,
    set: OfflineSettings::set_grace_days,
};

fn policy_block(editor: Editor, settings: Uuid, kind: Uuid) -> Option<Uuid> {
    editor
        .content::<SettingsContent>(settings)
        .signal()
        .read(|content| content.root().policy(kind))
        .ok()
        .flatten()
}

fn write_policy<R>(editor: Editor, settings: Uuid, edit: Edit)
where
    R: Root + Default + 'static,
    Document<R>: BlockContent + LiveEdit<Op = Edit> + Clone + Default,
{
    let kind = R::CONTENT_TYPE;
    if let Some(block) = untrack(|| policy_block(editor, settings, kind)) {
        editor.content::<Document<R>>(block).signal().operate(edit);
        return;
    }
    let mut content = Document::<R>::default();
    content.apply(&edit);
    let block = editor.create_block(NewBlock {
        id: Uuid::now_v7(),
        metadata: BlockMetadata::default(),
        owner_only: false,
        ..NewBlock::written(kind, Some(content.written()), BlockParent::Block(settings))
    });
    editor
        .content::<SettingsContent>(settings)
        .signal()
        .operate(Settings::set_policy(kind, block));
}

#[component]
pub(super) fn OrganizationPage(editor: Editor) -> NodeId {
    let block = editor.block_id();
    let settings = create_memo(move || Some(block));
    let locked = create_memo(move || !editor.access(block).get().can_manage());
    view! {
        <Page>
            <Section grouped=true title="Sharing and workspaces" description={ABOUT}>
                <PolicyRow editor settings policy={&SHARING} locked />
                <PolicyRow editor settings policy={&SHARE_LINKS} locked />
                <PolicyRow editor settings policy={&WORKSPACES} locked />
            </Section>
            <Section grouped=true title="History and storage">
                <PolicyRow editor settings policy={&HISTORY} locked />
                <PolicyRow editor settings policy={&QUOTA} locked />
            </Section>
            <Section grouped=true title="Devices">
                <PolicyRow editor settings policy={&OFFLINE} locked />
                <PolicyRow editor settings policy={&LOST_ACCESS} locked />
                <PolicyRow editor settings policy={&GRACE} locked />
            </Section>
        </Page>
    }
}

/// One policy's row, given whether the page is locked.
#[component]
fn PolicyRow<R, V>(
    editor: Editor,
    settings: Memo<Option<Uuid>>,
    policy: &'static Policy<R, V>,
    locked: Memo<bool>,
) -> NodeId
where
    R: Root + Default + Clone + 'static,
    Document<R>: BlockContent + LiveEdit<Op = Edit> + Clone + Default,
    V: Copy + Default + PartialEq + 'static,
{
    let held = create_memo(move || {
        let settings = settings.get()?;
        let (held, misread) = policy_block(editor, settings, R::CONTENT_TYPE)
            .and_then(|block| {
                editor
                    .content::<Document<R>>(block)
                    .signal()
                    .read(|content| (content.root(), content.misread()))
                    .ok()
            })
            .unwrap_or_default();
        let value = (policy.get)(&held);
        Some((value, misread.filter(|_| value == V::default())))
    });
    let unread = create_memo(move || held.get().and_then(|(_, unread)| unread));
    let selected = create_memo(move || {
        // A value none of the options is shows as no choice, as one that may not read does.
        let (value, _) = held.get().filter(|(_, unread)| unread.is_none())?;
        let mut options = policy.options.iter();
        options.any(|(option, _)| *option == value).then_some(value)
    });
    let locked = create_memo(move || locked.get() || unread.get() == Some(Misread::Newer));
    let choose = move |chosen: Option<V>| {
        if let (Some(chosen), Some(settings)) = (chosen, settings.get_untracked()) {
            write_policy::<R>(editor, settings, (policy.set)(chosen));
        }
    };
    let options: Vec<usize> = (0..policy.options.len()).collect();
    view! {
        <SettingsRow
            label={policy.label.to_owned()}
            description={policy.description.to_owned()}
            note={move || unread.get().map(|misread| unread_policy(misread, policy.until_read)).unwrap_or_default()}
            locked={locked}
        >||
            <ListItem grow=1.0>
                <Select
                    width={Extent::fraction(1.0)}
                    options={view! {
                        <ForEach value={options}>|option: usize| {
                            let (value, label) = policy.options[option];
                            view! {
                                <ChoiceItem value=value label={label.to_owned()} />
                            }
                        }</ForEach>
                    }}
                    selected={Binding::new(selected, choose)}
                    label={policy.label.to_owned()}
                    disabled={locked}
                    @test_id={format!("settings.organization.{}", policy.key)}
                />
            </ListItem>
        </SettingsRow>
    }
}

fn keep_setting(workspace: Uuid) -> Setting<OfflineSettings, bool> {
    Setting::new(
        format!("offline.{workspace}"),
        "Keep for offline use",
        move |offline: &OfflineSettings| offline.workspaces.get(&workspace).copied(),
        move |_, keep| OfflineSettings::keep_workspace(workspace, keep),
    )
    .only_on_this_device(true)
}

#[component]
pub(super) fn OfflinePage(editor: Editor) -> NodeId {
    let workspaces = workspaces(editor);
    let layered = LayeredSettings::<OfflineSettings>::this_device(editor);
    let resolved = editor.resolved_settings::<OfflineSettings>(editor.block_id());
    let unread = create_memo(move || resolved.with(OfflineSettings::unread_policy));
    view! {
        <Page>
            <Section grouped=true title="Offline" description={OFFLINE_ABOUT}>
                <ForEach
                    value={workspaces}
                    fallback={|| view! {
                        <EmptyState title="No workspaces yet" />
                    }}
                >|workspace: Uuid| {
                    let setting = keep_setting(workspace);
                    let personal = create_memo(move || editor.organization_settings().is_none());
                    let choice = create_memo(move || {
                        resolved.with(|resolved| {
                            OfflineSettings::choice(resolved, workspace, personal.get())
                        })
                    });
                    let on = create_memo(move || choice.get().keep);
                    let fixed = create_memo(move || choice.get().fixed);
                    view! {
                        <SettingsRow
                            label={move || name_of(editor, workspace)}
                            note={move || match (fixed.get(), unread.get()) {
                                (true, Some(misread)) if !on.get() => {
                                    unread_policy(misread, STRICTEST)
                                }
                                (true, _) => FIXED.to_owned(),
                                (false, _) => String::new(),
                            }}
                            locked={fixed}
                            compact=true
                        >||
                            <Switch
                                on={Binding::new(on, move |keep: bool| {
                                    layered.set(&setting, Some(keep));
                                })}
                                label="Keep for offline use"
                                disabled={fixed}
                                @test_id={format!("settings.offline.{workspace}")}
                            />
                        </SettingsRow>
                    }
                }</ForEach>
            </Section>
        </Page>
    }
}
