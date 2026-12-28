//! The block stack's dialogs and the host's questions in the dialog's place: keeping display settings, unsent edits, pairing a device, signing in again, discarding unsaved changes, invitations, members, agents, leaving a block, contacts and share links.

use super::*;

/// The question of keeping display settings that just changed: Keep, or Revert. It counts down
/// on its clock, which the root pins to its host's frame clock, from `shown_at`, the host's
/// time it opened at, to `revert-at`, when the host reverts them itself; reaching it, it closes
/// answering not kept, a courtesy the host does not wait for. Escape and a press on the scrim
/// revert at once, as be-host's prompt does (`Presented`).
#[component]
pub(super) fn KeepDisplayDialog(
    asked: DisplayQuestion,
    shown_at: Duration,
    done: Callback<Closed>,
) -> NodeId {
    let round = asked.round;
    let within = Duration::from_nanos(asked.revert_at).saturating_sub(shown_at);
    let deadline = now() + within;
    let left = create_signal(within);
    let ticking = create_timer(move || {
        let remaining = deadline.saturating_duration_since(now());
        left.set(remaining);
        if remaining.is_zero() {
            done.call(Closed::Reverted(round));
            return None;
        }
        Some(remaining.min(Duration::from_secs(1)))
    });
    ticking.start(within.min(Duration::from_secs(1)));
    let countdown = create_memo(move || match left.get().as_secs_f64().ceil() as u64 {
        1 => "Reverting in 1 second.".to_owned(),
        seconds => format!("Reverting in {seconds} seconds."),
    });
    view! {
        <Frame width=Length::FILL>
            <DialogBody
                kind=DialogKind::Alert
                title=KEEP_DISPLAY_TITLE
                actions={vec![
                    DialogAction::primary("Keep", move || done.call(Closed::Kept(round))),
                    DialogAction::cancel("Revert"),
                ]}
                on_dismiss={move || done.call(Closed::Reverted(round))}
            >
                <DialogMessage text="Otherwise the display goes back to how it was." />
                <Text>{countdown}</Text>
            </DialogBody>
        </Frame>
    }
}

/// The list of the block stack's unsent edits, as `core` shows them: each block's name and why
/// its edits were set aside, with Restore, which sends them again, and Discard, which asks
/// first, in the list's place. A block that leaves the list takes its question with it. Escape
/// cancels the question, or else closes the list.
#[component]
pub(super) fn UnsentDialog(core: Signal<RootView>, done: Callback<Closed>) -> NodeId {
    // A memo per area of the core's view: this one changes only when the unsent edits do.
    let edits = create_memo(move || core.with(|view| view.stack.unsent.clone()));
    let discarding = create_signal(None::<[u8; 16]>);
    let asked = create_memo(move || {
        let block = discarding.get()?;
        edits.with(|edits| edits.iter().find(|edit| edit.block == block).cloned())
    });
    let asks = create_memo(move || asked.with(Option::is_some));
    let question = create_memo(move || {
        asked.with(|edit| edit.as_ref().map(discard_question).unwrap_or_default())
    });
    let discard = move || {
        if let Some(edit) = asked.get() {
            ask_core(CoreCommand::DiscardUnsent(edit.block));
        }
        discarding.set(None);
    };
    on_key(
        KeyAt::Node(component_node()),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let closes = event
                .press()
                .is_some_and(|press| press.pressed && !press.repeat && press.key == Key::Escape);
            if closes {
                match asks.get_untracked() {
                    true => discarding.set(None),
                    false => done.call(Closed::Dismissed),
                }
            }
            closes
        },
    );
    view! {
        <Frame width=Length::FILL>
            <Show
                value={asks}
                fallback={move || view! {
                    <DialogBody
                        title=UNSENT_TITLE
                        actions={vec![DialogAction::cancel("Close")]}
                        on_dismiss={move || done.call(Closed::Dismissed)}
                    >
                        <List spacing=Space::Md>
                            <Text style=TextStyle::CAPTION>
                                "These edits were made on this device but could not be sent: you can no longer edit these blocks, the server refused them, it did not show who may see them now, or a change is damaged. They stay here until you restore or discard them. Restore sends them again: an edit waiting on the server sends once the server shows who may see its block."
                            </Text>
                            <ForEach
                                value={edits}
                                key={|edit: &UnsentEdit| edit.block}
                                fallback={|| view! {
                                    <EmptyState title="No unsent edits." />
                                }}
                            >|edit: ReadSignal<UnsentEdit>| {
                                let block = edit.with_untracked(|edit| edit.block);
                                let id = be_lib_ui_types::clipboard::Uuid::from_bytes(block);
                                let name = create_memo(move || edit.with(edit_name));
                                let detail = create_memo(move || edit.with(edit_detail));
                                view! {
                                    <List
                                        direction=Direction::Horizontal
                                        align=Align::Center
                                        spacing=Space::Md
                                    >
                                        <ListItem grow=1.0>
                                            <List spacing=Space::Xs2>
                                                <Text>{name}</Text>
                                                <Text style=TextStyle::CAPTION>{detail}</Text>
                                            </List>
                                        </ListItem>
                                        <Toolbar label="Unsent edits">||
                                            <Button
                                                label="Restore"
                                                role=ButtonRole::Primary
                                                disabled={move || edit.with(|edit| !restorable(edit))}
                                                @test_id={format!("unsent.{id}.restore")}
                                                on_click={move || ask_core(CoreCommand::RestoreUnsent(block))}
                                            />
                                            <Button
                                                icon_only=true
                                                glyph=ICON_TRASH
                                                label="Discard"
                                                @test_id={format!("unsent.{id}.discard")}
                                                on_click={move || discarding.set(Some(block))}
                                            />
                                        </Toolbar>
                                    </List>
                                }
                            }</ForEach>
                        </List>
                    </DialogBody>
                }}
            >
                <DialogBody
                    kind=DialogKind::Alert
                    title=DISCARD_UNSENT_TITLE
                    actions={vec![
                        DialogAction::destructive("Discard", discard),
                        DialogAction::cancel("Keep"),
                    ]}
                    on_dismiss={move || discarding.set(None)}
                >
                    <DialogMessage text={question} />
                </DialogBody>
            </Show>
        </Frame>
    }
}

