use be_sdk_beui::Fit;
use be_sdk_beui::beui::CanvasView;
use be_sdk_beui::beui::canvas::{Bleed, Canvas, CanvasItem, Interactive};
use be_sdk_beui::beui::dock::styled::{DockBarGrip, DockBarInset, DockBarSurface};
use be_sdk_beui::beui::dock::{DockAlign, DockBarPlacement, DockEdge};
use be_sdk_beui::beui::dock::{DockBar, DockPane, DockSplit, DockTab, Docking};
use be_sdk_beui::beui::icons::{ICON_ARROW_LEFT, ICON_ARROW_RIGHT};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, ImageFit, NodeId, PointerPress, Pos2, Rect, Vec2};
use be_sdk_beui::{ContentFileReplace, Editor, EditorExt, LiveExt, keep};

use super::pages::{Pages, Shown, Viewport};
use super::{filter, imported};
use be_type_pdf::PdfContent;
use beui::styled::gestures;

const PAGE_FILL: Color32 = Color32::from_rgb(255, 255, 255);
const STAGE: &str = "stage";
const TOOLBAR: &str = "toolbar";

#[component]
pub fn PdfEditor(editor: Editor) -> NodeId {
    let block = editor.content_signal::<PdfContent>(editor.block_id());
    let payload = block.payload();
    let pages = Pages::new();
    let shown = pages.shown();
    let performance = editor.measure(format!("PDF ({})", editor.block_id()));

    let placed = editor.placed().signal();
    let canvas = editor.canvas().signal();
    let canvas_rect = editor.canvas_rect().signal();
    let device = editor.pixels_per_point().signal();
    let rendered = create_trigger();
    let (waker, woken) = editor.on_wake(move || rendered.notify());
    keep(woken);
    create_effect(move || {
        rendered.track();
        let _measure = performance.measure("Editor pump");
        let size = pages.shown().get_untracked().size();
        pages.pump(
            &block,
            payload,
            &performance,
            editor,
            waker.clone(),
            viewport(
                placed.get(),
                canvas_rect.get(),
                canvas.get(),
                size,
                device.get(),
            ),
        );
    });

    create_effect(move || {
        let size = shown.get().size();
        editor.set_intrinsic_size(size);
    });

    let page_label = create_memo(move || {
        let shown = shown.get();
        match shown.page_count {
            Some(count) => format!("Page {} of {count}", shown.page + 1),
            None => "Loading…".to_owned(),
        }
    });
    let first = create_memo(move || shown.get().page == 0);
    let last = create_memo(move || {
        let shown = shown.get();
        shown
            .page_count
            .is_some_and(|count| shown.page + 1 >= count)
    });
    let back = move || pages.go(pages.page().saturating_sub(1));
    let forward = move || pages.go(pages.page() + 1);
    editor.keep_fitted(move || {
        let size = shown.get().size();
        (size.x > 0.0 && size.y > 0.0).then(|| Fit::Area(Rect::from_min_size(Pos2::ZERO, size)))
    });
    // The frame's fit, as the palette's `editor.zoom-fit` and every zoom bar's.
    let zoom = editor.zoom_actions();
    let fit = move || {
        if let Some(zoom) = zoom.get_untracked() {
            zoom.fit.run();
        }
    };

    let name = block.project(|pdf| pdf.header().source_name.clone());

    let chrome = editor.chrome_shown().signal();
    let content = NodeRef::new();
    editor.frame(&content);
    let controls = Controls {
        page_label,
        first,
        last,
        back: Callback::new(move |()| back()),
        forward: Callback::new(move |()| forward()),
        fit: Callback::new(move |()| fit()),
    };
    let details = Details {
        name,
        editor,
        replaced: Callback::new(move |()| pages.go(0)),
    };
    view! {
        <List spacing=Space::None>
            <Show
                value={chrome}
                fallback={move || view! {
                    <ListItem grow=1.0>
                        <Viewer editor content shown />
                    </ListItem>
                }}
            >
                <ListItem grow=1.0>
                    <PdfDock editor content shown controls details />
                </ListItem>
            </Show>
        </List>
    }
}

