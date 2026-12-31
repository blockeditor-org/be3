use beui::icons::ICON_COPY;
use beui::reactive::*;
use beui::styled::*;
use beui::unstyled::{Container, narrower_than};
use beui::{Align, Direction, Image, NodeId};

use be_lib_window_system::clip::Clip;

use crate::ErrorText;
use crate::step::StepPage;

const ROW_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Md);
const QR_SIDE: Size = Size::Custom(176.0);
/// The room it takes to show the link as a code to scan, beside what says so. Narrower than that
/// is a phone, or a panel as narrow, where nobody has another phone to scan it with.
const QR_FROM: f32 = 400.0;

/// The page a person signs in on, in any browser, and the code it asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SignInAt {
    /// The page's address, with the code in it.
    pub url: String,
    pub code: String,
}

impl SignInAt {
    /// The page's address without the code, which a person can type.
    fn address(&self) -> String {
        self.url.split('?').next().unwrap_or_default().to_owned()
    }
}

/// Which server to sign in at, by its address.
#[component]
pub fn ServerPage(
    url: Signal<String>,
    /// Why the server typed before was no good.
    failure: Child,
    back: Callback<()>,
    on_continue: Callback<()>,
) -> NodeId {
    let empty = create_memo(move || url.with(|url| url.trim().is_empty()));
    let go = Callback::new(move |()| {
        if !empty.get_untracked() {
            on_continue.call(());
        }
    });
    view! {
        <StepPage
            title="Use another server"
            back={back}
            actions={move || view! {
                <Button
                    label="Continue"
                    role=ButtonRole::Primary
                    wide=true
                    disabled={empty}
                    @test_id="account.continue"
                    on_click={go}
                />
            }}
        >
            <Form on_submit={go}>
                <Field label="Server address">
                    <TextInput
                        value={url}
                        label="Server address"
                        placeholder="https://example.com"
                        focused=true
                        @test_id="account.server"
                    />
                </Field>
            </Form>
            {failure}
        </StepPage>
    }
}

/// The token the gateway in front of `server` asks of everyone, before its sign-in.
#[component]
pub fn GatewayPage(
    server: String,
    error: Memo<Option<String>>,
    back: Callback<()>,
    on_continue: Callback<String>,
) -> NodeId {
    let token = create_signal(String::new());
    let empty = create_memo(move || token.with(|token| token.trim().is_empty()));
    let go = Callback::new(move |()| {
        if !empty.get_untracked() {
            // It leaves the field as it is handed over.
            let typed = token.get_untracked();
            token.set(String::new());
            on_continue.call(typed);
        }
    });
    view! {
        <StepPage
            title="Enter the gateway token"
            description={format!("{} lets in only those who have it. Ask whoever runs the server.", without_scheme(&server))}
            back={back}
            actions={move || view! {
                <Button
                    label="Continue"
                    role=ButtonRole::Primary
                    wide=true
                    disabled={empty}
                    @test_id="account.continue"
                    on_click={go}
                />
            }}
        >
            <Form on_submit={go}>
                <Field label="Gateway token">
                    <TextInput
                        value={token}
                        label="Gateway token"
                        kind={InputKind::Password}
                        focused=true
                        @test_id="account.gateway"
                    />
                </Field>
                <ErrorText text={error} />
            </Form>
        </StepPage>
    }
}

/// Signing in at `server` in a browser: what to do there while it is `at` hand, which it goes on
/// from by itself once that is done.
#[component]
pub fn SignInPage(
    server: Memo<String>,
    at: Memo<Option<SignInAt>>,
    back: Callback<()>,
    /// None on a device with no browser to open.
    on_open: Option<Callback<()>>,
    on_other_server: Callback<()>,
) -> NodeId {
    let shown = create_memo(move || at.with(Option::is_some));
    let description = create_memo(move || match shown.get() {
        true => "Open this address in any browser and approve the code.".to_owned(),
        false => String::new(),
    });
    view! {
        <StepPage
            title="Sign in"
            description
            back={back}
            actions={move || view! {
                <Show value={move || shown.get() && on_open.is_some()}>
                    <Button
                        label="Open browser"
                        role=ButtonRole::Primary
                        wide=true
                        @test_id="account.open-browser"
                        on_click={move || if let Some(open) = on_open { open.call(()) }}
                    />
                </Show>
                <Button
                    label="Use another server"
                    wide=true
                    @test_id="account.other-server"
                    on_click={on_other_server}
                />
            }}
        >
            <Show
                value={shown}
                fallback={move || view! {
                    <LoadingState
                        label={move || format!("Connecting to {}", server.with(|server| without_scheme(server)))}
                    />
                }}
            >
                <SignInCode at={create_memo(move || at.get().unwrap_or_default())} />
            </Show>
        </StepPage>
    }
}