/// Another device's request to pair, the host's question: the code that device shows, typed as
/// a secret and cleared, to approve it, which stays until the host no longer lists the request;
/// or Ignore, after which the root asks about it no more, as be-host's Add a device does.
#[component]
pub(super) fn PairingDialog(core: Signal<RootView>, id: u64, done: Callback<Closed>) -> NodeId {
    let request = create_memo(move || {
        core.with(|view| {
            view.stack
                .pairing
                .iter()
                .find(|request| request.id == id)
                .cloned()
        })
    });
    let lead = create_memo(move || {
        request.with(|request| {
            let device = request
                .as_ref()
                .map(|it| it.device.clone())
                .unwrap_or_default();
            format!(
                "A {device} device wants this account's key. If it is yours, type the code it shows."
            )
        })
    });
    let refused = create_memo(move || request.with(|request| request.as_ref()?.refused.clone()));
    // Shown as typed, and a secret all the same.
    takes_secret(create_memo(|| true));
    let code = create_signal(String::new());
    let cannot = create_memo(move || code.with(|code| code.trim().is_empty()));
    let approve = move || {
        let typed = code.get_untracked();
        code.set(String::new());
        if !typed.trim().is_empty() {
            ask_core(CoreCommand::ApprovePairing(PairingApproval {
                id,
                code: Password::from(typed),
            }));
        }
    };
    view! {
        <Frame width=Length::FILL>
            <DialogBody
                kind=DialogKind::Alert
                title=PAIRING_TITLE
                actions={vec![
                    DialogAction::primary("Approve", approve).disabled(cannot),
                    DialogAction::cancel("Ignore"),
                ]}
                on_dismiss={move || done.call(Closed::Dismissed)}
            >
                <DialogMessage text={lead} />
                <TextInput
                    value={code}
                    label="Code"
                    placeholder="XXXX-XXXX"
                    on_submit={move |_: String| approve()}
                />
                <be_root_accounts_ui::ErrorText text={refused} />
            </DialogBody>
        </Frame>
    }
}

/// The host's question of signing in again to an account whose sign-in ended: Continue in
/// browser, which starts the sign-in the dialog adding an account then shows; Log out, which
/// forgets the account; or closing it, which leaves the account for the accounts, as be-host's
/// own does.
#[component]
pub(super) fn ReauthDialog(core: Signal<RootView>, done: Callback<Closed>) -> NodeId {
    let asked = create_memo(move || core.with(|view| view.stack.reauthenticating.clone()));
    let lead = create_memo(move || {
        asked.with(|asked| {
            let name = asked
                .as_ref()
                .map(|asked| asked.name.as_str())
                .unwrap_or_default();
            format!(
                "Your session for {name} is no longer valid. Continue in your browser to sign in again."
            )
        })
    });
    let error = create_memo(move || asked.with(|asked| asked.as_ref()?.error.clone()));
    let busy = create_memo(move || asked.with(|asked| asked.as_ref().is_some_and(|it| it.busy)));
    let log_out = move || {
        if let Some(key) = asked.with_untracked(|asked| asked.as_ref().map(|it| it.key.clone())) {
            ask_core(CoreCommand::ForgetAccount(key));
        }
    };
    view! {
        <Frame width=Length::FILL>
            <DialogBody
                kind=DialogKind::Alert
                title=REAUTH_TITLE
                actions={vec![
                    DialogAction::secondary("Log out", log_out),
                    DialogAction::cancel("Not now"),
                    DialogAction::primary("Continue in browser", || ask_core(CoreCommand::Reauthenticate))
                        .busy(busy),
                ]}
                on_dismiss={move || done.call(Closed::Dismissed)}
            >
                <DialogMessage text={lead} />
                <be_root_accounts_ui::ErrorText text={error} />
            </DialogBody>
        </Frame>
    }
}

/// What the host is, as be-host's About says it: its name, its version, and the build the files
/// shipped with it say they are of.
#[component]
pub(super) fn AboutDialog(version: String, done: Callback<Closed>) -> NodeId {
    view! {
        <Frame width=Length::FILL>
            <DialogBody title="About" on_dismiss={move || done.call(Closed::Dismissed)}>
                <List spacing=Space::Md>
                    <Text color=TextColor::Muted>"be-host"</Text>
                    <Text style=TextStyle::CAPTION>"Version"</Text>
                    <Text style=TextStyle::CODE>{version}</Text>
                    <Text style=TextStyle::CAPTION>"Build"</Text>
                    <Text style=TextStyle::CODE>{be_sdk_root::staged::build()}</Text>
                </List>
            </DialogBody>
        </Frame>
    }
}

/// The host's question before discarding the changes not saved to this device yet, for
/// `reason`: discarding them, or keeping them (Escape, or closing it).
#[component]
pub(super) fn DiscardDialog(reason: DiscardReason, done: Callback<Closed>) -> NodeId {
    let (message, button) = match reason {
        DiscardReason::SwitchOrganization => (
            "Switching organizations will discard changes that are not saved on this device yet. Changes waiting to sync are kept.",
            "Discard and switch",
        ),
        DiscardReason::Close => (
            "Closing be-host will discard changes that are not saved on this device yet. Changes waiting to sync are kept.",
            "Discard and close",
        ),
    };
    view! {
        <ConfirmDialog title={DISCARD_TITLE.to_owned()} message button done={done} />
    }
}

/// What closing the host waits for: `app` finishing closing an editor, else the changes being
/// saved. It closes without, or stays open (Escape, or closing it); once that is done, the root
/// closes it by itself.
#[component]
pub(super) fn ClosingDialog(app: Signal<Option<String>>, done: Callback<Closed>) -> NodeId {
    view! {
        <ConfirmDialog
            title={move || match app.get() {
                Some(app) => format!("Waiting for {app} to finish closing"),
                None => "Waiting for changes to be saved".to_owned(),
            }}
            message="Closing be-host now may lose changes that are not saved on this device yet. Changes waiting to sync are kept."
            button="Close anyway"
            done={done}
        />
    }
}

/// A question of the host's in an alert: `button` answers yes, and Cancel, Escape or closing it no.
#[component]
fn ConfirmDialog(
    title: Prop<String>,
    message: &'static str,
    button: &'static str,
    done: Callback<Closed>,
) -> NodeId {
    view! {
        <Frame width=Length::FILL>
            <DialogBody
                kind=DialogKind::Alert
                title={title}
                actions={vec![
                    DialogAction::destructive(button, move || done.call(Closed::Confirmed)),
                    DialogAction::cancel("Cancel"),
                ]}
                on_dismiss={move || done.call(Closed::Dismissed)}
            >
                <DialogMessage text={message} />
            </DialogBody>
        </Frame>
    }
}

