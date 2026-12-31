use std::cell::RefCell;

use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{Image, Rect, Vec2};
use be_sdk_beui::{ContentProjection, Editor, EditorExt, Payload, PerformanceReporter, Waker};

use crate::pane::Pane;

use super::DEFAULT_PAGE_SIZE;
use be_type_pdf::PdfContent;
use be_wasm_schema::Schema;
use uuid::Uuid;

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Shown {
    pub(crate) tiles: Vec<(Rect, Image)>,
    pub(crate) page_size: Option<Vec2>,
    pub(crate) page_count: Option<usize>,
    pub(crate) page: usize,
    pub(crate) error: Option<String>,
}

impl Shown {
    pub(crate) fn size(&self) -> Vec2 {
        self.page_size.unwrap_or(DEFAULT_PAGE_SIZE)
    }
}

/// The page an editor shows, by its tab's view block: none at the first.
#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
struct ShownPage(u32);

impl ViewStateKind for ShownPage {
    const ID: Uuid = Uuid::from_u128(0x7b0c_61e4_90d2_4c57_8f1a_3e5d_a9c4_6b20);
}

#[derive(Clone, Copy)]
pub(crate) struct Pages {
    pane: Stored<RefCell<Pane>>,
    page: Signal<usize>,
    shown: Signal<Shown>,
}

pub(crate) struct Viewport {
    pub(crate) page_rect: Rect,
    pub(crate) visible: Rect,
    pub(crate) pixels_per_point: f32,
}

impl Pages {
    pub(crate) fn new() -> Self {
        let shown = create_signal(Shown::default());
        let page = create_signal(0);
        Self {
            pane: store(RefCell::new(Pane::default())),
            page,
            shown,
        }
    }

    pub(crate) fn shown(&self) -> Memo<Shown> {
        let shown = self.shown;
        create_memo(move || shown.get())
    }

    pub(crate) fn page(&self) -> usize {
        self.page.get_untracked()
    }

    /// Shows the page its tab was left at.
    pub(crate) fn keep(&self, editor: Editor) {
        let page = self.page;
        let kept = editor.view_state::<ShownPage>().of(editor.block_id());
        kept.keep(
            move |kept| page.set(kept.map_or(0, |kept| kept.0 as usize)),
            move || match page.get() {
                0 => None,
                page => u32::try_from(page).ok().map(ShownPage),
            },
        );
    }

    pub(crate) fn go(&self, page: usize) {
        self.page.set(page);
    }

    pub(crate) fn pump(
        &self,
        block: &ContentProjection<PdfContent>,
        payload: impl Get<Ready<Payload>>,
        performance: &PerformanceReporter,
        editor: Editor,
        waker: Waker,
        viewport: Viewport,
    ) {
        let pane = self.pane.value();
        let mut pane = pane.borrow_mut();
        let mut shown = self.shown.get_untracked();
        if let Some(facts) = pane.poll(performance) {
            shown.page_count = Some(facts.page_count);
            if self.page.get_untracked() >= facts.page_count {
                self.page.set(facts.page_index);
            }
            shown.page_size = Some(facts.page_size_pts);
        }
        let Ok(revision) = block.revision() else {
            return;
        };
        pane.ensure(
            revision,
            self.page.get(),
            shown.page_size,
            viewport.page_rect,
            viewport.visible,
            viewport.pixels_per_point,
            editor,
            waker,
            performance,
            || payload.get().ok().map(|data| data.to_vec()),
        );
        shown.tiles = pane.tiles();
        shown.page = self.page.get_untracked();
        shown.error = pane.error().map(str::to_owned);
        drop(pane);
        self.shown.set(shown);
    }
}
