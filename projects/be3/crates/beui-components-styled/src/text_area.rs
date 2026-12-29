pub mod emoji;
pub mod find;
pub mod format_bar;
mod line;
mod row;
mod table;

pub use line::DocumentLine;
pub use row::{DocumentGutter, DocumentText, FieldText};

use crate::frame::{Border, Frame, Radius};

use crate::checkbox::Checkbox;
use crate::context_menu::TextMenuParts;
use crate::frame::ColorRole;
use crate::scroll::Scroll;
use crate::text::{TextColor, TextSize};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    DocumentGeometry, MarkerColumn, MarkerKind, Prose, RemoteTextCursor, TextAreaGeometry,
    TextAreaScrollHandle, TextAreaState, TextGutterHandle, TextLineHandle, TextMarkerHandle,
    TextRowHandle, TextWidget,
};
use beui_view::primitives::{self, Interactive, Layers};
use beui_view::reactive::NodeId;
use beui_view::types::Align;
use beui_view::types::Area;
use beui_view::types::MainPointer;
use beui_view::types::PickedFile;
use beui_view::types::{Rect, TextScale, Vec2};

use crate::tokens::{Padding, Size, Space, Stroke};
use beui_view::reactive::*;
use emoji::emoji_menu;

use beui_view::types::Align2;
use find::FindBar;
use row::{GUTTER_ARROW, GUTTER_PADDING, TextInk, use_ink};

pub const CARET_WIDTH: f32 = Stroke::Focus.px();

/// How an unstyled field or `TextArea` lays out text of `size`, at the size the person has text
/// shown (`use_text_scale`).
pub fn text_area_geometry<S, P>(
    size: impl IntoPropValue<Prop<TextSize>, S>,
    padding: impl IntoPropValue<Prop<Padding>, P>,
) -> Memo<TextAreaGeometry> {
    let (size, padding) = (size.into_prop_value(), padding.into_prop_value());
    let scale = use_text_scale();
    create_memo(move || TextAreaGeometry {
        font_size: size.get().at(scale.get()),
        caret_width: CARET_WIDTH,
        padding: padding.get().px(),
    })
}

/// How a `TextArea` of a document lays out what is beside its text, whose gutter grows with the
/// text (`use_text_scale`).
pub fn use_document_geometry() -> Memo<DocumentGeometry> {
    let scale = use_text_scale();
    create_memo(move || document_geometry(scale.get()))
}

pub fn document_geometry(scale: TextScale) -> DocumentGeometry {
    DocumentGeometry {
        line_padding: LINE_PADDING,
        end_room: END_ROOM,
        gutter: GUTTER_PADDING.px() * 2.0 + GUTTER_ARROW.at(scale),
        ellipsis_gap: ELLIPSIS_GAP,
        heading_space: HEADING_SPACE,
        quote_space: QUOTE_SPACE,
        code_space: CODE_SPACE,
        table_space: TABLE_SPACE,
        cell_padding: CELL_PADDING,
        delimiter_size: DELIMITER_SIZE,
        quote_mark: QUOTE_BAR_INSET.px() * 2.0 + QUOTE_BAR_WIDTH,
        ..DocumentGeometry::default()
    }
}