/// The organization's invitations: each with how it stands, its link again for one of the
/// person's own still open, and Revoke while open; and New link, which makes one. A link comes
/// back once, as the answer to the request that made it (`ask`, `make-secret`), and `link`
/// holds it only while it shows: Done, or closing the dialog, drops it, zeroed. While a request
/// is `pending` it asks for no other, so the answer it shows is the latest request's.
///
/// Opened to `invite`, it is be-host's Invite member instead: the link it asked for, as text
/// and as a QR code, with Copy link, Share where the host has a share sheet (`host.share`), and
/// Done, which closes it.
#[component]
pub(super) fn InvitationsDialog(
    core: Signal<RootView>,
    link: Signal<Option<Held>>,
    pending: Signal<bool>,
    ask: Callback<SecretCommand>,
    #[prop(default = false)] invite: bool,
    done: Callback<Closed>,
) -> NodeId {
    let area = create_memo(move || core.with(|view| view.stack.invitations.clone()));
    let rows = create_memo(move || area.with(|area| area.rows.clone()));
    let busy = create_memo(move || pending.get() || area.with(|area| area.busy || !area.listed));
    let error = create_memo(move || area.with(|area| area.error.clone()));
    let showing = create_memo(move || invite || link.with(Option::is_some));
    let listing = create_memo(move || !showing.get());
    let made = create_memo(move || link.with(|link| link.as_ref().and_then(Held::link).is_some()));
    let joins = create_memo(move || {
        core.with(|view| {
            format!(
                "Anyone who opens this link with an account on this server can join {} as an editor, once, within seven days.",
                view.stack.organization.as_deref().unwrap_or_default()
            )
        })
    });
    // What it shows of the link, the one copy it keeps beside the link itself.
    let shown = create_memo(move || {
        link.with(|link| {
            link.as_ref()
                .and_then(Held::link)
                .unwrap_or_default()
                .to_owned()
        })
    });
    let code = create_memo(move || {
        link.with(|link| be_lib_qr::code(link.as_ref().and_then(Held::link)?))
            .map(|code| beui::Image::from_rgba(code.side, code.side, code.rgba))
    });
    let done_action = match invite {
        true => DialogAction::cancel("Done"),
        false => DialogAction::secondary("Done", move || link.set(None)),
    };
    let sheet = beui::reactive::use_share_sheet();
    let share = move || {
        if let Some(text) =
            link.with_untracked(|link| link.as_ref().and_then(Held::link).map(str::to_owned))
        {
            beui::reactive::share(be_lib_window_system::clip::Clip::text(text));
        }
    };
    let copy = move || {
        if let Some(text) =
            link.with_untracked(|link| link.as_ref().and_then(Held::link).map(str::to_owned))
        {
            be_wasm_ops::guest::spawn(async move {
                let item = be_lib_ui_types::ClipItem::text(text);
                let _ = host::copy(vec![be_wasm_ops::encode(&item)]).await;
            });
        }
    };
    view! {
        <Frame width=Length::FILL>
            <List spacing=Space::None>
                <Show value={listing}>
                    <DialogBody
                        title=INVITATIONS_TITLE
                        actions={vec![
                            DialogAction::primary("New invite link", move || ask.call(SecretCommand::InviteMember))
                                .busy(busy)
                                .disabled(move || pending.get()),
                        ]}
                        on_dismiss={move || done.call(Closed::Dismissed)}
                    >
                        <Text style=TextStyle::CAPTION>
                            "An invite link joins whoever opens it as an editor, once, within seven days. Revoke one you no longer want used; remove someone who joined from Members."
                        </Text>
                        <ForEach
                            value={rows}
                            key={|row: &InvitationRow| row.id}
                            fallback={|| view! {
                                <EmptyState title="No invitations yet." />
                            }}
                        >|row: ReadSignal<InvitationRow>| {
                            let id = row.with_untracked(|row| row.id);
                            let title = create_memo(move || row.with(invitation_title));
                            let open = create_memo(move || {
                                row.with(|row| matches!(row.state, InvitationState::Waiting | InvitationState::Opened))
                            });
                            let has_link = create_memo(move || row.with(|row| row.has_link));
                            view! {
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Sm
                                >
                                    <ListItem grow=1.0>
                                        <Text style=TextStyle::CAPTION>{title}</Text>
                                    </ListItem>
                                    <Show value={has_link}>
                                        <Button
                                            label="Show link"
                                            disabled={pending}
                                            on_click={move || ask.call(SecretCommand::InvitationLink(id))}
                                        />
                                    </Show>
                                    <Show value={open}>
                                        <Button
                                            label="Revoke"
                                            on_click={move || ask_core(CoreCommand::RevokeInvitation(id))}
                                        />
                                    </Show>
                                </List>
                            }
                        }</ForEach>
                        <be_root_accounts_ui::ErrorText text={error} />
                    </DialogBody>
                </Show>
                <Show value={showing}>
                    <DialogBody
                        title="Invite member"
                        id="host.invite"
                        actions={vec![
                            DialogAction::primary("Copy link", copy)
                                .disabled(move || !made.get())
                                .named("copy"),
                            DialogAction::secondary("Share", share)
                                .disabled(move || !made.get())
                                .shown(sheet)
                                .named("share"),
                            done_action,
                        ]}
                        on_dismiss={move || done.call(Closed::Dismissed)}
                    >
                        <Text color=TextColor::Muted>{joins}</Text>
                        <Show value={pending}>
                            <Progress width=INLINE_PROGRESS_WIDTH />
                        </Show>
                        <be_root_accounts_ui::ErrorText text={error} />
                        <Show value={made}>
                            <List spacing=Space::Md>
                                <Text style=TextStyle::CAPTION @test_id={"host.invite.help"}>
                                    "Nothing was sent: send this link yourself, through an app you trust, or show them the code to scan. You can copy it again from Invitations."
                                </Text>
                                <TextInput
                                    value={Binding::new(shown, Callback::empty())}
                                    label="Invite link"
                                    @test_id={"host.invite.link"}
                                />
                                <List align=Align::Center spacing=Space::None>
                                    <Frame
                                        width={Size::Custom(192.0)}
                                        height={Size::Custom(192.0)}
                                        @test_id={"host.invite.qr"}
                                    >
                                        <Picture image={code} smooth=false />
                                    </Frame>
                                </List>
                            </List>
                        </Show>
                    </DialogBody>
                </Show>
            </List>
        </Frame>
    }
}

