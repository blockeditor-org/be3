use be_lib_window_system::clip::Clip;
use be_sdk_beui::beui::icons::{ICON_COPY, ICON_PENCIL, ICON_REPLY, ICON_STICKER, ICON_TRASH};
use be_sdk_beui::beui::{Key, KeyPhase};

use super::*;

/// What can be done with a message: the same from its bar and its menu.
#[derive(Clone, Copy)]
struct Acts {
    chat: Chat,
    log: Memo<ChatLog>,
    me: Uuid,
    composer: Composer,
    key: RowKey,
    /// Its place, where it is in the log: only there does it take a reply, a reaction, an edit or
    /// a deletion.
    logged: Option<u64>,
    mine: Memo<bool>,
    body: Memo<String>,
}

impl Acts {
    fn says(&self) -> bool {
        self.body.with_untracked(|body| !body.is_empty())
    }

    fn reply(&self) {
        if let Some(seq) = self.logged {
            self.composer.reply(seq);
        }
    }

    fn react(&self, reaction: &str) {
        if let Some(seq) = self.logged {
            toggle_reaction(self.chat, self.log, self.me, seq, reaction);
        }
    }

    /// Whether this account reacted to it with `reaction`.
    fn reacted(&self, reaction: &str) -> bool {
        self.logged.is_some_and(|seq| {
            let held = self
                .log
                .with_untracked(|log| log.reaction(seq, self.me, reaction));
            held.is_some_and(|(_, kept)| kept)
        })
    }

    fn copy(&self) {
        copy(Clip::text(self.body.get_untracked()));
    }

    fn edit(&self) {
        if let Some(seq) = self.logged {
            self.composer.edit(seq, self.body.get_untracked());
        }
    }

    fn delete(&self) {
        let Some(seq) = self.logged else {
            return;
        };
        delete(self.chat, seq);
        if self.composer.editing.get_untracked() == Some(seq) {
            self.composer.end_edit();
        }
    }
}

#[component]
pub(super) fn MessageRow(
    chat: Chat,
    editor: Editor,
    me: Uuid,
    names: Names,
    key: RowKey,
    row: ReadSignal<Row>,
    composer: Composer,
    log: Memo<ChatLog>,
    attached: Attached,
) -> NodeId {
    let author = create_memo(move || names.inline(row.with(|row| row.author)));
    let time = create_memo(move || row.with(|row| row.spot.time.clone()));
    let body = create_memo(move || row.with(|row| row.body.clone()));
    let state = create_memo(move || row.with(|row| row.state.clone()));
    let gone = create_memo(move || matches!(state.get(), State::Deleted(_) | State::Removed));
    let has_body = create_memo(move || body.with(|body| !body.is_empty()));
    let acts = Acts {
        chat,
        log,
        me,
        composer,
        key,
        logged: match key {
            RowKey::Logged(seq) => Some(seq),
            RowKey::History(_) | RowKey::Kept(_) | RowKey::Refused(_) => None,
        },
        mine: create_memo(move || row.with(|row| row.mine)),
        body,
    };
    let after = create_memo(move || match state.get() {
        State::Sending => "Sending",
        _ if row.with(|row| row.edited) => "edited",
        _ => "",
    });
    let said = create_memo(move || {
        let said = format!("{}, {}: {}", author.get(), time.get(), body.get());
        // What the line over its run says to the eye.
        let (signed, arrived) = row.with(|row| (row.state.said(), row.spot.arrived.clone()));
        let signed = signed.map(|(signed, _)| signed.to_owned());
        let after = Some(after.get().to_owned()).filter(|after| !after.is_empty());
        let notes = [signed, arrived, after].into_iter().flatten();
        notes.fold(said, |said, note| format!("{said}, {note}"))
    });
    let menu = move || {
        let start = match acts.says() {
            true => format!(": {}", excerpt(&body.get_untracked())),
            false => String::new(),
        };
        let caption = format!(
            "{}, {}{start}",
            author.get_untracked(),
            time.get_untracked()
        );
        let caption = view! {
            <MenuCaption label={caption} />
        };
        view! {
            {caption}
            <MessageMenu acts />
        }
    };
    view! {
        <ToolRow
            item_key={key}
            label={said}
            acts={move || !gone.get() && (acts.logged.is_some() || has_body.get())}
            menu={menu}
            tools={move || view! {
                <MessageTools acts time />
            }}
            @test_id={format!("chat.message.{key}")}
        >
            <MessageContent editor names row acts attached after gone />
        </ToolRow>
    }
}

