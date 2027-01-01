use super::*;
use be_sdk_beui::be_block_content::{EditorView, EditorViewContent};
use be_sdk_beui::testing::{Host, open};
use be_type_pdf::PdfFile;

const VIEW: Uuid = Uuid::from_u128(7);

fn opened(host: &Host, held: EditorViewContent) -> BeuiTest<PdfRoot> {
    host.set_view_block(Some(VIEW));
    let mut editor = BeuiTest::new(open(host, Uuid::from_u128(1)));
    let mut renderer = be_worker_pdf_render::Renderer::default();
    editor.serve_worker(be_worker_pdf::RENDERER, move |job| Ok(renderer.run(job)));
    editor.hold(Some(VIEW), held);
    let content = PdfFile::from_file("hello.pdf", pages("20 20 160 50 re f", 3));
    editor.hold(None, content);
    editor.settle_until("the page to be rendered", |editor| {
        editor.shown("pdf.tile.0") && !editor.wants_another_frame()
    });
    editor
}

#[test]
fn a_pdf_is_at_the_page_its_tab_was_left_at() {
    let host = Host::default();
    host.set_editable(true);
    let mut editor = opened(&host, EditorView::document(Some(Uuid::from_u128(1))));
    assert_eq!(editor.label("pdf.position"), "Page 1 of 3");
    editor.click("pdf.next");
    let held = editor.kept_view(Some(VIEW));

    let editor = opened(&host, held);
    assert_eq!(editor.label("pdf.position"), "Page 2 of 3");
}
