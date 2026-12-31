use beui::icons::{Glyph, ICON_CHEVRON_RIGHT, ICON_CLOUD, ICON_MONITOR};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Align2, Direction, NodeId};

use crate::ErrorText;
use crate::open_link::UnreadLink;
use crate::step::{StepPage, filling, inset};

const WIDTH: Size = Size::Custom(440.0);
/// The square a way's icon stands in.
const MARK: Size = Size::Custom(44.0);

/// The ways in, as `Welcome` and `AddAccount` show them: what each does, and what is said there.
#[derive(Clone, Copy)]
pub struct Ways {
    pub kept_in_browser: Memo<bool>,
    /// Whether signing in opens the person's browser: not in a login session, which has none.
    pub opens_browser: bool,
    /// What waits for an account here, in words: a link that was opened.
    pub waits: Memo<Option<String>>,
    /// Why that link could not be asked about.
    pub unread: Memo<Option<String>>,
    pub error: Memo<Option<String>>,
    pub on_device: Callback<()>,
    pub on_sign_in: Callback<()>,
    pub on_link: Callback<()>,
    pub on_link_again: Callback<()>,
}

/// What a device with no account opens on: the ways in (`WaysIn`).
#[component]
pub fn Welcome(ways: Ways) -> NodeId {
    view! {
        <Container>|size| {
            let height = filling(size);
            let padding = inset(size);
            view! {
                <List spacing=Space::None>
                    <ListItem grow=1.0>
                        <Scroll>
                            <Frame height padding align=Align2::CENTER>
                                <Frame width={Length::AtMost(WIDTH)}>
                                    <List spacing=Space::Xl2>
                                        <Text
                                            style={TextStyle::DISPLAY.weight(Weight::Bold).heading(1)}
                                        >
                                            "BE3"
                                        </Text>
                                        <WaysIn ways />
                                    </List>
                                </Frame>
                            </Frame>
                        </Scroll>
                    </ListItem>
                </List>
            }
        }</Container>
    }
}

/// Another account beside the ones this device keeps: the ways in, and back to the accounts.
#[component]
pub fn AddAccount(ways: Ways, back: Callback<()>) -> NodeId {
    view! {
        <StepPage title="Add account" back={back}>
            <WaysIn ways />
        </StepPage>
    }
}

/// The ways in: an account on this device alone, one on a server, or a link somebody sent.
#[component]
fn WaysIn(ways: Ways) -> NodeId {
    let Ways {
        kept_in_browser,
        opens_browser,
        waits,
        unread,
        error,
        on_device,
        on_sign_in,
        on_link,
        on_link_again,
    } = ways;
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
    let sync = match opens_browser {
        true => "Sync and share. Opens your browser.",
        false => "Sync and share.",
    };
    view! {
        <List spacing=Space::Md>
            <Show value={waits}>|waits: ReadSignal<String>|
                <Text color=TextColor::Muted @test_id="welcome.waits">{waits}</Text>
            </Show>
            <Way label detail glyph=ICON_MONITOR @test_id="welcome.device" on_click={on_device} />
            <Way
                label="Sign in or create an account"
                detail={sync}
                glyph=ICON_CLOUD
                @test_id="welcome.sign-in"
                on_click={on_sign_in}
            />
            <List align=Align::Center spacing=Space::None>
                <Pressable
                    label="Open an invite link"
                    padding={Padding::symmetric(Space::Lg, Space::Md)}
                    @test_id="welcome.link"
                    on_click={on_link}
                >
                    <Text style={TextStyle::BODY.weight(Weight::Semibold)} color=TextColor::Accent>
                        "Open an invite link"
                    </Text>
                </Pressable>
            </List>
            <List spacing=Space::None>
                <ErrorText text={error} />
                <UnreadLink why={unread} on_again={on_link_again} />
            </List>
        </List>
    }
}

/// One way in: a card that is pressed.
#[component]
fn Way(label: Prop<String>, detail: Prop<String>, glyph: Glyph, on_click: Callback<()>) -> NodeId {
    let (label, detail) = (label.memo(), detail.memo());
    view! {
        <Frame fill=ColorRole::Surface border=Border::DEFAULT radius=Radius::Card>
            <Pressable
                label
                description={detail}
                radius=Radius::Card
                padding={Padding::all(Space::Lg)}
                on_click={on_click}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Lg>
                    <Frame
                        width={Length::Size(MARK)}
                        height={Length::Size(MARK)}
                        fill=ColorRole::AccentSoft
                        radius=Radius::Group
                        align=Align2::CENTER
                    >
                        <Text size=TextSize::Title color=TextColor::Accent>
                            <Icon glyph={glyph} />
                        </Text>
                    </Frame>
                    <ListItem grow=1.0>
                        <List spacing=Space::Xs2>
                            <Text style={TextStyle::BODY.weight(Weight::Semibold)}>{label}</Text>
                            <Text style=TextStyle::CAPTION>{detail}</Text>
                        </List>
                    </ListItem>
                    <Text color=TextColor::Muted>
                        <Icon glyph=ICON_CHEVRON_RIGHT />
                    </Text>
                </List>
            </Pressable>
        </Frame>
    }
}