/// The line over a run: who wrote it, when, and what there is to say of who signed it and of when
/// it came. Over the first of a day, that day.
#[component]
pub(super) fn RunHead(names: Names, key: RowKey, row: ReadSignal<Row>) -> NodeId {
    let day = create_memo(move || row.with(|row| row.spot.day.clone()));
    let account = create_memo(move || row.with(|row| row.author));
    let unverified = create_memo(move || names.unverified(account.get()));
    // A name the server gave says so already; one note is enough for a key not verified too.
    let said = create_memo(move || {
        row.with(|row| row.state.said())
            .filter(|(said, _)| *said != NOT_VERIFIED || !unverified.get())
    });
    let who = create_memo(move || names.name(account.get()));
    let notes = create_memo(move || {
        let unverified = unverified.get().then(|| "unverified name".to_owned());
        row.with(|row| {
            let notes = [
                Some(row.spot.time.clone()),
                unverified,
                row.spot.arrived.clone(),
            ];
            notes
                .into_iter()
                .flatten()
                .map(|note| format!("  {note}"))
                .collect::<String>()
        })
    });
    let signed = create_memo(move || {
        said.get()
            .map(|(said, _)| format!("  {said}"))
            .unwrap_or_default()
    });
    view! {
        <List spacing=Space::None>
            <Show value={day}>|day: ReadSignal<String>|
                <Frame padding={LINE_PADDING.top(Space::Lg)}>
                    <LogLine label={day} />
                </Frame>
            </Show>
            <Frame
                padding={Padding::horizontal(Space::Md).top(Space::Lg)}
                @test_id={format!("chat.head.{key}")}
            >
                <Text size=TextSize::Detail color=TextColor::Muted>
                    <Span
                        size=TextSize::Body
                        weight=Weight::Semibold
                        color={move || match row.with(|row| row.mine) {
                            true => TextColor::Accent,
                            false => TextColor::Default,
                        }}
                    >
                        {who}
                    </Span>
                    {notes}
                    <Span color={move || said.get().map_or(TextColor::Muted, |(_, color)| color)}>
                        {signed}
                    </Span>
                </Text>
            </Frame>
        </List>
    }
}