/// The organization's members: each with their email and role, a change of role (administrator
/// or editor) but for the person themselves and agents, and Remove but for the person
/// themselves, which asks first over the list; and Invite member, which closes it for a
/// new invite link. A member who leaves the list takes the question with them.
#[component]
pub(super) fn MembersDialog(core: Signal<RootView>, done: Callback<Closed>) -> NodeId {
    let area = create_memo(move || core.with(|view| view.stack.members.clone()));
    let members = create_memo(move || area.with(|area| area.members.clone()));
    let busy = create_memo(move || area.with(|area| area.busy || !area.listed));
    let error = create_memo(move || area.with(|area| area.error.clone()));
    let removing = create_signal(None::<[u8; 16]>);
    let asked = create_memo(move || {
        let account = removing.get()?;
        members.with(|members| {
            members
                .iter()
                .find(|member| member.account == account)
                .cloned()
        })
    });
    let asks = create_memo(move || asked.with(Option::is_some));
    let question = create_memo(move || {
        let name = asked.with(|member| {
            member
                .as_ref()
                .map(|member| member.name.clone())
                .unwrap_or_default()
        });
        format!(
            "Remove {name} from this organization? They lose everything shared with them here, and what they could open is given new keys."
        )
    });
    let remove = move || {
        if let Some(member) = asked.get_untracked() {
            ask_core(CoreCommand::RemoveMember(member.account));
        }
        removing.set(None);
    };
    on_key(
        KeyAt::Node(component_node()),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let closes = event
                .press()
                .is_some_and(|press| press.pressed && !press.repeat && press.key == Key::Escape);
            if closes {
                match asks.get_untracked() {
                    true => removing.set(None),
                    false => done.call(Closed::Dismissed),
                }
            }
            closes
        },
    );
    view! {
        <Frame width=Length::FILL>
            <List spacing=Space::None>
                <DialogBody
                    title=MEMBERS_TITLE
                    id="host.members"
                    actions={vec![
                        DialogAction::primary("Invite member", move || done.call(Closed::Invite))
                            .named("invite"),
                    ]}
                    on_dismiss={move || done.call(Closed::Dismissed)}
                >
                    <List spacing=Space::Md>
                        <Text style=TextStyle::CAPTION>
                            "Administrators can open every block in this organization. Removing someone takes away what was shared with them here, and gives new keys to everything they could open."
                        </Text>
                        <ForEach
                            value={members}
                            key={|member: &MemberRow| member.account}
                        >|member: ReadSignal<MemberRow>| {
                            let account = member.with_untracked(|member| member.account);
                            let name = create_memo(move || member.with(|member| member.name.clone()));
                            let detail = create_memo(move || member.with(member_detail));
                            let fixed = create_memo(move || member.with(|member| member.me || member.agent) || busy.get());
                            let kept = create_memo(move || member.with(|member| member.me) || busy.get());
                            let unsigned = create_memo(move || member.with(|member| member.unsigned));
                            let promote = create_memo(move || member.with(|member| member.role != MemberRole::Administrator));
                            let role_label = create_memo(move || match promote.get() {
                                true => "Make administrator".to_owned(),
                                false => "Make editor".to_owned(),
                            });
                            let change = move || {
                                let role = match promote.get_untracked() {
                                    true => MemberRole::Administrator,
                                    false => MemberRole::Editor,
                                };
                                ask_core(CoreCommand::SetMemberRole(RoleChange { account, role }));
                            };
                            view! {
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Md
                                >
                                    <ListItem grow=1.0>
                                        <List spacing=Space::Xs2>
                                            <Text>{name}</Text>
                                            <Text style=TextStyle::CAPTION>{detail}</Text>
                                            <Show value={unsigned}>
                                                <Text
                                                    style={TextStyle::CAPTION.color(TextColor::Warning)}
                                                >
                                                    "No invitation signed them in: the server added them. Remove them unless you know why they are here."
                                                </Text>
                                            </Show>
                                        </List>
                                    </ListItem>
                                    <Toolbar label="Member">||
                                        <Button
                                            label={role_label}
                                            disabled={fixed}
                                            @test_id={format!("host.members.role.{}", be_lib_ui_types::clipboard::Uuid::from_bytes(account))}
                                            on_click={change}
                                        />
                                        <Button
                                            icon_only=true
                                            glyph=ICON_USER_MINUS
                                            label="Remove member"
                                            disabled={kept}
                                            @test_id={format!("host.members.ask-remove.{}", be_lib_ui_types::clipboard::Uuid::from_bytes(account))}
                                            on_click={move || removing.set(Some(account))}
                                        />
                                    </Toolbar>
                                </List>
                            }
                        }</ForEach>
                        <Show value={busy}>
                            <Progress width=INLINE_PROGRESS_WIDTH />
                        </Show>
                        <be_root_accounts_ui::ErrorText text={error} />
                        <beui::styled::Dialog
                            open={asks}
                            kind=DialogKind::Alert
                            title=REMOVE_MEMBER_TITLE
                            id="host.members.remove"
                            actions={vec![
                                DialogAction::destructive("Remove", remove),
                                DialogAction::cancel("Keep"),
                            ]}
                            on_dismiss={move || removing.set(None)}
                        >
                            <DialogMessage text={question} />
                        </beui::styled::Dialog>
                    </List>
                </DialogBody>
            </List>
        </Frame>
    }
}

/// The host's question before leaving a block an editor asked to leave: Leave, which asks the
/// host to and stays, busy, until the host no longer asks (it left, or why it could not shows),
/// or Stay (Escape, or closing it).
#[component]
pub(super) fn LeaveDialog(core: Signal<RootView>, done: Callback<Closed>) -> NodeId {
    let asked = create_memo(move || core.with(|view| view.stack.leaving.clone()));
    // be-host's wording: the block's name and the folder it is in quoted, as untrusted text.
    let title = create_memo(move || {
        asked.with(|asked| match asked {
            Some(leaving) => Phrase::new()
                .text("Leave ")
                .quoted(be_lib_quoted_name::quotable_name(&leaving.name))
                .text("?"),
            None => Phrase::new(),
        })
    });
    let question = create_memo(move || {
        let within = asked.with(|asked| asked.as_ref().and_then(|it| it.within.clone()));
        let from = match within {
            Some(within) => Phrase::new()
                .text("You will no longer see it, in ")
                .quoted(be_lib_quoted_name::quotable_name(&within))
                .text(", or anything inside it"),
            None => Phrase::new().text("You will no longer see it or anything inside it"),
        };
        from.text(
            ", unless someone shares it with you again. Whoever can edit it gives it new keys.",
        )
    });
    let busy = create_memo(move || asked.with(|asked| asked.as_ref().is_some_and(|it| it.busy)));
    let refused = create_memo(move || asked.with(|asked| asked.as_ref()?.refused.clone()));
    let leave = move || {
        if let Some(block) = asked.with_untracked(|asked| asked.as_ref().map(|it| it.block)) {
            ask_core(CoreCommand::ConfirmLeave(block));
        }
    };
    view! {
        <Frame width=Length::FILL>
            <DialogBody
                kind=DialogKind::Alert
                title={title}
                id="host.leave"
                actions={vec![
                    DialogAction::destructive("Leave", leave).busy(busy),
                    DialogAction::cancel("Stay"),
                ]}
                on_dismiss={move || done.call(Closed::Dismissed)}
            >
                <DialogMessage text={question} />
                <Show value={refused}>|refused: ReadSignal<String>|
                    <Text style=TextStyle::CAPTION @test_id="host.leave.refused">{refused}</Text>
                </Show>
            </DialogBody>
        </Frame>
    }
}

