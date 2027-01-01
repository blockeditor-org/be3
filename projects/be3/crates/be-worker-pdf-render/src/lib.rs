//! The PDF app's renderer (projects/be3/crates/be-worker-pdf says what it is sent and answers): a worker that
//! starts PDFium once and renders each job with it, keeping the documents it opened last
//! (`HeldFiles`) so a job need not carry its PDF again. `worker.rs` exports `Renderer` as the
//! module `render.wasm`; only it and the PDF app's tests, which serve `Renderer` in their own
//! instance, depend on this crate, so the app itself links no PDFium.

use std::time::Instant;

use be_sdk_worker::{HeldFiles, Work};
use be_worker_pdf::{Answer, Job, Unrendered};

mod pdfium;

pub struct Renderer {
    documents: HeldFiles<pdfium::Pdf>,
}

impl Default for Renderer {
    fn default() -> Self {
        pdfium::start();
        Self {
            documents: HeldFiles::default(),
        }
    }
}

impl Work for Renderer {
    type Job = Job;
    type Answer = Answer;

    fn run(&mut self, job: Job) -> Answer {
        let mut measures = Vec::new();
        let started = Instant::now();
        let document = self.documents.get(job.document, job.data, |data| {
            let started = Instant::now();
            let pdf = pdfium::Pdf::open(data)?;
            pdfium::record(&mut measures, "Document load", started);
            Ok(pdf)
        });
        let result = match document {
            Ok(Some(pdf)) => {
                pdfium::render(pdf, job.page, job.target, &mut measures).map_err(Unrendered::Failed)
            }
            Ok(None) => Err(Unrendered::Unopened),
            Err(why) => Err(Unrendered::Failed(why)),
        };
        pdfium::record(&mut measures, "Worker total", started);
        Answer { result, measures }
    }
}