#[component]
pub fn TextArea(
    #[prop(default = ComponentRef::new())] api: ComponentRef<TextAreaSurfaceApi>,
    state: TextAreaState,
    #[prop(default = Vec::new())] widgets: Prop<Vec<TextWidget>>,
    #[prop(default = Vec::new())] remote_cursors: Prop<Vec<RemoteTextCursor>>,
    #[prop(default = None)] drop_caret: Prop<Option<usize>>,
    #[prop(default = String::new())] placeholder: Prop<String>,
    #[prop(default = TextColor::Default)] color: Prop<TextColor>,
    #[prop(default = TextSize::Base)] size: Prop<TextSize>,
    #[prop(default = TEXT_PADDING)] padding: Prop<Padding>,
    #[prop(default = None)] prose: Prop<Option<Prose>>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] read_only: Prop<bool>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = true)] keyboard_on_focus: bool,
    #[prop(default = true)] line_numbers: Prop<bool>,
    #[prop(default = false)] scroll_past_end: bool,
    #[prop(default = true)] find: bool,
    block: Option<RenderFn<usize, NodeId>>,
    selected_widget: Option<RenderFn<usize, NodeId>>,
    on_widget_press: Callback<Option<usize>, bool>,
    on_focus_change: Callback<bool>,
    on_content_size: Callback<Vec2>,
    on_image_paste: Callback<PickedFile>,
) -> NodeId {
    provide_context(TextInk::new(create_memo(move || {
        Some(color.get()).filter(|color| *color != TextColor::Default)
    })));
    let surface = NodeRef::new();
    api.fill(TextAreaSurfaceApi(surface));
    let block = block.unwrap_or_else(blank_widget);
    let selected_widget = selected_widget.unwrap_or_else(blank_widget);
    view! {
        <unstyled::TextContextMenu
            state={state}
            disabled
            read_only
        >|open_menu: Callback<Option<Rect>>|
            <TextMenuParts grow=1.0>
                <unstyled::TextArea
                    @node_ref=&surface
                    state={state}
                    widgets
                    geometry={text_area_geometry(size, padding)}
                    document={use_document_geometry()}
                    text={move |row: TextRowHandle| view! {
                        <DocumentText row />
                    }}
                    line={|line: TextLineHandle| view! {
                        <DocumentLine line />
                    }}
                    gutter={|gutter: TextGutterHandle| view! {
                        <DocumentGutter gutter />
                    }}
                    prose
                    disabled
                    read_only
                    focused
                    keyboard_on_focus
                    line_numbers
                    scroll_past_end
                    find={find.then(|| Build::new(move || view! {
                        <FindBar state={state} read_only />
                    }))}
                    on_content_size
                    remote_cursors
                    drop_caret
                    placeholder
                    scroll={|scroll: TextAreaScrollHandle| view! {
                        <DocumentScroll scroll />
                    }}
                    on_widget_press={on_widget_press}
                    on_focus_change={on_focus_change}
                    on_image_paste={on_image_paste}
                    on_toolbar={move |at: Option<Rect>| open_menu.call(at)}
                    block={block}
                    selected_widget={selected_widget}
                    emoji_menu={emoji_menu()}
                />
            </TextMenuParts>
        </unstyled::TextContextMenu>
    }
}

const TEXT_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Md);
const LINE_PADDING: (f32, f32) = (3.0, Space::Xs.px());
const END_ROOM: f32 = Space::Xl.px();
const ELLIPSIS_GAP: f32 = Space::Sm.px();
const HEADING_SPACE: [f32; 3] = [Space::Xl.px(), Space::Lg.px(), Space::Sm.px()];
const QUOTE_SPACE: f32 = 7.0;
const CODE_SPACE: f32 = 5.0;
const TABLE_SPACE: f32 = Space::Xs.px();
const CELL_PADDING: f32 = Space::Lg.px();
const DELIMITER_SIZE: f32 = 11.0;
const RULE_WIDTH: f32 = Stroke::Hairline.px();
const QUOTE_BAR_WIDTH: f32 = 3.0;
/// Room each side of a quote's bar, inside the span its `>` owns, so a caret either side of
/// the `>` is seen beside the bar rather than on it.
const QUOTE_BAR_INSET: Space = Space::Xs;
const CODE_INSET: f32 = 3.0;
const CODE_RADIUS: Radius = Radius::Sm;
const HOLLOW_BULLET_WIDTH: Stroke = Stroke::Custom(1.25);
/// A bullet's size in its line's font size.
const BULLET_EM: f32 = 0.375;
const NUMBER_ALPHA: f32 = 0.6;

