use be_sdk_beui::worker::Work;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use uuid::Uuid;

use crate::root::PdfRoot;
use be_type_pdf::{BlobFile, PdfContent};

mod a_new_one_is_made_of_the_files_its_type_reads;
mod a_page_a_finger_throws_runs_on_and_a_tap_stops_it;
mod a_page_is_dragged_from_beside_a_bar_the_host_draws_over_it;
mod a_page_is_rendered_with_pdfium;
mod a_pdf_is_at_the_page_its_tab_was_left_at;
mod a_pdf_on_a_phone_on_its_side_shows_its_sidebar_beside_the_page;
mod a_pdf_on_a_phone_shows_its_sidebar_below_the_page;
mod the_renderer_renders_twice_from_one_open;

fn editor(content: PdfContent) -> BeuiTest<PdfRoot> {
    let mut editor = BeuiTest::editing(Uuid::new_v4());
    let mut renderer = be_worker_pdf_render::Renderer::default();
    editor.serve_worker(be_worker_pdf::RENDERER, move |job| Ok(renderer.run(job)));
    editor.hold(None, content);
    editor
}

fn document(content: &str) -> Vec<u8> {
    pages(content, 1)
}

/// So many pages that all show `content`.
fn pages(content: &str, count: usize) -> Vec<u8> {
    let kids = "3 0 R ".repeat(count);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>"),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 150] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).bytes());
    }
    let xref = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        pdf.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    pdf.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    pdf
}