/// Who a card names, as be-host words it: their name and email, or what they gave.
pub(super) fn card_named(card: &ContactCard) -> String {
    match (card.name.trim().is_empty(), card.email.is_empty()) {
        (_, true) => card.name.clone(),
        (true, false) => format!("{} ({})", card.email, card.email),
        (false, false) => format!("{} ({})", card.name, card.email),
    }
}

/// The person's contacts: each with Remove, which asks first over the list; a contact link to make,
/// which comes back once as `make-secret`'s answer and shows in the list, to copy; and a pasted
/// contact link to open, handed over as a secret and cleared, then who it is from, asked over the
/// list, to connect with or not. While a contact link is being made it stays open, as the agents
/// do.
#[component]
pub(super) fn ContactsDialog(
    core: Signal<RootView>,
    link: Signal<Option<Held>>,
    pending: Signal<bool>,
    ask: Callback<SecretCommand>,
    done: Callback<Closed>,
) -> NodeId {
    let area = create_memo(move || core.with(|view| view.stack.contacts.clone()));
    let contacts = create_memo(move || area.with(|area| area.contacts.clone()));
    let busy = create_memo(move || pending.get() || area.with(|area| area.busy));
    let error = create_memo(move || area.with(|area| area.error.clone()));
    let offer = create_memo(move || {
        area.with(|area| {
            area.offered
                .as_ref()
                .map(|card| format!("Connect with {}?", card_named(card)))
        })
    });
    let offered = create_memo(move || offer.with(Option::is_some));
    let offer = create_memo(move || offer.get().unwrap_or_default());
    let connected = create_memo(move || {
        area.with(|area| {
            area.connected
                .as_ref()
                .map(|card| format!("You and {} are now contacts.", card_named(card)))
        })
    });
    let removing = create_signal(None::<[u8; 16]>);
    let asked = create_memo(move || {
        let account = removing.get()?;
        contacts.with(|contacts| contacts.iter().find(|it| it.account == account).cloned())
    });
    let asks = create_memo(move || asked.with(Option::is_some));
    let question = create_memo(move || {
        asked.with(|asked| {
            let name = asked.as_ref().map(contact_named).unwrap_or_default();
            format!("Remove {name}? Whatever you and they have shared with each other is unshared.")
        })
    });
    // The link it made, while it shows: the one copy it keeps beside the link itself.
    let made = create_memo(move || {
        link.with(|link| link.as_ref().and_then(Held::link).map(str::to_owned))
    });
    // Shown as typed, and a secret all the same.
    takes_secret(create_memo(|| true));
    let pasted = create_signal(String::new());
    let cannot_open = create_memo(move || busy.get() || pasted.with(|it| it.trim().is_empty()));
    let open_link = move || {
        // The link is a bearer secret: shown as typed, it leaves the field as it is handed over.
        let typed = pasted.get_untracked();
        pasted.set(String::new());
        if !typed.trim().is_empty() {
            ask_core(CoreCommand::OpenContactLink(Password::from(typed)));
        }
    };
    on_key(
        KeyAt::Node(component_node()),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let closes = event
                .press()
                .is_some_and(|press| press.pressed && !press.repeat && press.key == Key::Escape);
            // While a contact link is being made it stays open, so the link reaches the
            // person rather than live and unheld.
            if closes && !pending.get_untracked() {
                match asks.get_untracked() {
                    true => removing.set(None),
                    false => done.call(Closed::Dismissed),
                }
            }
            closes
        },
    );
    view! {
        <Frame width=Length::FILL>
            <List spacing=Space::None>
                <DialogBody
                    title=CONTACTS_TITLE
                    id="host.contacts"
                    actions={vec![
                        DialogAction::primary("New contact link", move || ask.call(SecretCommand::ContactLink))
                            .busy(busy)
                            .disabled(move || pending.get())
                            .named("new-link"),
                    ]}
                    on_dismiss={move || if !pending.get_untracked() { done.call(Closed::Dismissed) }}
                >
                    <List spacing=Space::Md>
                        <Text style=TextStyle::CAPTION>
                            "You can share only with your contacts. Someone becomes one when you send them a contact link yourself, through an app you trust, and they open it, or when they send you theirs."
                        </Text>
                        <ForEach
                            value={contacts}
                            key={|contact: &ContactRow| contact.account}
                            fallback={|| view! {
                                <EmptyState title="No contacts yet." />
                            }}
                        >|contact: ReadSignal<ContactRow>| {
                            let account = contact.with_untracked(|contact| contact.account);
                            let name = create_memo(move || contact.with(|it| it.name.clone()));
                            let detail = create_memo(move || contact.with(contact_detail));
                            view! {
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Md
                                >
                                    <ListItem grow=1.0>
                                        <List spacing=Space::Xs2>
                                            <Text>{name}</Text>
                                            <Text style=TextStyle::CAPTION>{detail}</Text>
                                        </List>
                                    </ListItem>
                                    <Toolbar>||
                                        <Button
                                            icon_only=true
                                            glyph=ICON_TRASH
                                            label="Remove contact"
                                            on_click={move || removing.set(Some(account))}
                                        />
                                    </Toolbar>
                                </List>
                            }
                        }</ForEach>
                        <beui::styled::Dialog
                            open={asks}
                            kind=DialogKind::Alert
                            title=REMOVE_CONTACT_TITLE
                            id="host.contacts.remove"
                            actions={vec![
                                DialogAction::destructive("Remove", move || {
                                    if let Some(contact) = asked.get_untracked() {
                                        ask_core(CoreCommand::RemoveContact(contact.account));
                                    }
                                    removing.set(None);
                                }),
                                DialogAction::cancel("Keep"),
                            ]}
                            on_dismiss={move || removing.set(None)}
                        >
                            <DialogMessage text={question} />
                        </beui::styled::Dialog>
                        <Show value={made}>|made: ReadSignal<String>|
                            <List spacing=Space::Sm>
                                <Text color=TextColor::Muted @test_id={"host.contacts.link-help"}>
                                    "Send this link yourself, through an app you trust, to the one person you want to connect with. It works once, and it is shown only once."
                                </Text>
                                <TextInput
                                    value={Binding::new(made, Callback::empty())}
                                    label="Contact link"
                                    copyable=true
                                    @test_id={"host.contacts.link"}
                                />
                            </List>
                        </Show>
                        <Text style=TextStyle::CAPTION>"Open a contact link someone sent you"</Text>
                        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                            <ListItem grow=1.0>
                                <TextInput
                                    value={pasted}
                                    label="Contact link"
                                    @test_id={"host.contacts.paste"}
                                    on_submit={move |_: String| open_link()}
                                />
                            </ListItem>
                            <Button
                                label="Open"
                                disabled={cannot_open}
                                @test_id={"host.contacts.open"}
                                on_click={open_link}
                            />
                        </List>
                        <beui::styled::Dialog
                            open={offered}
                            kind=DialogKind::Alert
                            title="Connect?"
                            id="host.contacts.offered"
                            actions={vec![
                                DialogAction::primary("Connect", || ask_core(CoreCommand::AcceptContact))
                                    .busy(busy)
                                    .named("accept"),
                                DialogAction::cancel("Cancel"),
                            ]}
                            on_dismiss={|| ask_core(CoreCommand::ForgetContactLink)}
                        >
                            <DialogMessage @test_id={"host.contacts.offer"} text={offer} />
                        </beui::styled::Dialog>
                        <Show value={connected}>|connected: ReadSignal<String>|
                            <Text color=TextColor::Muted>{connected}</Text>
                        </Show>
                        <be_root_accounts_ui::ErrorText text={error} />
                    </List>
                </DialogBody>
            </List>
        </Frame>
    }
}

