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

/// How long the picture's longer side is in the world it is looked at in, however many pixels it
/// has: where its tab was left reads the same before they are known.
const LENGTH: f32 = 1000.0;
/// How large a picture shows at most, of its own pixels: an icon still fills its window.
const MOST: f32 = 1024.0;

/// The camera over the picture, and how large that is, in pixels.
#[derive(Clone, Copy)]
struct View {
    camera: Camera,
    size: Signal<Vec2>,
    shape: Memo<Rect>,
}

#[component]
pub fn ImageEditor(editor: Editor) -> NodeId {
    let placeholder = thumbhash(editor);
    let size = create_signal(Vec2::ZERO);
    // Where it is in the world, its middle at the origin.
    let shape = create_memo(move || {
        let world = Rect::from_center_size(Pos2::ZERO, Vec2::splat(LENGTH));
        let known = size.get() != Vec2::ZERO;
        known
            .then(|| fit_content(world, size.get()))
            .unwrap_or(Rect::ZERO)
    });
    // At 100% each of its pixels is a point.
    let full = move || match size.get().longest_side() {
        0.0 => 1.0,
        length => length / LENGTH,
    };
    let camera = Camera::new(move || Some(shape.get()));
    let camera = editor.camera(camera.full(full).fits_to(MOST));
    let view = View {
        camera,
        size,
        shape,
    };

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
    let View {
        camera,
        size,
        shape,
    } = view;
    create_effect(move || {
        let image = image.with(|image| image.as_ref().map(Image::size));
        let known = image.or_else(|| thumbhash.get().map(|thumbhash| thumbhash.size()));
        if let Some(known) = known {
            size.set(known);
        }
    });
    view! {
        <Frame>
            <PanZoom camera @test_id={"image.stage"}>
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
    }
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
