use std::cell::RefCell;

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{Image, Rect, Vec2};
use be_sdk_beui::{ContentProjection, EditorHost, Payload, PerformanceReporter, Waker};

use crate::pane::Pane;

use super::DEFAULT_PAGE_SIZE;
use be_type_pdf::PdfContent;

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

    pub(crate) fn go(&self, page: usize) {
        self.page.set(page);
    }

    pub(crate) fn pump(
        &self,
        block: &ContentProjection<PdfContent>,
        payload: impl Get<Ready<Payload>>,
        performance: &PerformanceReporter,
        host: &EditorHost,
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
            host,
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