/// A contact's name, or their email if they gave none, as be-host names them.
fn contact_named(contact: &ContactRow) -> String {
    match contact.name.trim().is_empty() {
        true => contact.email.clone(),
        false => contact.name.clone(),
    }
}

/// A contact's email, and whether their key is confirmed and how the server's record of it
/// differed, in be-host's words.
pub(super) fn contact_detail(contact: &ContactRow) -> String {
    let email = &contact.email;
    match (contact.verified, &contact.mismatch) {
        (true, Some(ContactMismatch::Older)) => format!(
            "{email}. The server sent an older key for them than this device has; it keeps the newer one."
        ),
        (true, Some(ContactMismatch::Unreadable)) => format!(
            "{email}. The server's copy of this contact can't be read here, so this device keeps the one it had. If you took a new recovery phrase on another device, this one needs it too."
        ),
        (true, None) => email.clone(),
        (false, _) if email.is_empty() => "Not confirmed yet".to_owned(),
        (false, _) => format!("{email}, not confirmed yet"),
    }
}

/// What a share link opens: the block, where, what it lets the person do, and whether they join its organization as a guest.
pub(super) fn share_offered(preview: &SharePreview) -> String {
    let can = match preview.access {
        ShareAccess::Edit => "view and edit it",
        ShareAccess::Join => "join it while someone hosts it",
        ShareAccess::View => "view it",
    };
    let organization = share_organization(preview);
    let guest = match preview.guest {
        true => format!(
            " You will join {organization} as a guest: you see only what links share with you there."
        ),
        false => String::new(),
    };
    format!(
        "Open {} in {organization}? You can {can}.{guest}",
        share_named(preview)
    )
}

