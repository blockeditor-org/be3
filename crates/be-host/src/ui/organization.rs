use be_sdk_api::HostPanel;
use beui::NodeId;
use beui::icons::Glyph;
use beui::icons::{
    ICON_ARCHIVE_RESTORE, ICON_ARROW_LEFT_RIGHT, ICON_BOT, ICON_BUG, ICON_CLOUD_ALERT,
    ICON_CLOUD_CHECK, ICON_CLOUD_OFF, ICON_CLOUD_SYNC, ICON_CONTACT, ICON_INFO, ICON_KEY,
    ICON_LAYOUT_PANEL_LEFT, ICON_LINK, ICON_MAIL, ICON_POWER, ICON_RADIO_TOWER, ICON_SHIELD_ALERT,
    ICON_USER_COG, ICON_USER_PLUS, ICON_USERS,
};
use beui::reactive::*;
use beui::styled::*;

use super::debug::DebugPanels;
use super::dialogs::Dialogs;
use super::keys::PairingDialog;
use super::{HostUiStore, KeptHost, StatusView, SyncState, UiCommand, send};
use crate::compositor::{ConflictSurface, PresentingSurface};
use crate::surfaces::MainSurface;

#[component]
pub(super) fn OrganizationScreen(view: HostUiStore) -> NodeId {
    view! {
        <Container>|_|
            <OrganizationBody view />
        </Container>
    }
}

#[component]
fn OrganizationBody(view: HostUiStore) -> NodeId {
    let debug = view.debug;
    provide_context(DebugPanels(create_memo(move || debug.get())));
    let presenting = view.presenting;
    let status = create_memo(move || view.status.get());
    provide_context(HostStatus(status));
    view! {
        <List spacing=Space::None>
            <Show value={move || !presenting.get()}>
                <ListItem grow=1.0>
                    <MainSurface />
                </ListItem>
            </Show>
            <PresentingSurface />
            <ConflictSurface />
            <Dialogs view={view} />
            <PairingDialog view={view} />
        </List>
    }
}

fn sync_label(sync: &SyncState) -> &'static str {
    match sync {
        SyncState::Saved => "All changes saved",
        SyncState::Connecting => "Connecting…",
        SyncState::Syncing => "Syncing changes…",
        SyncState::Offline { .. } => "Offline",
        SyncState::Error(_) => "Changes could not sync",
    }
}

fn sync_detail(sync: &SyncState) -> String {
    match sync {
        SyncState::Saved | SyncState::Connecting | SyncState::Syncing => String::new(),
        SyncState::Offline { waiting: 0 } => "Nothing waiting to sync".to_owned(),
        SyncState::Offline { waiting: 1 } => "1 change kept on this device to sync".to_owned(),
        SyncState::Offline { waiting } => format!("{waiting} changes kept on this device to sync"),
        SyncState::Error(error) => error.clone(),
    }
}

