//! The book reader's converter (projects/be3/crates/be-worker-book says what it is sent and answers):
//! a worker that opens an EPUB, keeps the last few (`OPEN_BOOKS`), and turns a chapter at a time
//! into Markdown. `worker.rs` exports `Converter` as the module `convert.wasm`.
//!
//! `epub` reads the container and what the package says of the book, `xml` a document as a tree,
//! `styles` what of the style sheets matters, `document` a chapter's tree as blocks, and `markdown`
//! writes those.

use be_sdk_worker::Work;
use be_worker_book::{Answer, Book, Converted, Job, OPEN_BOOKS, Task, Unconverted};

mod document;
mod epub;
mod markdown;
mod picture;
mod styles;
mod xml;

#[derive(Default)]
pub struct Converter {
    /// The books it holds open, the least recently used first.
    open: Vec<(Book, epub::Epub)>,
}

impl Converter {
    /// The book `book`, opened from `data` when sent, which lets go of what the same client held
    /// before and of the least recently used past `OPEN_BOOKS`.
    fn book(&mut self, book: Book, data: Option<Vec<u8>>) -> Result<&mut epub::Epub, Unconverted> {
        if let Some(data) = data {
            self.open.retain(|(held, _)| held.client != book.client);
            let epub = epub::Epub::open(data).map_err(Unconverted::Failed)?;
            if self.open.len() >= OPEN_BOOKS {
                self.open.remove(0);
            }
            self.open.push((book, epub));
        } else {
            let index = self
                .open
                .iter()
                .position(|(held, _)| *held == book)
                .ok_or(Unconverted::Unopened)?;
            let used = self.open.remove(index);
            self.open.push(used);
        }
        Ok(&mut self.open.last_mut().expect("it holds the book it opened").1)
    }
}

impl Work for Converter {
    type Job = Job;
    type Answer = Answer;

    fn run(&mut self, job: Job) -> Answer {
        let book = self.book(job.book, job.data)?;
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
