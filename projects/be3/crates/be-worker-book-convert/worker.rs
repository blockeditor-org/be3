//! The converter's module: its entry point, which buck links as :module (`worker()`).

be_sdk_worker::worker!(be_worker_book_convert::Converter);
