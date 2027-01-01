use be_sdk_beui::LiveExt;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, icons::*};
use be_sdk_beui::{Editor, EditorExt};
use be_sdk_terminal::{Fit, Lines, TerminalInput, TerminalView};
use be_type_terminal::TerminalWheel;

use super::offline::{Offline, SetupSteps};
use super::session::Session;
use beui::{Align, Align2, Direction, Extent};

const BAR_PADDING: Space = Space::Md;
const BAR_HEIGHT: Size = Size::Xl2;
const SETUP_WIDTH: Size = Size::Custom(440.0);

#[component]
pub(crate) fn TerminalBlock(editor: Editor) -> NodeId {
    let session = Session::new(editor);
    let setup = create_memo(move || session.host.with(Option::is_none) && session.empty());
    view! {
        <List spacing=Space::None>
            <Show
                value={setup}
                fallback={move || view! {
                    <ListItem grow=1.0>
                        <Running session editor={editor} />
                    </ListItem>
                }}
            >
                <ListItem grow=1.0>
                    <Offline editor={editor} />
                </ListItem>
            </Show>
        </List>
    }
}

#[component]
fn Running(session: Session, editor: Editor) -> NodeId {
    let connected = create_memo(move || session.host.with(Option::is_some));
    let place = create_memo(move || {
        session.host.with(|host| match host {
            Some(host) if host.shown.user.is_empty() => format!("On {}", host.shown.machine),
            Some(host) => format!("{} on {}", host.shown.user, host.shown.machine),
            None => String::new(),
        })
    });
    let status = create_memo(move || {
        let editable = editor.editable().get();
        let typing = connected.get() && editable;
        match session.shell.get() {
            Some(shell) if !shell.running => match (shell.status, typing) {
                (Some(code), true) => {
                    format!("The shell exited with status {code}. Type to start a new one.")
                }
                (None, true) => "The shell exited. Type to start a new one.".to_owned(),
                (Some(code), false) => format!("The shell exited with status {code}."),
                (None, false) => "The shell exited.".to_owned(),
            },
            None if connected.get() => "Connecting…".to_owned(),
            _ if !editable => "View only".to_owned(),
            _ => String::new(),
        }
    });
    let peek = create_signal(false);
    let alternate = session.alternate_active;
    create_effect(move || {
        if !alternate.get() {
            peek.set(false);
        }
    });
    let program = create_memo(move || alternate.get() && !peek.get());
    let content = NodeRef::new();
    editor.frame(&content);
    view! {
        <List spacing=Space::None>
            <Frame
                padding=BAR_PADDING
                height={Extent::at_least(BAR_HEIGHT.px())}
                align={Align2::new(Align::Stretch, Align::Center)}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <Text style=TextStyle::CAPTION>
                        <Icon glyph={ICON_TERMINAL.to_owned()} />
                    </Text>
                    <ListItem grow=1.0>
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=Space::Md
                            wrap=true
                        >
                            <Show
                                value={connected}
                                fallback={move || view! {
                                    <List
                                        direction=Direction::Horizontal
                                        align=Align::Center
                                        spacing=Space::Md
                                        wrap=true
                                    >
                                        <Text style=TextStyle::CAPTION color=TextColor::Warning>
                                            <Icon glyph={ICON_UNPLUG.to_owned()} />
                                        </Text>
                                        <Text
                                            weight=Weight::Medium
                                            @test_id={"terminal.offline"}
                                        >
                                            "No machine is running this terminal"
                                        </Text>
                                        <Toolbar>||
                                            <Button
                                                label="How to start one"
                                                glyph={ICON_INFO.to_owned()}
                                                popover_width=SETUP_WIDTH
                                                @test_id={"terminal.setup"}
                                            >|_|
                                                <SetupSteps editor={editor} />
                                            </Button>
                                        </Toolbar>
                                    </List>
                                }}
                            >
                                <Text weight=Weight::Medium @test_id={"terminal.host"}>
                                    {place}
                                </Text>
                            </Show>
                            <Text style=TextStyle::CAPTION @test_id={"terminal.status"}>
                                {status}
                            </Text>
                            <Spacer />
                            <Show value={alternate}>
                                <Toolbar>||
                                    <ToggleButton
                                        label="Main screen"
                                        glyph={ICON_SCROLL_TEXT.to_owned()}
                                        pressed={peek}
                                        @test_id={"terminal.peek"}
                                    />
                                </Toolbar>
                            </Show>
                        </List>
                    </ListItem>
                </List>
            </Frame>
            <ListItem grow=1.0>
                <Frame @node_ref={&content}>
                    <TerminalView
                        history={move || match program.get() {
                            true => Lines::default(),
                            false => session.history.get(),
                        }}
                        rows={move || match program.get() {
                            true => session.alternate.get(),
                            false => session.screen.get(),
                        }}
                        cursor={move || {
                            let cursor = session.cursor.get();
                            (cursor.visible && !peek.get()).then_some(cursor)
                        }}
                        colors={session.colors}
                        input={move || editor.editable().get() && connected.get() && !peek.get()}
                        wheel={program}
                        on_input={move |input: TerminalInput| session.input(input)}
                        on_wheel={move |wheel: TerminalWheel| session.wheel(wheel)}
                        on_fit={move |fit: Fit| session.fit(fit)}
                    />
                </Frame>
            </ListItem>
        </List>
    }
}
