use be_sdk_beui::beui::canvas::{Camera, Canvas, CanvasItem, PanZoom};
use be_sdk_beui::beui::dock::{DockPane, DockSplit, DockTab, Docking};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Image, ImageFit, NodeId, Pos2, Rect, Thumbhash, Vec2};
use be_sdk_beui::{ContentFileReplace, Editor, EditorExt, fit_content};

use super::picture::{thumbhash, watch};
use super::{filter, imported};
use be_type_image::ImageContent;
use beui::Align;

const PANEL_SPACING: Space = Space::Md;

/// The camera over the picture, and how large the room is that it is laid out in, the world's
/// middle its own.
#[derive(Clone, Copy)]
struct View {
    camera: Camera,
    room: Signal<Vec2>,
}

#[component]
pub fn ImageEditor(editor: Editor) -> NodeId {
    let placeholder = thumbhash(editor);
    let room = create_signal(Vec2::ZERO);
    let camera = editor.camera(Camera::new(move || {
        Some(Rect::from_center_size(Pos2::ZERO, room.get()))
    }));
    let view = View { camera, room };

    let fallback = move |pending: Pending| {
        let image = create_memo(|| None);
        let error = match pending {
            Pending::Loading => None,
            Pending::Failed(error) => Some(error),
        };
        let error = create_memo(move || error.clone());
        view! {
            <ImageArea view={view} image={image} thumbhash={placeholder} error={error} />
        }
    };

    let content = NodeRef::new();
    editor.frame(&content);
    view! {
        <Docking>
            <DockSplit>
                <DockPane stage=true>
                    <DockTab>
                        <Frame @node_ref={&content}>
                            <Loading fallback>|| {
                                let block = editor.content_signal::<ImageContent>(editor.block_id());
                                let shown = watch(editor, block);
                                let image = create_memo(move || shown.get().image);
                                let error = create_memo(move || shown.get().error);
                                view! {
                                    <ImageArea
                                        view={view}
                                        image={image}
                                        thumbhash={placeholder}
                                        error={error}
                                    />
                                }
                            }</Loading>
                        </Frame>
                    </DockTab>
                </DockPane>
                <DockPane chrome=true>
                    <DockTab title="Image">
                        <List spacing=PANEL_SPACING>
                            <ContentFileReplace
                                editor
                                label="Replace image…"
                                id_prefix="image"
                                filter={filter()}
                                import={imported}
                            />
                        </List>
                    </DockTab>
                </DockPane>
            </DockSplit>
        </Docking>
    }
}

#[component]
fn ImageArea(
    view: View,
    image: Memo<Option<Image>>,
    thumbhash: Memo<Option<Thumbhash>>,
    error: Memo<Option<String>>,
) -> NodeId {
    view! {
        <List align=Align::Stretch spacing=Space::None>
            <ListItem grow=1.0>
                <Artwork view image={image} thumbhash={thumbhash} />
            </ListItem>
            <Show value={error}>|reason: ReadSignal<String>|
                <Text style=TextStyle::CAPTION color=TextColor::Danger @test_id="image.error">
                    {reason}
                </Text>
            </Show>
        </List>
    }
}

#[component]
fn Artwork(view: View, image: Memo<Option<Image>>, thumbhash: Memo<Option<Thumbhash>>) -> NodeId {
    let View { camera, room } = view;
    let placeholder = create_memo(move || thumbhash.get().map(|thumbhash| thumbhash.size()));
    let shape = create_memo(move || {
        let Some(size) = image
            .get()
            .map(|image| image.size())
            .or_else(|| placeholder.get())
        else {
            return Rect::ZERO;
        };
        let room = room.get().max(Vec2::new(1.0, 1.0));
        fit_content(Rect::from_center_size(Pos2::ZERO, room), size)
    });
    let built = view! {
        <Frame>
            <PanZoom camera>
                <Canvas view={camera.view()}>
                    <CanvasItem
                        x={move || shape.get().left()}
                        y={move || shape.get().top()}
                        width={move || shape.get().width()}
                        height={move || shape.get().height()}
                        @test_id={"image.picture"}
                    >
                        <Picture image={image} thumbhash={thumbhash} fit=ImageFit::Fill />
                    </CanvasItem>
                </Canvas>
            </PanZoom>
        </Frame>
    };
    report_size(built, room);
    built
}

#[component]
pub fn ImagePreview(editor: Editor) -> NodeId {
    let placeholder = thumbhash(editor);
    let fallback = move |_: Pending| {
        let image = create_memo(|| None);
        view! {
            <Picture image={image} thumbhash={placeholder} fit=ImageFit::Contain />
        }
    };
    view! {
        <Loading fallback>|| {
            let block = editor.content_signal::<ImageContent>(editor.block_id());
            let shown = watch(editor, block);
            let image = create_memo(move || shown.get().image);
            view! {
                <Picture image={image} thumbhash={placeholder} fit=ImageFit::Contain />
            }
        }</Loading>
    }
}
