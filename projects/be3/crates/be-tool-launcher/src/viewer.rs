use beui::icons::{ICON_CHEVRON_LEFT, ICON_CHEVRON_RIGHT, ICON_EXTERNAL_LINK, ICON_X};
use beui::reactive::*;
use beui::styled::*;
use beui::{Image, ImageFit, Key, NodeId, TextAlign, Vec2};

use crate::model::{Loaded, Model};
use beui::{Align, Direction};

const PADDING: Space = Space::Xl;
const HINT_HEIGHT: f32 = 18.0;

#[component]
pub(crate) fn ImageViewer(model: Model) -> NodeId {
    let open = create_memo(move || model.viewer.with(Option::is_some));
    let current = create_memo(move || {
        model
            .viewer
            .get()
            .and_then(|viewer| viewer.images.get(viewer.index).cloned())
    });
    let picture = create_memo(move || {
        let url = current.get()?;
        match model.image(&url).get() {
            Loaded::Ready(image) => Some(image),
            _ => None,
        }
    });
    let first = create_memo(move || {
        model
            .viewer
            .with(|viewer| viewer.as_ref().is_none_or(|viewer| viewer.index == 0))
    });
    let last = create_memo(move || {
        model.viewer.with(|viewer| {
            viewer
                .as_ref()
                .is_none_or(|viewer| viewer.index + 1 >= viewer.images.len())
        })
    });
    let close = move || model.close_image();
    let browse = move || {
        if let Some(url) = current.get_untracked() {
            model.open(&url);
        }
    };
    view! {
        <Fullscreen open={open} on_dismiss={close}>|| {
            let frame = NodeRef::new();
            action_scope(&frame);
            let previous =
                Action::new("viewer.previous", "Previous image", move || model.step_image(-1))
                    .glyph(ICON_CHEVRON_LEFT)
                    .shortcut(Chord::key(Key::ArrowLeft))
                    .shortcut(Chord::key(Key::ArrowUp))
                    .enabled(move || !first.get())
                    .register();
            let next = Action::new("viewer.next", "Next image", move || model.step_image(1))
                .glyph(ICON_CHEVRON_RIGHT)
                .shortcut(Chord::key(Key::ArrowRight))
                .shortcut(Chord::key(Key::ArrowDown))
                .enabled(move || !last.get())
                .register();
            Action::new("viewer.first", "First image", move || {
                model.step_image(isize::MIN / 2);
            })
            .shortcut(Chord::key(Key::Home))
            .register();
            Action::new("viewer.last", "Last image", move || {
                model.step_image(isize::MAX / 2);
            })
            .shortcut(Chord::key(Key::End))
            .register();
            view! {
                <Frame @node_ref={&frame} fill=ColorRole::Background padding=PADDING>
                    <List spacing=PADDING>
                        <ViewerBar
                            position={move || match model.viewer.get() {
                                Some(viewer) => format!(
                                    "Image {} of {} · the arrow keys move between them",
                                    viewer.index + 1,
                                    viewer.images.len()
                                ),
                                None => String::new(),
                            }}
                            previous
                            next
                            on_browse={browse}
                            on_close={close}
                        />
                        <ListItem grow=1.0>
                            <ImageStage picture />
                        </ListItem>
                    </List>
                </Frame>
            }
        }</Fullscreen>
    }
}

#[component]
pub(crate) fn ViewerBar(
    position: Prop<String>,
    previous: Action,
    next: Action,
    on_browse: Callback<()>,
    on_close: Callback<()>,
) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <ListItem grow=1.0>
                <Text style=TextStyle::CAPTION>{position}</Text>
            </ListItem>
            <Button icon_only=true action={previous} />
            <Button icon_only=true action={next} />
            <Button
                icon_only=true
                glyph=ICON_EXTERNAL_LINK
                label="Open in the browser"
                on_click={on_browse}
            />
            <Button
                icon_only=true
                @test_id={"viewer.close"}
                glyph=ICON_X
                label="Close"
                on_click={on_close}
            />
        </List>
    }
}

#[component]
fn ImageStage(picture: Memo<Option<Image>>) -> NodeId {
    let size = create_signal(Vec2::ZERO);
    let natural = create_memo(move || picture.get().map_or(Vec2::ZERO, |image| image.size()));
    let shrunk = create_memo(move || {
        let natural = natural.get();
        let room = size.get() - Vec2::new(0.0, HINT_HEIGHT);
        natural.x > room.x || natural.y > room.y
    });
    let actual = create_signal(false);
    let zoomed = create_memo(move || actual.get() && shrunk.get());
    let hint = create_memo(move || {
        match (zoomed.get(), shrunk.get()) {
            (true, _) => "100% · click to fit it to the window",
            (false, true) => "Scaled down to fit · click for 100%",
            (false, false) => "100%",
        }
        .to_owned()
    });
    let width = create_memo(move || Size::Custom(natural.get().x));
    let height = create_memo(move || Size::Custom(natural.get().y));
    let zoom_in = move || actual.set(true);
    let zoom_out = move || actual.set(false);
    let built = view! {
        <List spacing=Space::Md>
            <Show
                value={zoomed}
                fallback={move || view! {
                    <ListItem grow=1.0>
                        <Pressable
                            label="Show at full size"
                            disabled={move || !shrunk.get()}
                            on_click={zoom_in}
                        >
                            <Picture image={picture} fit=ImageFit::ScaleDown smooth={shrunk} />
                        </Pressable>
                    </ListItem>
                }}
            >
                <ListItem grow=1.0>
                    <Scroll>
                        <Scroll direction=Direction::Horizontal>
                            <Pressable label="Fit to the window" on_click={zoom_out}>
                                <Frame width=width height=height>
                                    <Picture image={picture} fit=ImageFit::Fill smooth=false />
                                </Frame>
                            </Pressable>
                        </Scroll>
                    </Scroll>
                </ListItem>
            </Show>
            <ListItem length=HINT_HEIGHT>
                <Text style=TextStyle::CAPTION align=TextAlign::Center>{hint}</Text>
            </ListItem>
        </List>
    };
    let size_measured = measure(built);
    create_effect(move || {
        if let Some(measured) = size_measured.get() {
            size.set(measured.size());
        }
    });
    built
}