#[component]
fn MessageContent(
    editor: Editor,
    names: Names,
    row: ReadSignal<Row>,
    acts: Acts,
    attached: Attached,
    after: Memo<&'static str>,
    gone: Memo<bool>,
) -> NodeId {
    let Acts {
        chat, key, body, ..
    } = acts;
    let state = create_memo(move || row.with(|row| row.state.clone()));
    let pending = create_memo(move || gone.get() || matches!(state.get(), State::Sending));
    let quote =
        create_memo(move || row.with(|row| row.reply.as_ref().map(|quote| names.quote(quote))));
    let attachments = create_memo(move || row.with(|row| row.attachments.clone()));
    let has_attachments = create_memo(move || attachments.with(|ids| !ids.is_empty()));
    let attachment = move |id: Uuid| {
        view! {
            <Attachment
                editor
                id
                attached
                @test_id={format!("chat.message.{key}.attachment.{id}")}
            />
        }
    };
    // A message of attachments alone has no line of text.
    let has_line =
        create_memo(move || body.with(|body| !body.is_empty()) || !after.get().is_empty());
    let trailing = create_memo(move || match after.get() {
        "" => String::new(),
        after if body.with(String::is_empty) => after.to_owned(),
        after => format!("  {after}"),
    });
    let failed = create_memo(move || matches!(state.get(), State::NotSent(..)));
    let undone = create_memo(move || row.with(|row| row.undone.clone()));
    let undone_text =
        create_memo(move || undone.with(|undone| undone.as_ref().map(|(said, _)| said.clone())));
    let dismiss = move || {
        if let Some((_, tokens)) = undone.get_untracked() {
            for token in tokens {
                chat.dismiss_refused(token);
            }
        }
    };
    // A message the server refused is sent again as a new one, or given up; either way the
    // one that failed goes.
    let let_go = move |again: bool| {
        let State::NotSent(_, token) = state.get_untracked() else {
            return;
        };
        if again {
            let entry = chat.with_refused(|refused| {
                for (refused, bytes, _) in refused {
                    if refused == token {
                        return ChatEntry::decode(bytes);
                    }
                }
                None
            });
            if let Some(entry) = entry {
                send_message(chat, acts.log, acts.me, entry);
            }
        }
        chat.dismiss_refused(token);
    };
    let reactions = create_memo(move || {
        row.with(|row| {
            row.reactions
                .iter()
                .map(|reacted| reacted.reaction.clone())
                .collect::<Vec<String>>()
        })
    });
    let reacted = create_memo(move || reactions.with(|reactions| !reactions.is_empty()));
    let pill = move |reaction: String| {
        view! {
            <ReactionPill row acts reaction />
        }
    };
    view! {
        <List spacing=Space::Xs>
            <Show value={quote}>|quote: ReadSignal<String>|
                <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>
                    <Icon glyph=ICON_REPLY />
                    " "
                    {quote}
                </Text>
            </Show>
            <Show value={has_line}>
                <Text
                    color={move || match pending.get() {
                        true => TextColor::Muted,
                        false => TextColor::Default,
                    }}
                >
                    {body}
                    <Span size=TextSize::Detail color=TextColor::Muted>{trailing}</Span>
                </Text>
            </Show>
            <Show value={has_attachments}>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=Space::Lg
                    wrap=true
                >
                    <ForEach value={attachments} view={attachment} />
                </List>
            </Show>
            <Show value={failed}>
                <Trouble said="Not sent" id={format!("chat.message.{key}.not_sent")}>
                    <TextButton
                        label="Send again"
                        size=TextSize::Detail
                        @test_id={format!("chat.message.{key}.retry")}
                        on_click={move || let_go(true)}
                    />
                    <TextButton
                        label="Discard"
                        size=TextSize::Detail
                        @test_id={format!("chat.message.{key}.discard")}
                        on_click={move || let_go(false)}
                    />
                </Trouble>
            </Show>
            <Show value={undone_text}>|said: ReadSignal<String>|
                <Trouble said id={format!("chat.message.{key}.undone")}>
                    <TextButton
                        label="Dismiss"
                        size=TextSize::Detail
                        @test_id={format!("chat.message.{key}.dismiss")}
                        on_click={dismiss}
                    />
                </Trouble>
            </Show>
            <Show value={reacted}>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=Space::Xs
                    wrap=true
                >
                    <ForEach value={reactions} view={pill} />
                </List>
            </Show>
        </List>
    }
}

/// What went wrong with a message, in one line with what can be done about it.
#[component]
fn Trouble(said: Prop<String>, id: String, children: Children<ListItem>) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Lg wrap=true>
            <Text style=TextStyle::CAPTION color=TextColor::Danger @test_id={id}>{said}</Text>
            {children}
        </List>
    }
}

/// How many reacted to a message alike, and, pressed, that this account did.
#[component]
fn ReactionPill(row: ReadSignal<Row>, acts: Acts, reaction: String) -> NodeId {
    let name = reaction.clone();
    let id = format!("chat.message.{}.reaction.{reaction}", acts.key);
    let held = create_memo(move || {
        row.with(|row| {
            row.reactions
                .iter()
                .find(|reacted| reacted.reaction == name)
                .map(|reacted| (reacted.count, reacted.mine))
                .unwrap_or_default()
        })
    });
    let count = create_memo(move || held.get().0.to_string());
    let pressed = create_memo(move || held.get().1);
    let glyph = be_sdk_beui::beui::icons::named(&reaction);
    let said = REACTIONS
        .iter()
        .find(|(offered, _, _)| *offered == reaction)
        .map_or_else(|| reaction.clone(), |(_, _, said)| (*said).to_owned());
    let accessible = create_memo(move || {
        let mut node = Node::new(Role::Button);
        node.set_label(format!("{said}, {}", count.get()));
        node
    });
    view! {
        <ToggleChip
            label={count}
            glyph={glyph}
            pressed={Binding::new(pressed, move |_| acts.react(&reaction))}
            accessibility={accessible}
            @test_id={id}
        />
    }
}