/// The scroll a text area's text moves in, with the edge of its gutter.
#[component]
pub fn DocumentScroll(scroll: TextAreaScrollHandle) -> NodeId {
    let TextAreaScrollHandle {
        gutter,
        offset,
        on_change,
        content,
    } = scroll;
    let edge = create_memo(move || {
        Padding::ZERO.left(Space::Custom((gutter.get() - RULE_WIDTH).max(0.0)))
    });
    view! {
        <Layers>
            <Show value={move || gutter.get() > 0.0}>
                <Frame padding=edge align={Align2::new(Align::Start, Align::Stretch)}>
                    <Frame width={Size::Custom(RULE_WIDTH)} fill=ColorRole::Border />
                </Frame>
            </Show>
            <Scroll offset on_change>{content}</Scroll>
        </Layers>
    }
}

#[component]
pub fn DocumentMarker(marker: TextMarkerHandle) -> NodeId {
    let (ink, font) = (use_ink(), marker.font);
    let content = match marker.kind.get_untracked() {
        MarkerKind::Bullet if marker.written().get_untracked() => {
            let color = create_memo(move || ink.body().scale_alpha(NUMBER_ALPHA));
            view! {
                <primitives::Text font color>{marker.label}</primitives::Text>
            }
        }
        MarkerKind::Bullet => {
            let side = create_memo(move || Size::Custom(font.get().size * BULLET_EM));
            let color = create_memo(move || ink.body().scale_alpha(NUMBER_ALPHA));
            let hollow = marker.hollow();
            let fill = create_memo(move || match hollow.get() {
                true => ColorRole::None,
                false => ColorRole::Custom(color.get()),
            });
            let ring = create_memo(move || {
                hollow
                    .get()
                    .then(|| Border::new(ColorRole::Custom(color.get())).width(HOLLOW_BULLET_WIDTH))
            });
            view! {
                <Frame width=side height=side fill={fill} border=ring radius=Radius::Full />
            }
        }
        MarkerKind::Number(_) => {
            let color = create_memo(move || ink.body().scale_alpha(NUMBER_ALPHA));
            view! {
                <primitives::Text font color>{marker.number()}</primitives::Text>
            }
        }
        MarkerKind::Check(_) => {
            let TextMarkerHandle {
                checked,
                disabled,
                line,
                ..
            } = marker;
            let size = create_memo(move || TextSize::Custom(font.get().size));
            let content = view! {
                <Interactive capture_presses=true press_focus=false>
                    <Checkbox
                        @test_id={format!("text.checkbox.{line}")}
                        checked
                        disabled
                        size
                        tab_stop=false
                    />
                </Interactive>
            };
            // Where fingers are the main pointer it takes presses in all of the marker's column, up
            // to the text, else in the box alone.
            let pointer = use_main_pointer();
            let finger = create_memo(move || {
                Area::when(pointer.get() == MainPointer::Coarse && !disabled.get())
            });
            let press =
                unstyled::Press::new().on_click(move || checked.set(!checked.get_untracked()));
            return view! {
                <Interactive
                    hit_area={finger}
                    capture_presses={finger}
                    press_focus=false
                    presses={press.presses()}
                    on_pointer={press.on_pointer()}
                >
                    <MarkerColumn marker content />
                </Interactive>
            };
        }
        MarkerKind::Void(_) => {
            let gap = marker.gap();
            return view! {
                <primitives::Frame padding=gap />
            };
        }
    };
    view! {
        <MarkerColumn marker content />
    }
}

fn blank_widget() -> RenderFn<usize, NodeId> {
    RenderFn::new(|_| {
        view! {
            <Frame />
        }
    })
}

#[derive(Clone, Copy)]
pub struct TextAreaSurfaceApi(NodeRef);

impl TextAreaSurfaceApi {
    pub fn surface(&self) -> NodeId {
        self.0.get()
    }
}
