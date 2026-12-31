use beui::icons::{ICON_CLOUD, ICON_LINK, ICON_MONITOR};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Align2, Direction, NodeId};

use crate::ErrorText;
use crate::sketches::Sketches;
use crate::step::{SMALL_BELOW, StepPage, filling, inset};

const WIDTH: Size = Size::Custom(440.0);
const SKETCHES_WIDTH: Size = Size::Custom(480.0);
/// The room it takes to stand the sketches beside the ways in, rather than over them.
const BESIDE_FROM: f32 = 960.0;

/// What a device with no account opens on: sketches of what it makes, and the ways in (`Ways`).
#[component]
pub fn Welcome(
    kept_in_browser: Memo<bool>,
    /// What waits for an account here, in words: a link that was opened.
    waits: Memo<Option<String>>,
    error: Memo<Option<String>>,
    on_device: Callback<()>,
    on_sign_in: Callback<()>,
    on_link: Callback<()>,
) -> NodeId {
    let ways = BuildFn::new(move || {
        view! {
            <List spacing=Space::Lg>
                <Text style={TextStyle::DISPLAY.bold().heading(1)}>"BE3"</Text>
                <Ways kept_in_browser waits error on_device on_sign_in on_link />
            </List>
        }
    });
    view! {
        <Container>|size| {
            let beside = create_memo(move || size.get().x >= BESIDE_FROM);
            let height = filling(size);
            let padding = inset(size);
            // A phone's ways in are at its bottom, in reach of a thumb.
            let small = create_memo(move || size.get().x < SMALL_BELOW);
            let align = create_memo(move || match small.get() {
                true => Align2::new(Align::Center, Align::Stretch),
                false => Align2::CENTER,
            });
            view! {
                <Scroll>
                    <Frame height padding align>
                        <Show
                            value={beside}
                            fallback={move || view! {
                                <Frame width={Length::AtMost(WIDTH)}>
                                    <List spacing=Space::Xl3>
                                        <Sketches columns=2 rows=2 />
                                        <ListItem grow={move || f32::from(u8::from(small.get()))}>
                                            <Frame />
                                        </ListItem>
                                        {ways.call()}
                                    </List>
                                </Frame>
                            }}
                        >
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing={Space::Custom(72.0)}
                            >
                                <Frame width={Length::Size(WIDTH)}>{ways.call()}</Frame>
                                <Frame width={Length::Size(SKETCHES_WIDTH)}>
                                    <Sketches columns=2 rows=3 />
                                </Frame>
                            </List>
                        </Show>
                    </Frame>
                </Scroll>
            }
        }</Container>
    }
}

/// Another account beside the ones this device keeps: the ways in, and back to the accounts.
#[component]
pub fn AddAccount(
    kept_in_browser: Memo<bool>,
    waits: Memo<Option<String>>,
    error: Memo<Option<String>>,
    back: Callback<()>,
    on_device: Callback<()>,
    on_sign_in: Callback<()>,
    on_link: Callback<()>,
) -> NodeId {
    view! {
        <StepPage title="Add account" back={back}>
            <Ways kept_in_browser waits error on_device on_sign_in on_link />
        </StepPage>
    }
}

/// The ways in: an account on this device alone, one on a server, or a link somebody sent.
#[component]
fn Ways(
    kept_in_browser: Memo<bool>,
    waits: Memo<Option<String>>,
    error: Memo<Option<String>>,
    on_device: Callback<()>,
    on_sign_in: Callback<()>,
    on_link: Callback<()>,
) -> NodeId {
    let (label, detail) = (
        create_memo(move || match kept_in_browser.get() {
            true => "Use in this browser".to_owned(),
            false => "Use on this device".to_owned(),
        }),
        create_memo(move || match kept_in_browser.get() {
            true => {
                "No account. Files stay in this browser, and clearing its site data deletes them."
                    .to_owned()
            }
            false => "No account. Files stay on this device.".to_owned(),
        }),
    );
    let waiting = create_memo(move || waits.with(Option::is_some));
    view! {
        <List spacing=Space::Md>
            <Show value={waits}>|waits: ReadSignal<String>|
                <Text color=TextColor::Muted @test_id="welcome.waits">{waits}</Text>
            </Show>
            <Section grouped=true>
                <GroupedRow>
                    <ActionRow
                        label
                        detail
                        glyph=ICON_MONITOR
                        trailing=RowTrailing::Chevron
                        @test_id="welcome.device"
                        on_click={on_device}
                    />
                </GroupedRow>
                <GroupedRow>
                    <ActionRow
                        label="Sign in or create an account"
                        detail="Sync and share. Opens your browser."
                        glyph=ICON_CLOUD
                        trailing=RowTrailing::Chevron
                        @test_id="welcome.sign-in"
                        on_click={on_sign_in}
                    />
                </GroupedRow>
                <Show value={move || !waiting.get()}>
                    <GroupedRow>
                        <ActionRow
                            label="Open a link"
                            detail="An invite, a shared file or a contact."
                            glyph=ICON_LINK
                            trailing=RowTrailing::Chevron
                            @test_id="welcome.link"
                            on_click={on_link}
                        />
                    </GroupedRow>
                </Show>
            </Section>
            <ErrorText text={error} />
        </List>
    }
}
