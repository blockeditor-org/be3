//! A protocol `#[interface]` defines (be-wasm-interface), with each kind of function it takes:
//! calls answered with a value, a `Result` or nothing, a secret argument, a stream, a watch, a call that
//! stands open, and a resource with a constructor and methods; and tests of the guest calls and the
//! host's `Call` it generates.

#[be_wasm_ops::interface(package = "be3:interface-test")]
pub mod shelf {
    use be_wasm_schema::Schema;

    /// A code as typed: its bytes, zeroed when it is dropped, as a `#[secret]` argument's type
    /// is, and never printed.
    #[derive(Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Code(pub Vec<u8>);

    impl Drop for Code {
        fn drop(&mut self) {
            be_wasm_ops::scrub(&mut self.0);
        }
    }

    // unsafe(memory)
    unsafe impl be_wasm_ops::ZeroesOnDrop for Code {}

    impl std::fmt::Debug for Code {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("Code(..)")
        }
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Cover {
        pub title: String,
        pub image: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub enum Missing {
        Unknown,
        Lent {
            to: String,
        },
        #[schema(unknown)]
        Other(be_wasm_schema::UnknownVariant),
    }

    pub trait Shelf {
        /// A book's cover, or why there is none.
        async fn cover(title: String) -> Result<Cover, Missing>;
        /// Unlocks the shelf; nothing to answer.
        async fn unlock(#[secret] code: Code);
        /// A book's pages, one at a time.
        fn pages(title: String) -> Stream<Vec<u8>>;
        /// Shelves `count` books at `op`, a shelf's number, answering how many fit: its
        /// parameters are named as the generated code's own locals are, which they never meet.
        async fn shelve(op: u64, started: u64, decoded: u64) -> u64;
        /// How many books the shelf holds, once that differs from the generation `seen`:
        /// its op stands open until the shelf changes.
        #[standing]
        async fn restocked(seen: u64) -> u64;
        /// How many books the shelf holds, now and each time that changes.
        fn count() -> Watch<u64>;
    }

    #[resource]
    pub trait Book {
        #[constructor]
        fn new(title: String);
        /// The page at `at`, none past the last.
        async fn read(&self, at: u32) -> Option<String>;
        /// Opens the book's lock with `code`, answering whether it opened.
        async fn open_lock(&self, #[secret] code: Code) -> bool;
    }
}

/// An interface a guest exports: its host calls it.
#[be_wasm_ops::interface(package = "be3:interface-test", export)]
pub mod lamp {
    pub trait Lamp {
        /// Turns the lamp on or off, answering whether it was on.
        async fn switch(on: bool) -> bool;
    }

    #[resource]
    pub trait Bulb {
        #[constructor]
        fn new(watts: u32);
        /// How bright it is, in lumens.
        async fn brightness(&self) -> u32;
    }
}

/// An interface a client calls over a socket: its server answers it.
#[be_wasm_ops::interface(package = "be3:interface-test", network)]
pub mod desk {
    pub trait Desk {
        /// The shelf a book is on, none if the library lacks it.
        async fn find(title: String) -> Option<String>;
        /// The title of each book as it arrives.
        fn arrivals() -> Stream<String>;
    }
}

#[cfg(test)]
mod tests;