/// The bar over a message pointed at: when it was written and what can be done with it, or, once
/// React was pressed, the reactions in their place.
#[component]
fn MessageTools(acts: Acts, time: Memo<String>) -> NodeId {
    let picking = create_signal(false);
    // The keyboard goes along into the reactions and back; the mouse's press moves no focus.
    let (to_reactions, to_react) = (create_signal(false), create_signal(false));
    let pick = move |picks: bool| {
        let along = focus_visible();
        to_reactions.set(picks && along);
        to_react.set(!picks && along);
        picking.set(picks);
    };
    let reaction = move |index: usize| {
        let (reaction, glyph, label) = REACTIONS[index];
        view! {
            <Button
                label
                glyph
                icon_only=true
                toggled={acts.reacted(reaction)}
                focus_request={move || index == 0 && to_reactions.get()}
                @test_id={format!("chat.message.{}.react.{reaction}", acts.key)}
                on_click={move || {
                    acts.react(reaction);
                    pick(false);
                }}
            />
        }
    };
    let bar = NodeRef::new();
    on_key(
        KeyAt::Node(bar),
        KeyPhase::Bubble,
        be_sdk_beui::beui::KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            let leaves = escaped && picking.get_untracked();
            if leaves {
                pick(false);
            }
            leaves
        },
    );
    let id = move |act: &str| format!("chat.message.{}.{act}", acts.key);
    let (logged, says) = (acts.logged.is_some(), acts.says());
    let own = logged && acts.mine.get_untracked();
    view! {
        <List spacing=Space::None @node_ref={&bar}>
            <Show
                value={picking}
                fallback={move || view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                        <Frame padding={Padding::horizontal(Space::Sm)}>
                            <Text style=TextStyle::CAPTION>{time}</Text>
                        </Frame>
                        <Toolbar label="Message">||
                            {logged.then(|| view! {
                                <Button
                                    label="Reply"
                                    glyph=ICON_REPLY
                                    icon_only=true
                                    @test_id={id("reply")}
                                    on_click={move || acts.reply()}
                                />
                                <Button
                                    label="React"
                                    glyph=ICON_STICKER
                                    icon_only=true
                                    focus_request={to_react}
                                    @test_id={id("react")}
                                    on_click={move || pick(true)}
                                />
                            })}
                            {says.then(|| view! {
                                <Button
                                    label="Copy text"
                                    glyph=ICON_COPY
                                    icon_only=true
                                    @test_id={id("copy")}
                                    on_click={move || acts.copy()}
                                />
                            })}
                            {(own && says).then(|| view! {
                                <Button
                                    label="Edit"
                                    glyph=ICON_PENCIL
                                    icon_only=true
                                    @test_id={id("edit")}
                                    on_click={move || acts.edit()}
                                />
                            })}
                            {own.then(|| view! {
                                <Button
                                    label="Delete"
                                    glyph=ICON_TRASH
                                    icon_only=true
                                    @test_id={id("delete")}
                                    on_click={move || acts.delete()}
                                />
                            })}
                        </Toolbar>
                    </List>
                }}
            >
                <Toolbar label="Reactions">||
                    <ForEach value={(0..REACTIONS.len()).collect::<Vec<_>>()} view={reaction} />
                </Toolbar>
            </Show>
        </List>
    }
}

/// What a finger held on a message opens, under who wrote it and when.
#[component]
fn MessageMenu(acts: Acts) -> Children<MenuItem> {
    let id = move |act: &str| format!("chat.message.{}.menu.{act}", acts.key);
    let logged = acts.logged.is_some();
    let own = logged && acts.mine.get_untracked();
    let says = acts.says();
    let reaction = move |index: usize| {
        let (reaction, glyph, label) = REACTIONS[index];
        view! {
            <MenuItem
                label
                glyph
                checked={Some(acts.reacted(reaction))}
                @test_id={id(&format!("react.{reaction}"))}
                on_click={move || acts.react(reaction)}
            />
        }
    };
    view! {
        {logged.then(|| view! {
            <MenuGrid columns={REACTIONS.len()}>
                <ForEach value={(0..REACTIONS.len()).collect::<Vec<_>>()} view={reaction} />
            </MenuGrid>
            <MenuItem
                label="Reply"
                glyph=ICON_REPLY
                @test_id={id("reply")}
                on_click={move || acts.reply()}
            />
        })}
        {says.then(|| view! {
            <MenuItem
                label="Copy text"
                glyph=ICON_COPY
                @test_id={id("copy")}
                on_click={move || acts.copy()}
            />
        })}
        {(own && says).then(|| view! {
            <MenuItem
                label="Edit"
                glyph=ICON_PENCIL
                @test_id={id("edit")}
                on_click={move || acts.edit()}
            />
        })}
        {own.then(|| view! {
            <MenuItem
                label="Delete"
                glyph=ICON_TRASH
                danger=true
                @test_id={id("delete")}
                on_click={move || acts.delete()}
            />
        })}
    }
}