/// A shared block's name as one line, cut short, in quotes; its maker's words.
pub(super) fn share_named(preview: &SharePreview) -> String {
    let name: String = preview
        .name
        .split(|character: char| character.is_whitespace() || character.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    match name.chars().count() {
        0 => "The block".to_owned(),
        count if count > 60 => format!("“{}…”", name.chars().take(60).collect::<String>()),
        _ => format!("“{name}”"),
    }
}

pub(super) fn share_organization(preview: &SharePreview) -> String {
    match preview.organization.trim().is_empty() {
        true => "its organization".to_owned(),
        false => preview.organization.clone(),
    }
}

/// Opening a share link someone sent: the pasted link, handed over as a secret and cleared; then
/// what it shares, asked over the dialog, to open or not (Cancel, or Escape, goes back to the
/// link); then what it opened.
#[component]
pub(super) fn ShareLinkDialog(core: Signal<RootView>, done: Callback<Closed>) -> NodeId {
    let area = create_memo(move || core.with(|view| view.stack.share_links.clone()));
    let busy = create_memo(move || area.with(|area| area.busy));
    let error = create_memo(move || area.with(|area| area.error.clone()));
    let offer = create_memo(move || area.with(|area| area.offered.as_ref().map(share_offered)));
    let offered = create_memo(move || offer.with(Option::is_some));
    let opened = create_memo(move || {
        area.with(|area| {
            area.opened.as_ref().map(|preview| {
                format!(
                    "{} is open to you: you find it under Shared with me in {}.",
                    share_named(preview),
                    share_organization(preview)
                )
            })
        })
    });
    let offer = create_memo(move || offer.get().unwrap_or_default());
    // Shown as typed, and a secret all the same.
    takes_secret(create_memo(|| true));
    let pasted = create_signal(String::new());
    let cannot_open = create_memo(move || busy.get() || pasted.with(|it| it.trim().is_empty()));
    let open_link = move || {
        let typed = pasted.get_untracked();
        pasted.set(String::new());
        if !typed.trim().is_empty() {
            ask_core(CoreCommand::OpenShareLink(Password::from(typed)));
        }
    };
    view! {
        <Frame width=Length::FILL>
            <DialogBody
                title=SHARE_LINK_TITLE
                id="host.share-link"
                on_dismiss={move || done.call(Closed::Dismissed)}
            >
                <List spacing=Space::Md>
                    <Text style=TextStyle::CAPTION>
                        "Someone shared a block with you by a link. Opening it gives your account what the link grants, and makes no one your contact."
                    </Text>
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                        <ListItem grow=1.0>
                            <TextInput
                                value={pasted}
                                label="Share link"
                                focused=true
                                @test_id={"host.share-link.paste"}
                                on_submit={move |_: String| open_link()}
                            />
                        </ListItem>
                        <Button
                            label="Open"
                            disabled={cannot_open}
                            @test_id={"host.share-link.open"}
                            on_click={open_link}
                        />
                    </List>
                    <Show value={busy}>
                        <Progress width=INLINE_PROGRESS_WIDTH />
                    </Show>
                    <beui::styled::Dialog
                        open={offered}
                        kind=DialogKind::Alert
                        title="Open this block?"
                        id="host.share-link.offered"
                        actions={vec![
                            DialogAction::primary("Open", || ask_core(CoreCommand::AcceptShareLink))
                                .busy(busy)
                                .named("accept"),
                            DialogAction::cancel("Cancel"),
                        ]}
                        on_dismiss={|| ask_core(CoreCommand::ForgetShareLink)}
                    >
                        <DialogMessage @test_id={"host.share-link.offer"} text={offer} />
                    </beui::styled::Dialog>
                    <Show value={opened}>|opened: ReadSignal<String>|
                        <Text color=TextColor::Muted @test_id={"host.share-link.opened"}>
                            {opened}
                        </Text>
                    </Show>
                    <be_root_accounts_ui::ErrorText text={error} />
                </List>
            </DialogBody>
        </Frame>
    }
}

/// A member's email and role, in words.
pub(super) fn member_detail(member: &MemberRow) -> String {
    let role = match &member.role {
        MemberRole::Administrator => "Administrator",
        MemberRole::Editor => "Editor",
        MemberRole::Guest => "Guest",
    };
    match (member.agent, member.email.is_empty()) {
        (true, _) => format!("{}, agent", member.email),
        (false, true) => role.to_owned(),
        (false, false) => format!("{}, {role}", member.email),
    }
}

/// The organization's agents: each with Remove, and a name to make one by, whose credentials
/// come back once, as the answer to the request that made it (`ask`, `make-secret`): shown in
/// the list's place, each field with its own Copy, with Done, which closes it. They are held
/// only while they show.
#[component]
pub(super) fn AgentsDialog(
    core: Signal<RootView>,
    made: Signal<Option<Held>>,
    pending: Signal<bool>,
    ask: Callback<SecretCommand>,
    done: Callback<Closed>,
) -> NodeId {
    let area = create_memo(move || core.with(|view| view.stack.agents.clone()));
    let agents = create_memo(move || area.with(|area| area.agents.clone()));
    // Busy while the host lists, makes or removes them, as be-host's and the other lists are.
    let busy = create_memo(move || pending.get() || area.with(|area| area.busy || !area.listed));
    // Whether the host has answered with its list: until it has, an empty one says nothing.
    let listed = create_memo(move || area.with(|area| area.listed));
    let error = create_memo(move || area.with(|area| area.error.clone()));
    let showing =
        create_memo(move || made.with(|made| made.as_ref().and_then(Held::agent).is_some()));
    let listing = create_memo(move || !showing.get());
    let name = create_signal(String::new());
    let create = move || {
        let named = name.get_untracked().trim().to_owned();
        if !named.is_empty() && !pending.get_untracked() {
            name.set(String::new());
            ask.call(SecretCommand::CreateAgent(named));
        }
    };
    // What it shows and copies of the credentials: the bundle a program reads from
    // BE3_AGENT_CREDENTIALS, which the host encodes, the one copy it keeps beside them.
    let heading = create_memo(move || {
        made.with(|made| {
            let name = made.as_ref().and_then(Held::agent).map(|agent| agent.name.clone());
            format!(
                "Copy these secret credentials for {}. They are shown only once. Set BE3_AGENT_CREDENTIALS to this value, then share a workspace or blocks with the agent.",
                name.unwrap_or_default()
            )
        })
    });
    // Whether the agent's proxy supplies its token: which of the host's two bundles shows.
    let proxy = create_signal(false);
    let credentials = create_memo(move || {
        let proxy = proxy.get();
        made.with(|made| {
            made.as_ref()
                .and_then(Held::agent)
                .and_then(|agent| match proxy {
                    true => agent.proxy_bundle.as_str(),
                    false => agent.bundle.as_str(),
                })
                .unwrap_or_default()
                .to_owned()
        })
    });
    // be-host's instructions for a proxy, naming the build's default server as the example
    // while the host says which it is.
    let proxy_rule = create_memo(move || {
        let example = core.with(|view| {
            view.stack
                .default_server
                .as_ref()
                .map(|server| format!(" ({} for {})", server.url, server.name))
                .unwrap_or_default()
        });
        format!(
            "Add a proxy rule for the server in these credentials{example}. Set its Authorization header to the value below and keep it outside the agent container. If a gateway secret is required, add Be3-Gateway-Authorization: Bearer <gateway secret> as a separate rule."
        )
    });
    let header = create_memo(move || {
        made.with(|made| {
            made.as_ref()
                .and_then(Held::agent)
                .and_then(|agent| agent.proxy_header.as_str())
                .unwrap_or_default()
                .to_owned()
        })
    });
    // While an agent is being made it stays open, so its credentials, which cannot be had
    // again, reach the person: its close button waits for the answer, and so does the root for
    // Escape and the scrim (`Dialog::holds_while_pending`).
    // The organization it makes agents in, while one is open: no line while none is.
    let organization = create_memo(move || {
        core.with(|view| {
            view.stack
                .organization
                .as_ref()
                .map(|organization| format!("Organization: {organization}"))
        })
    });
    let title = create_memo(move || match showing.get() {
        true => Phrase::from("Agent credentials"),
        false => Phrase::from(AGENTS_TITLE),
    });
    let dismiss = move || {
        if !pending.get_untracked() {
            done.call(Closed::Dismissed);
        }
    };
    view! {
        <Frame width=Length::FILL>
            <DialogBody
                title={title}
                id="host.agents"
                actions={vec![
                    DialogAction::primary("Add agent", create)
                        .busy(busy)
                        .disabled(move || pending.get() || name.with(|name| name.trim().is_empty()))
                        .shown(listing)
                        .named("add"),
                    DialogAction::cancel("Done").shown(showing),
                ]}
                on_dismiss={dismiss}
            >
                <Show value={listing}>
                    <List spacing=Space::Md>
                        <Show value={organization}>|organization: ReadSignal<String>|
                            <Text style=TextStyle::CAPTION>{organization}</Text>
                        </Show>
                        <Text style=TextStyle::CAPTION>
                            "An agent is an account for a program, such as a coding agent. It sees only the blocks you share with it. Share a workspace or blocks with it from this device after setup. This list shows the agents you created."
                        </Text>
                        <ForEach
                            value={agents}
                            key={|agent: &AgentRow| agent.account}
                            fallback={move || view! {
                                <Show value={listed}>
                                    <EmptyState title="No agents yet." />
                                </Show>
                            }}
                        >|agent: ReadSignal<AgentRow>| {
                            let account = agent.with_untracked(|agent| agent.account);
                            let label = create_memo(move || agent.with(|agent| agent.name.clone()));
                            view! {
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Md
                                >
                                    <ListItem grow=1.0>
                                        <Text overflow=Overflow::Ellipsis>{label}</Text>
                                    </ListItem>
                                    <Toolbar>||
                                        <Button
                                            icon_only=true
                                            glyph=ICON_TRASH
                                            label="Remove agent"
                                            disabled={busy}
                                            on_click={move || ask_core(CoreCommand::RemoveAgent(account))}
                                        />
                                    </Toolbar>
                                </List>
                            }
                        }</ForEach>
                        <Text style=TextStyle::CAPTION>"Name"</Text>
                        <TextInput
                            value={name}
                            label="Agent name"
                            @test_id={"host.agents.name"}
                            on_submit={move |_: String| create()}
                        />
                        <be_root_accounts_ui::ErrorText text={error} />
                    </List>
                </Show>
                <Show value={showing}>
                    <List spacing=Space::Sm>
                        <Text color=TextColor::Muted @test_id={"host.agents.credentials-help"}>
                            {heading}
                        </Text>
                        <Checkbox
                            label="Account token supplied by proxy"
                            checked={proxy}
                            @test_id={"host.agents.proxy"}
                        />
                        <Show value={proxy}>
                            <List spacing=Space::Sm>
                                <Text color=TextColor::Muted>{proxy_rule}</Text>
                                <TextInput
                                    value={Binding::new(header, Callback::empty())}
                                    label="Proxy Authorization header"
                                    copyable=true
                                    @test_id={"host.agents.header"}
                                />
                            </List>
                        </Show>
                        <TextInput
                            value={Binding::new(credentials, Callback::empty())}
                            label="Agent credentials"
                            copyable=true
                            @test_id={"host.agents.credentials"}
                        />
                    </List>
                </Show>
            </DialogBody>
        </Frame>
    }
}

/// How an invitation stands, who made it and when, in words.
pub(super) fn invitation_title(row: &InvitationRow) -> String {
    let state = match row.state {
        InvitationState::Waiting => "Waiting",
        InvitationState::Opened => "Opened",
        InvitationState::Accepted => "Accepted",
        InvitationState::Expired => "Expired",
        InvitationState::Revoked => "Revoked",
    };
    let made = format!("{state} · made by {} on {}", row.inviter, date(row.created));
    match (&row.state, &row.accepter, row.ended) {
        (InvitationState::Accepted, Some(by), Some(on)) => {
            format!("{made} · by {by} on {}", date(on))
        }
        (InvitationState::Revoked, _, Some(on)) => format!("{made} · revoked {}", date(on)),
        _ => format!("{made} · expires {}", date(row.expires)),
    }
}

/// A day in UTC, from milliseconds since the epoch, as `2026-11-15`.
pub(super) fn date(milliseconds: i64) -> String {
    let days = milliseconds.div_euclid(86_400_000);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}")
}

