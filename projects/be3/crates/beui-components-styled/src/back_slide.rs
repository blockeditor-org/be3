use beui_components_unstyled as unstyled;
use beui_components_unstyled::Beside;
use beui_view::primitives::{self, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{AboveEmbeds, Align, Align2, InsetSides};

use crate::frame::{ColorRole, Frame};
use crate::material::{PanelCover, page_edge};
use crate::theme::use_theme;
use crate::tokens::{Movement, Stroke};

/// What the pages of a `BackSlide` lie on, where that is not the window's background: provided by
/// what draws it.
#[derive(Clone, Copy)]
pub enum Ground {
    Filled(ColorRole),
    /// A `Material::Panel`, as in a sheet.
    Panel,
}

/// `unstyled::BackSlide` moving on the theme's movements, with the page `behind` dimmed as far as
/// the moving one covers it, and its edge drawn as `PageEdge` has it.
/// The moving page is opaque, out to the edges of what shows it, for as long as it moves: at rest
/// it lies on what is there anyway.
#[component]
pub fn BackSlide(
    #[prop(default = true)] enabled: Prop<bool>,
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::BackSlideApi>,
    #[prop(default = Callback::default())] on_back: Callback<()>,
    /// As on `unstyled::BackSlide`.
    #[prop(default = Callback::default())]
    on_slide: Callback<Option<unstyled::PageMove>>,
    behind: Option<BuildFn<NodeId>>,
    children: Child,
) -> NodeId {
    unstyled::provide_settle(Movement::Settle.spring());
    let theme = use_theme();
    let Some(behind) = behind else {
        return view! {
            <unstyled::BackSlide enabled api on_back={on_back} on_slide={on_slide}>
                {children}
            </unstyled::BackSlide>
        };
    };
    let moves = create_signal(false);
    let ground = use_context::<Ground>().unwrap_or(Ground::Filled(ColorRole::Background));
    let page = match ground {
        Ground::Panel => view! {
            <PanelCover solid={moves}>{children}</PanelCover>
        },
        Ground::Filled(ground) => {
            let fill = create_memo(move || match moves.get() {
                true => ground,
                false => ColorRole::None,
            });
            view! {
                <Frame fill={fill} fill_insets=true>{children}</Frame>
            }
        }
    };
    view! {
        <unstyled::BackSlide
            enabled
            api
            on_back={on_back}
            on_slide={move |moving: Option<unstyled::PageMove>| {
                on_slide.call(moving);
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
            {page}
        </unstyled::BackSlide>
    }
}

/// The edge of a page sliding over another, on the side where that shows `beside` it: where the
/// theme tells pieces apart by lines a line, and else that of a slab of glass, as high as the page
/// with what covers the window's edges, where the window's host draws glass. It draws nothing where
/// that doesn't.
#[component]
pub fn PageEdge(beside: Beside) -> NodeId {
    let theme = use_theme();
    let lined = theme.lined;
    let fill = Prop::dynamic(move || match lined.get() {
        true => ColorRole::Border.resolve(&theme),
        false => ColorRole::None.resolve(&theme),
    });
    let insets = create_memo(move || match lined.get() {
        true => InsetSides::NONE,
        false => InsetSides::ALL,
    });
    let along = match beside {
        Beside::Before => Align::Start,
        Beside::After => Align::End,
    };
    let line = view! {
        <primitives::Frame width={Stroke::Hairline.px()} fill />
    };
    above_embeds(line, move || lined.get().then_some(AboveEmbeds::Paints));
    // The glass is all of the page, of which only the edge is drawn: a bar over the page is over that,
    // however far from the edge.
    view! {
        <primitives::Frame
            takes_insets={insets}
            align={Align2::new(along, Align::Stretch)}
            effect={page_edge(beside)}
        >
            {line}
        </primitives::Frame>
    }
}