#[derive(Clone, Copy)]
struct Controls {
    page_label: Memo<String>,
    first: Memo<bool>,
    last: Memo<bool>,
    back: Callback<()>,
    forward: Callback<()>,
    fit: Callback<()>,
}

#[derive(Clone, Copy)]
struct Details {
    name: Memo<String>,
    editor: Editor,
    /// A new PDF opens at its first page.
    replaced: Callback<()>,
}

#[component]
fn PdfDock(
    editor: Editor,
    content: NodeRef,
    shown: Memo<Shown>,
    controls: Controls,
    details: Details,
) -> NodeId {
    view! {
        <Docking>
            <DockSplit>
                <DockPane stage=true>
                    <DockTab id=STAGE>
                        <Viewer editor content shown />
                    </DockTab>
                </DockPane>
                <DockPane>
                    <DockTab title="PDF">
                        <DetailsPanel details />
                    </DockTab>
                </DockPane>
            </DockSplit>
            <DockBar
                id=TOOLBAR
                parent=STAGE
                placement={DockBarPlacement::Beside(DockEdge::Top, DockAlign::Start)}
            >
                <PdfToolbar controls />
            </DockBar>
        </Docking>
    }
}

#[component]
fn PdfToolbar(controls: Controls) -> NodeId {
    let Controls {
        page_label,
        first,
        last,
        back,
        forward,
        fit,
    } = controls;
    view! {
        <DockBarSurface label="Pages" spacing=Space::Md @test_id={"pdf.toolbar"}>||
            <Frame @test_id={"pdf.toolbar.grip"}>
                <DockBarGrip />
            </Frame>
            <Button
                icon_only=true
                glyph=ICON_ARROW_LEFT
                label="Previous page"
                disabled={first}
                @test_id={"pdf.previous"}
                on_click={move || back.call(())}
            />
            <DockBarInset>
                <Text style=TextStyle::CAPTION @test_id={"pdf.position"}>{page_label}</Text>
            </DockBarInset>
            <Button
                icon_only=true
                glyph=ICON_ARROW_RIGHT
                label="Next page"
                disabled={last}
                @test_id={"pdf.next"}
                on_click={move || forward.call(())}
            />
            <Button label="Fit view" @test_id={"pdf.fit"} on_click={move || fit.call(())} />
        </DockBarSurface>
    }
}

#[component]
fn DetailsPanel(details: Details) -> NodeId {
    let Details {
        name,
        editor,
        replaced,
    } = details;
    view! {
        <List spacing=Space::Md>
            <Text style=TextStyle::CAPTION @test_id={"pdf.name"}>{name}</Text>
            <ContentFileReplace
                editor
                label="Replace PDF…"
                id_prefix="pdf"
                filter={filter()}
                import={imported}
                on_replaced={replaced}
            />
        </List>
    }
}

#[component]
fn Viewer(editor: Editor, content: NodeRef, shown: Memo<Shown>) -> NodeId {
    let pan = gestures::pan_zoom(
        move |delta: Vec2| editor.pan(delta),
        Callback::empty(),
        || (1.0, 1.0),
    );
    let canvas = NodeRef::new();
    editor.name_canvas(&canvas);
    let press = beui::styled::Press::new()
        .on_press(move |_: PointerPress| editor.pan_drag())
        .listening(pan.pointer);
    view! {
        <Frame @node_ref={&content}>
            <Bleed>
                <Interactive
                    presses={press.presses()}
                    on_pointer={press.on_pointer()}
                    on_wheel={pan.wheel}
                >
                    <PageCanvas shown={shown} view={editor.canvas().signal()} canvas />
                </Interactive>
            </Bleed>
        </Frame>
    }
}

