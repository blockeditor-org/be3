//! The book reader's converter (projects/be3/crates/be-worker-book says what it is sent and answers):
//! a worker that opens an EPUB, keeps the last few (`HeldFiles`), and turns a chapter at a time
//! into Markdown. `worker.rs` exports `Converter` as the module `convert.wasm`.
//!
//! `epub` reads the container and what the package says of the book, `xml` a document as a tree,
//! `styles` what of the style sheets matters, `document` a chapter's tree as blocks, and `markdown`
//! writes those.

use be_sdk_worker::{HeldFiles, Work};
use be_worker_book::{Answer, Converted, Job, Task, Unconverted};

mod document;
mod epub;
mod markdown;
mod picture;
mod styles;
mod xml;

#[derive(Default)]
pub struct Converter {
    books: HeldFiles<epub::Epub>,
}

impl Work for Converter {
    type Job = Job;
    type Answer = Answer;

    fn run(&mut self, job: Job) -> Answer {
        let book = self
            .books
            .get(job.book, job.data, epub::Epub::open)
            .map_err(Unconverted::Failed)?
            .ok_or(Unconverted::Unopened)?;
        match job.task {
            Task::Open => Ok(Converted::Opened(book.opened())),
            Task::Chapter(index) => document::chapter(book, index).map(Converted::Chapter),
            Task::Picture { path, largest } => {
                picture::decode(book, &path, largest).map(Converted::Picture)
            }
        }
        .map_err(Unconverted::Failed)
    }
}

#[cfg(test)]
mod tests;