fn sync_glyph(sync: &SyncState) -> Glyph {
    match sync {
        SyncState::Saved => ICON_CLOUD_CHECK,
        SyncState::Connecting | SyncState::Syncing => ICON_CLOUD_SYNC,
        SyncState::Offline { .. } => ICON_CLOUD_OFF,
        SyncState::Error(_) => ICON_CLOUD_ALERT,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct HostStatus(pub(crate) Memo<StatusView>);

#[component]
pub(crate) fn HostMenuPanel() -> NodeId {
    let report = use_context::<crate::compositor::PanelReport>();
    let status = use_context::<HostStatus>().map_or_else(
        || create_memo(StatusView::default),
        |HostStatus(status)| status,
    );
    let pick = move |command: UiCommand| {
        if let Some(report) = report {
            report.done.set(true);
        }
        send(command);
    };
    view! {
        <HostMenu status pick={Callback::new(pick)} report />
    }
}

#[component]
fn HostMenu(
    status: Memo<StatusView>,
    pick: Callback<UiCommand>,
    report: Option<crate::compositor::PanelReport>,
) -> NodeId {
    let pick = move |command: UiCommand| pick.call(command);
    let sync = create_memo(move || status.get().sync);
    let sync_label = create_memo(move || sync_label(&sync.get()).to_owned());
    let sync_detail = create_memo(move || sync_detail(&sync.get()));
    let sync_glyph = create_memo(move || sync_glyph(&sync.get()));
    let unsaved = create_memo(move || status.get().unsaved);
    let unsent = create_memo(move || status.get().unsent);
    let has_unsent = create_memo(move || unsent.get() > 0);
    let unsent_detail = create_memo(move || match unsent.get() {
        1 => "1 block".to_owned(),
        count => format!("{count} blocks"),
    });
    let organization = create_memo(move || status.get().organization);
    let signed_in_as = create_memo(move || status.get().signed_in_as);
    let panel = move |panel: HostPanel| move || pick(UiCommand::ShowPanel(panel));
    let can_close = create_memo(move || status.get().can_close);
    let company = create_memo(move || status.get().company);
    let served = create_memo(move || !status.get().local);
    let administrator = create_memo(move || status.get().administrator);
    let escrow_warning = create_memo(move || status.get().escrow_warning.unwrap_or_default());
    let warned = create_memo(move || !escrow_warning.with(String::is_empty));
    let hosting = create_memo(move || status.get().hosting);
    let items = view! {
        <MenuItem
            @test_id={"host.menu.status".to_owned()}
            label={sync_label}
            glyph={sync_glyph}
            detail={sync_detail}
            disabled=true
        />
        <Show value={has_unsent}>
            <MenuItem
                @test_id={"host.menu.unsent".to_owned()}
                label="Unsent edits"
                glyph=ICON_ARCHIVE_RESTORE
                detail={unsent_detail}
                on_click={move || pick(UiCommand::Unsent(true))}
            />
        </Show>
        <Show value={warned}>
            <MenuItem
                @test_id={"host.menu.escrow-warning".to_owned()}
                label="Escrow key not verified"
                glyph=ICON_SHIELD_ALERT
                detail={escrow_warning}
                disabled=true
            />
        </Show>
        <ForEach value={hosting}>|kept: KeptHost|
            <MenuItem
                @test_id={format!("host.menu.hosting.{}", kept.block)}
                label={format!("Stop hosting {}", kept.name)}
                glyph=ICON_RADIO_TOWER
                detail={match kept.now {
                    true => "Hosting here now",
                    false => "Kept here, standing by",
                }}
                on_click={move || pick(UiCommand::StopHosting(kept.block))}
            />
        </ForEach>
        <Show value={served}>
            <MenuItem
                @test_id={"host.menu.contacts".to_owned()}
                label="Contacts"
                glyph=ICON_CONTACT
                separated=true
                on_click={move || pick(UiCommand::OpenContacts)}
            />
            <MenuItem
                @test_id={"host.menu.share-link".to_owned()}
                label="Open a share link"
                glyph=ICON_LINK
                on_click={move || pick(UiCommand::OpenShareLinks)}
            />
        </Show>
        <Show value={company}>
            <MenuItem
                @test_id={"host.menu.invite".to_owned()}
                separated={move || !served.get()}
                label="Invite member"
                glyph=ICON_USER_PLUS
                detail={organization}
                on_click={move || pick(UiCommand::InviteMember)}
            />
        </Show>
        <Show value={administrator}>
            <MenuItem
                @test_id={"host.menu.members".to_owned()}
                separated={move || !served.get() && !company.get()}
                label="Members"
                glyph=ICON_USERS
                on_click={move || pick(UiCommand::OpenMembers)}
            />
            <MenuItem
                @test_id={"host.menu.invitations".to_owned()}
                label="Invitations"
                glyph=ICON_MAIL
                on_click={move || pick(UiCommand::OpenInvitations)}
            />
        </Show>
        // A local account has no server, which agents sign in to.
        <Show value={served}>
            <MenuItem
                @test_id={"host.menu.agents".to_owned()}
                label="Agents"
                glyph=ICON_BOT
                on_click={move || pick(UiCommand::OpenAgents)}
            />
        </Show>
        <MenuItem
            @test_id={"host.menu.switch-session".to_owned()}
            separated={move || !served.get() && !company.get() && !administrator.get()}
            label="Sessions and profiles"
            glyph=ICON_LAYOUT_PANEL_LEFT
            on_click={move || pick(UiCommand::SwitchSession)}
        />
        <MenuItem
            @test_id={"host.menu.switch-organization".to_owned()}
            label="Switch organization"
            glyph=ICON_ARROW_LEFT_RIGHT
            on_click={move || pick(UiCommand::SwitchOrganization)}
        />
        <Show value={served}>
            <MenuItem
                @test_id={"host.menu.recovery-phrase".to_owned()}
                label="New recovery phrase"
                glyph=ICON_KEY
                on_click={move || pick(UiCommand::NewRecoveryPhrase)}
            />
        </Show>
        <MenuItem
            @test_id={"host.menu.accounts".to_owned()}
            label="Manage accounts"
            glyph=ICON_USER_COG
            detail={signed_in_as}
            disabled={unsaved}
            on_click={move || pick(UiCommand::ManageAccounts)}
        />
        <MenuItem
            @test_id={"host.menu.about".to_owned()}
            label="About"
            glyph=ICON_INFO
            on_click={move || pick(UiCommand::About(true))}
        />
        <Show value={can_close}>
            <MenuItem
                @test_id={"host.menu.close".to_owned()}
                label="Close be-host"
                glyph=ICON_POWER
                on_click={move || pick(UiCommand::CloseApp)}
            />
        </Show>
        <ForEach value={HostPanel::ALL.to_vec()}>|shown: HostPanel|
            <MenuItem
                @test_id={format!("host.menu.panel.{shown:?}")}
                label={shown.title().to_owned()}
                glyph={panel_icon(shown).to_owned()}
                separated={shown == HostPanel::ALL[0]}
                on_click={panel(shown)}
            />
        </ForEach>
        <MenuItem
            @test_id={"host.menu.inspector".to_owned()}
            label="Inspector"
            glyph=ICON_BUG
            on_click={move || pick(UiCommand::OpenInspector)}
        />
    };
    let sheet = report.is_some_and(|report| report.sheet.get_untracked());
    if sheet {
        return view! {
            <MenuPopup
                items
                anchor={beui::OverlayAnchor::Point(beui::Pos2::ZERO)}
                placement=beui::Placement::Fill
                open={Binding::new(true, move |open: bool| {
                    if !open && let Some(report) = report {
                        report.done.set(true);
                    }
                })}
                sheet=true
            />
        };
    }
    // The popover starts at a size of its own and grows to what the menu reports, and the rows
    // measure only what that start gave them: what they need is that plus what their scroll
    // holds beyond its viewport, so the popover grows to them, and only a window too short for
    // them scrolls, in the menu's own scroll.
    let scrolled = create_signal(beui::ScrollPosition::ZERO);
    let rows = view! {
        <MenuRows active=true items on_scroll={move |position| scrolled.set(position)} />
    };
    if let Some(report) = report {
        let held = NodeRef::new();
        held.fill(rows);
        on_key(
            beui::KeyAt::Node(held),
            beui::KeyPhase::Bubble,
            beui::KeyReveal::Focus,
            move |event| {
                let escaped = event
                    .press()
                    .is_some_and(|press| press.pressed && press.key == beui::Key::Escape);
                if escaped {
                    report.done.set(true);
                }
                escaped
            },
        );
        let measured = measure(rows);
        // One memo of both, so the popover hears one size per change of either: never the
        // rows' new measure with the scroll's old overflow, a frame too tall.
        let wanted = create_memo(move || {
            let measured = measured.get()?;
            let beyond = scrolled.with(|scrolled| (scrolled.content - scrolled.viewport).max(0.0));
            Some(measured.rect.size() + beui::vec2(0.0, beyond))
        });
        create_effect(move || {
            if let Some(wanted) = wanted.get() {
                report.size.set(Some(wanted));
            }
        });
    }
    view! {
        <Frame align={beui::Align2::START}>{rows}</Frame>
    }
}

fn panel_icon(panel: HostPanel) -> Glyph {
    match panel {
        HostPanel::BlockStack => beui::icons::ICON_LAYERS,
        HostPanel::Performance => beui::icons::ICON_GAUGE,
        HostPanel::Apps => beui::icons::ICON_PUZZLE,
        HostPanel::Menu => beui::icons::ICON_MENU,
    }
}

#[cfg(test)]
mod tests;