/// An unsent block's name, or what the root calls one with none.
pub(super) fn edit_name(edit: &UnsentEdit) -> String {
    named(edit.name.as_ref())
}

fn named(name: Option<&String>) -> String {
    name.cloned().unwrap_or_else(|| "Untitled".to_owned())
}

/// Why a block's edits went unsent, and how many never became a commit, in words.
pub(super) fn edit_detail(edit: &UnsentEdit) -> String {
    let why = match (&edit.aside, edit.offerable) {
        (Some(SetAside::Refused(refusal)), _) => {
            let why = match refusal {
                Refusal::OverQuota => "it would go over a limit",
                Refusal::Invalid => "it could not take it as it is",
                Refusal::Policy => "your organization does not allow it",
                Refusal::NotPermitted => "you may not make it there",
                Refusal::Unexplained => "it would not say why",
            };
            format!("The server refused it: {why}")
        }
        (Some(SetAside::KeyOutdated), _) => {
            "It was locked offline with a key someone who lost access may hold, so it was not sent".to_owned()
        }
        (Some(SetAside::Withheld), _) => {
            "The server did not show who may see it now, so it could not be locked again: restore it later to send it".to_owned()
        }
        (Some(SetAside::Misplaced), _) => {
            "It was locked offline under a folder it is not really in: discard it to go on editing".to_owned()
        }
        (Some(SetAside::Uncombined), _) => {
            "It could not be combined with others' changes without counting some edits twice. Restoring it may not help: if this device still cannot tell which edits those are, it is set aside again".to_owned()
        }
        (Some(SetAside::Entries), true) => {
            "Something written in it could not be sent: open it to send it again".to_owned()
        }
        (Some(SetAside::Entries), false) => {
            "Something written in it could not be sent, and you cannot write in it now".to_owned()
        }
        (Some(SetAside::Damaged), _) => {
            "A change to it is damaged on this device, so neither that nor what was changed since can be sent: discard it to go on".to_owned()
        }
        (None, true) => "You can edit it again".to_owned(),
        (None, false) => "You cannot edit it now".to_owned(),
    };
    let of = |count: u32, one: &str, more: &str| match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        count => Some(format!("{count} {more}")),
    };
    let counted = [
        Some(why),
        of(edit.made_in, "file made in it", "files made in it"),
        of(edit.kept_edits, "unsaved edit", "unsaved edits"),
        of(edit.entries, "unsent message", "unsent messages"),
    ];
    counted.into_iter().flatten().collect::<Vec<_>>().join(". ")
}

/// Whether restoring sends `edit` again: what was written in it only its app sends again, and what
/// is damaged nothing does.
fn restorable(edit: &UnsentEdit) -> bool {
    let sends = !matches!(edit.aside, Some(SetAside::Entries | SetAside::Damaged));
    edit.offerable && sends
}

/// What the person is asked before `edit` is discarded: a file the server never had goes with those
/// made in it, which says how many go, and which where they are up to three.
fn discard_question(edit: &UnsentEdit) -> String {
    let name = edit_name(edit);
    let made: Vec<String> = (edit.made_in_names.iter())
        .map(|name| named(name.as_ref()))
        .collect();
    let files = match (edit.made_in, made.as_slice()) {
        (0, _) if edit.unmade => {
            return format!(
                "Discard {name}? This file was never sent, so it is deleted, and cannot be brought back."
            );
        }
        (0, _) => {
            let unsent = discarded(edit, &name);
            return format!(
                "Discard {unsent}? This is kept only on this device, and cannot be brought back."
            );
        }
        (1, [one]) => format!("{name} and {one}"),
        (2, [one, other]) => format!("{name}, {one} and {other}"),
        (more, _) => format!("{name} and the {more} files made in it"),
    };
    let count = edit.made_in.saturating_add(1);
    format!(
        "Discard {files}? These {count} files were never sent, so they are deleted, and cannot be brought back."
    )
}

/// What discarding `edit`, of a block the server has, lets go of, in words.
fn discarded(edit: &UnsentEdit, name: &str) -> String {
    match (&edit.aside, edit.entries) {
        (Some(SetAside::Entries), _) => format!("what was written in {name} but not sent"),
        (Some(SetAside::Damaged), _) => format!("everything changed in {name} that was not sent"),
        (_, 0) => format!("the edits to {name}"),
        _ => format!("the edits to {name}, and what was written in it but not sent"),
    }
}