#[component]
fn PageCanvas(
    shown: Memo<Shown>,
    #[prop(default = None)] view: be_sdk_beui::beui::reactive::Prop<Option<CanvasView>>,
    #[prop(default = NodeRef::new())] canvas: NodeRef,
) -> NodeId {
    let size = create_memo(move || shown.get().size());
    let keys =
        create_memo(move || (0..shown.with(|shown| shown.tiles.len())).collect::<Vec<usize>>());
    let failed = create_memo(move || shown.get().error.is_some());
    let reason = create_memo(move || shown.get().error.unwrap_or_default());
    view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <Canvas @node_ref=&canvas view={view}>
                    <CanvasItem
                        x=0.0
                        y=0.0
                        width={move || size.get().x}
                        height={move || size.get().y}
                    >
                        <Frame fill={ColorRole::Custom(PAGE_FILL.into())} />
                    </CanvasItem>
                    <ForEach value={keys}>|index: usize| {
                        let tile = create_memo(move || {
                            shown.with(|shown| shown.tiles.get(index).cloned())
                        });
                        let x = create_memo(move || {
                            tile.get().map_or(0.0, |(rect, _)| rect.min.x)
                        });
                        let y = create_memo(move || {
                            tile.get().map_or(0.0, |(rect, _)| rect.min.y)
                        });
                        let width = create_memo(move || {
                            tile.get().map_or(0.0, |(rect, _)| rect.width())
                        });
                        let height = create_memo(move || {
                            tile.get().map_or(0.0, |(rect, _)| rect.height())
                        });
                        let image = create_memo(move || {
                            tile.get().map(|(_, image)| image)
                        });
                        let element_test_id = format!("pdf.tile.{index}");
                        view! {
                            <CanvasItem x={x} y={y} width={width} height={height}>
                                <Picture
                                    image={image}
                                    fit=ImageFit::Fill
                                    @test_id={element_test_id}
                                />
                            </CanvasItem>
                        }
                    }</ForEach>
                </Canvas>
            </ListItem>
            <Show value={failed}>
                <Text style=TextStyle::CAPTION color=TextColor::Danger @test_id={"pdf.error"}>
                    {reason}
                </Text>
            </Show>
        </List>
    }
}

#[component]
pub fn PdfPreview(editor: Editor) -> NodeId {
    let block = editor.content_signal::<PdfContent>(editor.block_id());
    let payload = block.payload();
    let pages = Pages::new();
    let shown = pages.shown();
    // The page is rendered on another thread, after its bytes came.
    be_sdk_beui::hold_picture_until(move || {
        shown.with(
            |shown| match shown.tiles.is_empty() && shown.error.is_none() {
                true => Err(Pending::Loading),
                // One that cannot be drawn says so on every device.
                false => Ok(()),
            },
        )
    });
    let performance = editor.measure(format!("PDF preview ({})", editor.block_id()));
    let placed = editor.placed().signal();
    let device = editor.pixels_per_point().signal();
    let rendered = create_trigger();
    let (waker, woken) = editor.on_wake(move || rendered.notify());
    keep(woken);
    create_effect(move || {
        rendered.track();
        let _measure = performance.measure("Preview pump");
        let size = pages.shown().get_untracked().size();
        pages.pump(
            &block,
            payload,
            &performance,
            editor,
            waker.clone(),
            viewport(placed.get(), placed.get(), None, size, device.get()),
        );
    });
    let content = NodeRef::new();
    editor.frame(&content);
    view! {
        <Frame @node_ref={&content}>
            <PageCanvas shown={shown} />
        </Frame>
    }
}

/// What of the page shows in `canvas`, the page canvas's rect in the frame's points. `view` is in
/// that canvas's own points; with none, the page is fitted to `content`.
fn viewport(
    content: Rect,
    canvas: Rect,
    view: Option<CanvasView>,
    page_size: Vec2,
    pixels_per_point: f32,
) -> Viewport {
    let page_rect = match view {
        Some(view) => view
            .rect_to_screen(Rect::from_min_size(Pos2::ZERO, page_size))
            .translate(canvas.min.to_vec2()),
        None => fitted(content, page_size),
    };
    Viewport {
        page_rect,
        visible: page_rect.intersect(canvas),
        pixels_per_point,
    }
}

fn fitted(content: Rect, page_size: Vec2) -> Rect {
    if !content.is_positive() || page_size.x <= 0.0 || page_size.y <= 0.0 {
        return content;
    }
    let scale = (content.width() / page_size.x).min(content.height() / page_size.y);
    let size = Vec2::new(page_size.x * scale, page_size.y * scale);
    Rect::from_min_size(
        Pos2::new(
            content.left() + (content.width() - size.x) / 2.0,
            content.top() + (content.height() - size.y) / 2.0,
        ),
        size,
    )
}
