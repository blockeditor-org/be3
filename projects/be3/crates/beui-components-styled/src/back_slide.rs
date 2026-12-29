use beui_components_unstyled as unstyled;
use beui_components_unstyled::Beside;
use beui_view::primitives::{self, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{AboveEmbeds, Align, Align2, InsetSides};

use crate::frame::{ColorRole, Frame, fill_color};
use crate::material::page_edge;
use crate::theme::use_theme;
use crate::tokens::{Movement, Stroke};

/// `unstyled::BackSlide` moving on the theme's movements, with the page `behind` dimmed as far as
/// the moving one covers it, and its edge drawn as `PageEdge` has it.
/// The moving page is opaque, out to the edges of what shows it, for as long as it moves: at rest
/// it lies on what is there anyway.
#[component]
pub fn BackSlide(
    #[prop(default = true)] enabled: Prop<bool>,
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::BackSlideApi>,
    #[prop(default = Callback::default())] on_back: Callback<()>,
    behind: Option<BuildFn<NodeId>>,
    children: Child,
) -> NodeId {
    unstyled::provide_settle(Movement::Settle.spring());
    let theme = use_theme();
    let Some(behind) = behind else {
        return view! {
            <unstyled::BackSlide enabled api on_back={on_back}>{children}</unstyled::BackSlide>
        };
    };
    let moves = create_signal(false);
    let fill = create_memo(move || match moves.get() {
        true => ColorRole::Background,
        false => ColorRole::None,
    });
    view! {
        <unstyled::BackSlide
            enabled
            api
            on_back={on_back}
            on_slide={move |moving: Option<unstyled::PageMove>| {
                if moves.get_untracked() != moving.is_some() {
                    moves.set(moving.is_some());
                }
            }}
            edge={|beside: Beside| view! {
                <PageEdge beside />
            }}
            behind={move |cover: ReadSignal<f32>| {
                let shade = create_memo(move || {
                    let shade = ColorRole::ScrimSoft.resolve(&theme);
                    ColorRole::Custom(shade.scale_alpha(cover.get()))
                });
                view! {
                    <Layers>
                        {behind.call()}
                        <Frame fill={shade} fill_insets=true />
                    </Layers>
                }
            }}
        >
            <Frame fill={fill} fill_insets=true>{children}</Frame>
        </unstyled::BackSlide>
    }
}

/// How much of a page its glass edge takes: its bevel.
const EDGE: f32 = 2.0;

/// The edge of a page sliding over another, on the side where that shows `beside` it: where the
/// theme tells pieces apart by lines a line, and else that of a slab of glass, as high as the page
/// with what covers the window's edges, where the window's host draws glass. It draws nothing where
/// that doesn't.
#[component]
pub fn PageEdge(beside: Beside) -> NodeId {
    let theme = use_theme();
    let lined = theme.lined;
    let fill = fill_color(
        Prop::dynamic(move || match lined.get() {
            true => ColorRole::Border,
            false => ColorRole::None,
        }),
        theme,
    );
    let width = create_memo(move || match lined.get() {
        true => Stroke::Hairline.px(),
        false => EDGE,
    });
    let insets = create_memo(move || match lined.get() {
        true => InsetSides::NONE,
        false => InsetSides::ALL,
    });
    let along = match beside {
        Beside::Before => Align::Start,
        Beside::After => Align::End,
    };
    let edge = view! {
        <primitives::Frame takes_insets={insets} align={Align2::new(along, Align::Stretch)}>
            <primitives::Frame width fill effect={page_edge(beside)} />
        </primitives::Frame>
    };
    above_embeds(edge, move || lined.get().then_some(AboveEmbeds::Paints));
    edge
}
