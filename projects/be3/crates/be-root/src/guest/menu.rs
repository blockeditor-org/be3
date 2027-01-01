//! The root's menu, which opens what be-host's organization menu does.

use super::*;
use be_sdk_api::HostPanel;
use beui::icons::{
    ICON_ARCHIVE_RESTORE, ICON_ARROW_LEFT_RIGHT, ICON_BOT, ICON_BUG, ICON_CLOUD, ICON_CLOUD_ALERT,
    ICON_CLOUD_CHECK, ICON_CLOUD_OFF, ICON_CLOUD_SYNC, ICON_CONTACT, ICON_DATABASE, ICON_GAUGE,
    ICON_INFO, ICON_KEY, ICON_LAYERS, ICON_LAYOUT_PANEL_LEFT, ICON_LINK, ICON_MAIL, ICON_POWER,
    ICON_PUZZLE, ICON_RADIO_TOWER, ICON_REFRESH_CW, ICON_SETTINGS, ICON_SHIELD_ALERT,
    ICON_USER_COG, ICON_USER_PLUS, ICON_USERS,
};
use beui::{ScrollPosition, Vec2};

/// Where the root's menu is hit, in its surface's pixels: its button at the window's top
/// right, and the menu it opens while it shows.
pub(super) fn menu_area(menu: &BeuiSurface, window: Window) -> Area {
    let scale = window.pixels_per_point;
    let corner = window.clear().right_top();
    let button = Rect::from_min_max(
        pos2(corner.x - MENU_BUTTON, corner.y),
        pos2(corner.x, corner.y + MENU_BUTTON),
    )
    .scaled(scale);
    match menu.overlay_area() {
        Area::Region(mut rects) => {
            rects.push(button);
            Area::Region(rects)
        }
        _ => Area::Region(vec![button]),
    }
}

/// The glyph of a host panel's row, as be-host's menu draws it.
fn panel_glyph(panel: HostPanel) -> Glyph {
    match panel {
        HostPanel::BlockStack => ICON_LAYERS,
        HostPanel::Performance => ICON_GAUGE,
        HostPanel::Apps => ICON_PUZZLE,
        HostPanel::Menu => ICON_MENU,
    }
}

/// What its status row says of how the host's changes sync, as be-host's menu says it.
fn sync_label(sync: &SyncState) -> &'static str {
    match sync {
        SyncState::Saved => "All changes saved",
        SyncState::Connecting => "Connecting…",
        SyncState::Syncing => "Syncing changes…",
        SyncState::Offline(_) => "Offline",
        SyncState::OtherBuild(_) => "Different versions",
        SyncState::Failed(_) => "Changes could not sync",
    }
}

/// Whether this device hosts a block kept hosting, or why not: in its menu's row, and as a root
/// with no UI says it to its host.
pub(super) fn hosting_stands(stands: &HostingStands) -> String {
    match stands {
        HostingStands::Now => "Hosting here now".to_owned(),
        HostingStands::Starting => "Starting".to_owned(),
        HostingStands::Elsewhere => "Standing by: another device hosts it".to_owned(),
        HostingStands::Offline(None) => "Waiting: offline".to_owned(),
        HostingStands::Offline(Some(why)) => format!("Waiting: offline: {why}"),
        HostingStands::SignedOut => "The server refuses this account's sign-in".to_owned(),
        HostingStands::NoAccess => "Waiting: this account has no access to it".to_owned(),
        HostingStands::Failed(why) => format!("Its host component failed: {why}"),
    }
}

fn waiting_detail(waiting: u32) -> String {
    match waiting {
        0 => "Nothing waiting to sync".to_owned(),
        1 => "1 change waiting to sync".to_owned(),
        waiting => format!("{waiting} changes waiting to sync"),
    }
}

fn sync_detail(sync: &SyncState) -> String {
    match sync {
        SyncState::Saved | SyncState::Connecting | SyncState::Syncing => String::new(),
        SyncState::Offline(waiting) | SyncState::OtherBuild(waiting) => waiting_detail(*waiting),
        SyncState::Failed(error) => error.clone(),
    }
}

fn sync_glyph(sync: &SyncState) -> Glyph {
    match sync {
        SyncState::Saved => ICON_CLOUD_CHECK,
        SyncState::Connecting | SyncState::Syncing => ICON_CLOUD_SYNC,
        SyncState::Offline(_) => ICON_CLOUD_OFF,
        SyncState::OtherBuild(_) | SyncState::Failed(_) => ICON_CLOUD_ALERT,
    }
}