/// Signing in at `server` came to nothing, which `failure` says why.
#[component]
pub fn SignInFailedPage(
    server: String,
    failure: Child,
    back: Callback<()>,
    on_start_again: Callback<()>,
    on_other_server: Callback<()>,
) -> NodeId {
    view! {
        <StepPage
            title="You’re not signed in"
            description={without_scheme(&server)}
            back={back}
            actions={move || view! {
                <Button
                    label="Start again"
                    role=ButtonRole::Primary
                    wide=true
                    @test_id="account.start-again"
                    on_click={on_start_again}
                />
                <Button
                    label="Use another server"
                    wide=true
                    @test_id="account.other-server"
                    on_click={on_other_server}
                />
            }}
        >
            {failure}
        </StepPage>
    }
}

/// The address to go to and the code it asks for, each to copy, and both as a code to scan where
/// there is the room.
#[component]
pub fn SignInCode(at: Memo<SignInAt>) -> NodeId {
    let address = create_memo(move || at.with(SignInAt::address));
    let shown = create_memo(move || address.with(|address| without_scheme(address)));
    let code = create_memo(move || at.with(|at| at.code.clone()));
    let picture = create_memo(move || {
        let code = at.with(|at| be_lib_qr::code(&at.url))?;
        Some(Image::from_rgba(code.side, code.side, code.rgba))
    });
    view! {
        <Container>|_size| {
            let narrow = narrower_than(QR_FROM);
            view! {
                <Section grouped=true>
                    <GroupedRow>
                        <ToCopy
                            name="Go to"
                            value={shown}
                            copies={address}
                            label="Copy address"
                            @test_id="account.browser-url"
                        />
                    </GroupedRow>
                    <GroupedRow>
                        <ToCopy
                            name="Code"
                            value={code}
                            copies={code}
                            label="Copy code"
                            @test_id="account.browser-code"
                        />
                    </GroupedRow>
                    <Show value={move || !narrow.get()}>
                        <GroupedRow>
                            <Frame padding=ROW_PADDING>
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Lg
                                >
                                    <ListItem grow=1.0>
                                        <Text color=TextColor::Muted>"Or scan with a phone."</Text>
                                    </ListItem>
                                    <Frame
                                        width={Length::Size(QR_SIDE)}
                                        height={Length::Size(QR_SIDE)}
                                        @test_id="account.qr"
                                    >
                                        <Picture image={picture} smooth=false />
                                    </Frame>
                                </List>
                            </Frame>
                        </GroupedRow>
                    </Show>
                </Section>
            }
        }</Container>
    }
}

/// `value` under its `name`, to select, and a button that copies `copies` in its place.
#[component]
fn ToCopy(
    name: &'static str,
    value: Memo<String>,
    copies: Memo<String>,
    label: &'static str,
) -> NodeId {
    view! {
        <Frame padding=ROW_PADDING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <ListItem grow=1.0>
                    <SelectableText>
                        <List spacing=Space::Xs2>
                            <Text style=TextStyle::CAPTION>{name}</Text>
                            <Text size=TextSize::Lg>{value}</Text>
                        </List>
                    </SelectableText>
                </ListItem>
                <Button
                    icon_only=true
                    label
                    glyph=ICON_COPY
                    on_click={move || copy(Clip::text(copies.get_untracked()).secret())}
                />
            </List>
        </Frame>
    }
}

/// `address` as a person reads and types it.
fn without_scheme(address: &str) -> String {
    let (_, rest) = address.split_once("://").unwrap_or(("", address));
    rest.trim_end_matches('/').to_owned()
}
