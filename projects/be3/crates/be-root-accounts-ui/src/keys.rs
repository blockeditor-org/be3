use beui::icons::ICON_COPY;
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Direction, NodeId};

use crate::ErrorText;
use crate::step::StepPage;

const WORDS_PER_COLUMN: usize = 6;

/// Whose keys these pages are about, as the server named the account when its sign-in was
/// approved: another person's, where they approved it, and then the page leads to another account.
#[component]
fn SignedInAs(who: Memo<String>) -> NodeId {
    let signed_in = create_memo(move || format!("Signed in as {}", who.get()));
    view! {
        <Text style=TextStyle::CAPTION @test_id="account.signed-in-as">{signed_in}</Text>
    }
}

/// The words that open an account's files where no other device of it does, to write down.
#[component]
pub fn RecoveryWords(
    who: Memo<String>,
    words: Memo<Vec<String>>,
    /// Whether they replace others, which leads `back` to.
    replacing: Memo<bool>,
    back: Callback<()>,
    on_switch: Callback<()>,
    on_copy: Callback<()>,
    on_written: Callback<()>,
) -> NodeId {
    let shown = create_memo(move || !words.with(Vec::is_empty));
    let title = create_memo(move || match replacing.get() {
        true => "Write down your new recovery words".to_owned(),
        false => "Write down your recovery words".to_owned(),
    });
    let columns = move || {
        let column = |column: usize| {
            create_memo(move || {
                words.with(|words| {
                    let numbered = words.iter().enumerate();
                    let of_column = numbered
                        .skip(column * WORDS_PER_COLUMN)
                        .take(WORDS_PER_COLUMN);
                    of_column
                        .map(|(index, word)| format!("{}. {word}", index + 1))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            })
        };
        view! {
            <List direction=Direction::Horizontal spacing=Space::Lg>
                <ListItem grow=1.0>
                    <Text size=TextSize::Name>{column(0)}</Text>
                </ListItem>
                <ListItem grow=1.0>
                    <Text size=TextSize::Name>{column(1)}</Text>
                </ListItem>
            </List>
        }
    };
    view! {
        <StepPage
            title
            actions={move || view! {
                <Button
                    label="I wrote them down"
                    role=ButtonRole::Primary
                    wide=true
                    disabled={move || !shown.get()}
                    @test_id="recovery.written"
                    on_click={on_written}
                />
                <Show
                    value={replacing}
                    fallback={move || view! {
                        <Button
                            label="Use a different account"
                            wide=true
                            @test_id="account.switch"
                            on_click={on_switch}
                        />
                    }}
                >
                    <Button label="Cancel" wide=true on_click={back} />
                </Show>
            }}
        >
            <Show value={move || !replacing.get()}>
                <SignedInAs who />
            </Show>
            <Text>
                <Span weight=Weight::Bold>"Nobody can recover these for you."</Span>
                " Without them or a signed-in device, you lose your files."
            </Text>
            <Show value={replacing}>
                <Text color=TextColor::Muted>
                    "Once you save these, your old words stop working, and your other devices ask to be unlocked again."
                </Text>
            </Show>
            <Card>
                <Show
                    value={shown}
                    fallback={|| view! {
                        <LoadingState label="Making your words" />
                    }}
                >
                    <List spacing=Space::Lg>
                        <SelectableText>{columns()}</SelectableText>
                        <List direction=Direction::Horizontal spacing=Space::None>
                            <Button
                                label="Copy"
                                glyph=ICON_COPY
                                @test_id="recovery.copy"
                                on_click={on_copy}
                            />
                        </List>
                    </List>
                </Show>
            </Card>
        </StepPage>
    }
}

/// Some of the words asked back, at `asked` places of the phrase, which shows that they were
/// written down. `error` names those that are not right, which stay to be put right.
#[component]
pub fn RecoveryCheck(
    asked: Memo<Vec<u32>>,
    typed: Vec<Signal<String>>,
    error: Memo<Option<String>>,
    busy: Memo<bool>,
    back: Callback<()>,
    on_done: Callback<()>,
) -> NodeId {
    // Shown as typed, and secrets all the same.
    takes_secret(create_memo(|| true));
    provide_secret_text();
    let words = typed.clone();
    let cannot = create_memo(move || {
        busy.get()
            || typed
                .iter()
                .any(|word| word.with(|word| word.trim().is_empty()))
    });
    let done = Callback::new(move |()| {
        if !cannot.get_untracked() {
            on_done.call(());
        }
    });
    view! {
        <StepPage
            title="Enter three recovery words"
            back={back}
            actions={move || view! {
                <Button
                    label="Done"
                    role=ButtonRole::Primary
                    wide=true
                    busy
                    disabled={cannot}
                    @test_id="recovery.done"
                    on_click={done}
                />
                <Button
                    label="Show words again"
                    wide=true
                    disabled={busy}
                    @test_id="recovery.again"
                    on_click={back}
                />
            }}
        >
            <Form on_submit={done}>
                {words.iter().copied().enumerate().map(|(index, word)| view! {
                    <WordField asked index word />
                }).collect::<Children<ListItem>>()}
            </Form>
            <ErrorText text={error} />
        </StepPage>
    }
}

/// The `index`th of the words asked back.
#[component]
fn WordField(asked: Memo<Vec<u32>>, index: usize, word: Signal<String>) -> NodeId {
    let label = create_memo(move || {
        let place = asked.with(|asked| asked.get(index).copied());
        format!("Word {}", place.unwrap_or_default())
    });
    view! {
        <Field label={label}>
            <TextInput value={word} label={label} focused={index == 0} />
        </Field>
    }
}

/// Opening the files of an account on a device that has none of its keys: with a device that has,
/// which is told the `code` shown here, or with the recovery words.
#[component]
pub fn UnlockPage(
    who: Memo<String>,
    code: Memo<Option<String>>,
    /// Whether a code is on its way.
    pending: Memo<bool>,
    error: Memo<Option<String>>,
    on_switch: Callback<()>,
    on_show_code: Callback<()>,
    on_hide_code: Callback<()>,
    on_unlock: Callback<String>,
) -> NodeId {
    // Shown as typed, and a secret all the same.
    takes_secret(create_memo(|| true));
    provide_secret_text();
    let words = create_signal(String::new());
    let cannot = create_memo(move || words.with(|words| words.trim().is_empty()));
    let unlock = Callback::new(move |()| {
        if !cannot.get_untracked() {
            // Kept as typed, to mend a word if they are refused.
            on_unlock.call(words.get_untracked());
        }
    });
    view! {
        <StepPage
            title="Unlock your files"
            description="This device needs your encryption key."
            actions={move || view! {
                <Button
                    label="Use a different account"
                    wide=true
                    @test_id="account.switch"
                    on_click={on_switch}
                />
            }}
        >
            <SignedInAs who />
            <Card>
                <List spacing=Space::Md>
                    <Text style=TextStyle::HEADING>"Use another device"</Text>
                    <Show
                        value={code}
                        fallback={move || view! {
                            <List spacing=Space::Md>
                                <Text color=TextColor::Muted>
                                    "Open BE3 on a signed-in device, which asks for a code shown here."
                                </Text>
                                <Button
                                    label="Show a code"
                                    wide=true
                                    busy={pending}
                                    @test_id="unlock.show-code"
                                    on_click={on_show_code}
                                />
                            </List>
                        }}
                    >|code: ReadSignal<String>|
                        <List spacing=Space::Md>
                            <Text color=TextColor::Muted>
                                "Open BE3 on a signed-in device and enter this code."
                            </Text>
                            <SelectableText>
                                <Text size=TextSize::Page @test_id="unlock.code">{code}</Text>
                            </SelectableText>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::Md
                            >
                                <ListItem grow=1.0>
                                    <Text style=TextStyle::CAPTION>
                                        "Waiting for the other device…"
                                    </Text>
                                </ListItem>
                                <Button label="Cancel" on_click={on_hide_code} />
                            </List>
                        </List>
                    </Show>
                </List>
            </Card>
            <Card>
                <List spacing=Space::Md>
                    <Text style=TextStyle::HEADING>"Use your recovery words"</Text>
                    <TextInput
                        value={words}
                        label="Recovery words"
                        placeholder="12 words, separated by spaces"
                        @test_id="unlock.words"
                        on_submit={move |_: String| unlock.call(())}
                    />
                    <Button
                        label="Unlock"
                        role=ButtonRole::Primary
                        wide=true
                        disabled={cannot}
                        @test_id="unlock.unlock"
                        on_click={unlock}
                    />
                </List>
            </Card>
            <ErrorText text={error} />
        </StepPage>
    }
}