/// How the root's menu shows: behind its button, or as the host menu panel an editor places
/// (`HostPanel::Menu`), which says what it wants of its place.
#[derive(Clone, Copy)]
pub(super) enum MenuShape {
    /// Behind its own button, at the window's top right.
    Button,
    /// Its rows laid out in its place, a popover's: the size they want goes to `wants`, and a
    /// pick or Escape to `done`, which closes it.
    Rows {
        wants: Callback<Vec2>,
        done: Callback<()>,
    },
    /// A sheet it draws itself over its place, rising from the bottom, as on a phone: a pick,
    /// Escape or a swipe down has it slide out, and then goes to `done`. It goes on from `stands`,
    /// the height of the sheet it takes the place of, which `wants` says it does.
    Sheet {
        stands: u32,
        wants: Callback<Vec2>,
        done: Callback<()>,
    },
}

/// The root's menu, the organization's: how its changes sync, and the update that mends that where
/// one would; its unsent edits while there are
/// some; why the escrow key is not trusted yet, while it is not; the blocks it keeps hosting, each
/// to stop; contacts and opening a share link; inviting a member to a company's organization, and
/// its members and invitations for an administrator; agents, the account's settings, the blocks
/// those hold (its profiles, sessions and tags), sessions,
/// switching organization or account, and a new recovery phrase; About, and Close be-host where the
/// host can close; every host panel, and the host's inspector. Each row has be-host's test id.
#[component]
pub(super) fn HostMenu(
    core: Signal<RootView>,
    saving: Signal<SavingState>,
    want: Callback<Asking>,
    /// Closes the host, asking the person about unsaved changes first (`Root::ask_close`).
    close: Callback<()>,
    /// Shows one of the host's panels, as be-host's menu does: in the session's editor, which
    /// places it, and the root draws it there.
    panel: Callback<HostPanel>,
    shape: MenuShape,
) -> NodeId {
    let done = match shape {
        MenuShape::Button | MenuShape::Sheet { .. } => Callback::empty(),
        MenuShape::Rows { done, .. } => done,
    };
    // A pick closes the panel it was made in, as be-host's does; a sheet slides out first.
    let want = Callback::new(move |asking: Asking| {
        want.call(asking);
        done.call(());
    });
    let panel = Callback::new(move |shown: HostPanel| {
        panel.call(shown);
        done.call(());
    });
    let command = move |command: CoreCommand| {
        ask_core(command);
        done.call(());
    };
    let host_command = move |command: HostCommand| {
        ask_host(command);
        done.call(());
    };
    let sync = create_memo(move || saving.with(|saving| saving.sync.clone()));
    let sync_detail = create_memo(move || sync.with(sync_detail));
    let sync_glyph = create_memo(move || sync.with(sync_glyph));
    let update = create_memo(move || {
        let other_build = sync.with(|sync| matches!(sync, SyncState::OtherBuild(_)));
        other_build.then(|| core.with(RootView::update)).flatten()
    });
    let sync_label = create_memo(move || match update.with(Option::is_some) {
        true => UPDATE_TO_SYNC.to_owned(),
        false => sync.with(sync_label).to_owned(),
    });
    let unsent = create_memo(move || core.with(|view| view.stack.unsent.len()));
    let has_unsent = create_memo(move || unsent.get() > 0);
    let unsent_detail = create_memo(move || match unsent.get() {
        1 => "1 block".to_owned(),
        count => format!("{count} blocks"),
    });
    let organization =
        create_memo(move || core.with(|view| view.stack.organization.clone().unwrap_or_default()));
    // Who is signed in, as be-host's menu words it: the account open now.
    let signed_in_as = create_memo(move || {
        core.with(|view| {
            view.stack
                .accounts
                .iter()
                .find(|account| account.current)
                .map(|account| format!("Signed in as {}", account.name))
                .unwrap_or_default()
        })
    });
    let settings = create_memo(move || core.with(|view| view.stack.settings.clone()));
    let company = create_memo(move || core.with(|view| view.stack.company));
    let served = create_memo(move || core.with(|view| !view.stack.local));
    let administrator = create_memo(move || core.with(|view| view.stack.administrator));
    let can_close = create_memo(move || core.with(|view| view.host.can_close));
    let escrow_warning = create_memo(move || {
        core.with(|view| view.stack.escrow_warning.clone().unwrap_or_default())
    });
    let warned = create_memo(move || !escrow_warning.with(String::is_empty));
    // The blocks kept hosting, the stack's instance's, which it stops (`stop-hosting`).
    let hosting = create_memo(move || core.with(|view| view.stack.hosting.clone()));
    let items = view! {
        <MenuNote
            @test_id={"host.menu.status".to_owned()}
            label={sync_label}
            glyph={sync_glyph}
            detail={sync_detail}
        />
        <Show value={update}>|update: ReadSignal<Update>|
            <MenuItem
                @test_id={"host.menu.update".to_owned()}
                label={move || update.with(update_label).to_owned()}
                glyph=ICON_REFRESH_CW
                on_click={move || {
                    run_update(update.get_untracked());
                    done.call(());
                }}
            />
        </Show>
        <Show value={has_unsent}>
            <MenuItem
                @test_id={"host.menu.unsent".to_owned()}
                label="Unsent edits"
                glyph=ICON_ARCHIVE_RESTORE
                detail={unsent_detail}
                on_click={move || want.call(Asking::Unsent)}
            />
        </Show>
        <Show value={warned}>
            <MenuNote
                @test_id={"host.menu.escrow-warning".to_owned()}
                label="Escrow key not verified"
                glyph=ICON_SHIELD_ALERT
                detail={escrow_warning}
            />
        </Show>
        <ForEach
            value={hosting}
            key={|kept: &HostedBlock| kept.block}
        >|kept: ReadSignal<HostedBlock>|
            <MenuItem
                @test_id={kept.with_untracked(|kept| format!("host.menu.hosting.{}", kept.block))}
                label={move || kept.with(|kept| format!("Stop hosting {}", kept.name))}
                glyph=ICON_RADIO_TOWER
                detail={move || kept.with(|kept| hosting_stands(&kept.stands))}
                on_click={move || command(CoreCommand::StopHosting(kept.with_untracked(|kept| kept.block)))}
            />
        </ForEach>
        <Show value={served}>
            <MenuItem
                label="Contacts"
                glyph=ICON_CONTACT
                @test_id={"host.menu.contacts"}
                separated=true
                on_click={move || want.call(Asking::Contacts)}
            />
            <MenuItem
                label="Open a share link"
                glyph=ICON_LINK
                @test_id={"host.menu.share-link"}
                on_click={move || want.call(Asking::ShareLinks)}
            />
        </Show>
        <Show value={company}>
            <MenuItem
                label="Invite member"
                glyph=ICON_USER_PLUS
                @test_id={"host.menu.invite"}
                separated={move || !served.get()}
                detail={organization}
                on_click={move || want.call(Asking::Invite)}
            />
        </Show>
        <Show value={administrator}>
            <MenuItem
                label="Members"
                glyph=ICON_USERS
                @test_id={"host.menu.members"}
                separated={move || !served.get() && !company.get()}
                on_click={move || want.call(Asking::Members)}
            />
            <MenuItem
                label="Invitations"
                glyph=ICON_MAIL
                @test_id={"host.menu.invitations"}
                on_click={move || want.call(Asking::Invitations)}
            />
        </Show>
        <Show value={served}>
            <MenuItem
                label="Agents"
                glyph=ICON_BOT
                @test_id={"host.menu.agents"}
                on_click={move || want.call(Asking::Agents)}
            />
        </Show>
        <Show value={settings}>|settings: ReadSignal<OpenableBlock>|
            <MenuItem
                @test_id={"host.menu.settings"}
                label="Settings"
                glyph=ICON_SETTINGS
                separated=true
                on_click={move || {
                    open_block(settings.get_untracked());
                    done.call(());
                }}
            />
            <MenuItem
                @test_id={"host.menu.system"}
                label="System"
                glyph=ICON_DATABASE
                on_click={move || {
                    open_block(OpenableBlock { contents: true, ..settings.get_untracked() });
                    done.call(());
                }}
            />
        </Show>
        <MenuItem
            @test_id={"host.menu.switch-session".to_owned()}
            separated={move || settings.with(Option::is_none) && !served.get() && !company.get() && !administrator.get()}
            label="Sessions and profiles"
            glyph=ICON_LAYOUT_PANEL_LEFT
            on_click={move || command(CoreCommand::ChooseSession)}
        />
        <MenuItem
            @test_id={"host.menu.switch-organization".to_owned()}
            label="Switch organization"
            glyph=ICON_ARROW_LEFT_RIGHT
            on_click={move || command(CoreCommand::SwitchOrganization)}
        />
        <Show value={served}>
            <MenuItem
                @test_id={"host.menu.recovery-phrase".to_owned()}
                label="New recovery phrase"
                glyph=ICON_KEY
                on_click={move || command(CoreCommand::NewRecoveryPhrase)}
            />
            <MenuItem
                @test_id={"host.menu.detach".to_owned()}
                label="Detach from account"
                glyph=ICON_CLOUD_OFF
                detail="Keep files here only"
                on_click={move || command(CoreCommand::DetachAccount)}
            />
        </Show>
        <Show value={move || !served.get()}>
            <MenuItem
                @test_id={"host.menu.attach".to_owned()}
                label="Attach to an account"
                glyph=ICON_CLOUD
                detail="Sync and share these files"
                on_click={move || command(CoreCommand::AttachAccount)}
            />
        </Show>
        <MenuItem
            @test_id={"host.menu.accounts".to_owned()}
            label="Manage accounts"
            glyph=ICON_USER_COG
            detail={signed_in_as}
            on_click={move || command(CoreCommand::SwitchAccount)}
        />
        <MenuItem
            @test_id={"host.menu.about".to_owned()}
            label="About"
            glyph=ICON_INFO
            on_click={move || want.call(Asking::About)}
        />
        <Show value={can_close}>
            <MenuItem
                @test_id={"host.menu.close".to_owned()}
                label="Close be-host"
                glyph=ICON_POWER
                on_click={move || {
                    close.call(());
                    done.call(());
                }}
            />
        </Show>
        <ForEach value={HostPanel::ALL.to_vec()}>|shown: HostPanel|
            <MenuItem
                @test_id={format!("host.menu.panel.{shown:?}")}
                label={shown.title().to_owned()}
                glyph={panel_glyph(shown)}
                separated={shown == HostPanel::ALL[0]}
                on_click={move || panel.call(shown)}
            />
        </ForEach>
        <MenuItem
            @test_id={"host.menu.inspector".to_owned()}
            label="Inspector"
            glyph=ICON_BUG
            on_click={move || host_command(HostCommand::OpenInspector)}
        />
    };
    match shape {
        MenuShape::Button => view! {
            <Frame width=Length::FILL padding=Space::Sm>
                <List direction=Direction::Horizontal spacing=Space::None justify=Justify::End>
                    <Button label="Menu" glyph=ICON_MENU icon_only=true menu={items} />
                </List>
            </Frame>
        },
        MenuShape::Sheet {
            stands,
            wants,
            done,
        } => {
            sheet_stands_at(stands as f32);
            wants.call(Vec2::ZERO);
            on_sheet_gone(move || done.call(()));
            view! {
                <MenuPopup items open={create_signal(true)} sheet=true />
            }
        }
        MenuShape::Rows { wants, done } => {
            // The popover starts at a size of its own and grows to what the rows want, which they
            // measure against what that start gave them: that plus what their scroll holds beyond
            // its viewport. Only a window too short for them scrolls, in the menu's own scroll.
            let scrolled = create_signal(ScrollPosition::ZERO);
            let rows = view! {
                <MenuRows active=true items on_scroll={move |position| scrolled.set(position)} />
            };
            let held = NodeRef::new();
            held.fill(rows);
            on_key(
                KeyAt::Node(held),
                KeyPhase::Bubble,
                KeyReveal::Focus,
                move |event| {
                    let escaped = event
                        .press()
                        .is_some_and(|press| press.pressed && press.key == Key::Escape);
                    if escaped {
                        done.call(());
                    }
                    escaped
                },
            );
            let measured = measure(rows);
            // One memo of both, so the popover hears one size per change of either.
            let wanted = create_memo(move || {
                let measured = measured.get()?;
                let beyond =
                    scrolled.with(|scrolled| (scrolled.content - scrolled.viewport).max(0.0));
                Some(measured.size() + vec2(0.0, beyond))
            });
            create_effect(move || {
                if let Some(size) = wanted.get() {
                    wants.call(size);
                }
            });
            view! {
                <Frame align={Align2::START}>{rows}</Frame>
            }
        }
    }
}
