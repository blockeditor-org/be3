//! A protocol `#[interface]` defines (be-wasm-interface), with each kind of function it takes:
//! calls answered with a value, a `Result` or nothing, a secret argument, a stream, and a
//! resource with a constructor and methods; and tests of the guest calls and the host's `Call`
//! it generates.

#[be_wasm_ops::interface(package = "be3:interface-test")]
pub mod shelf {
    use be_wasm_schema::Schema;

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
        Lent { to: String },
        #[schema(unknown)]
        Other(be_wasm_schema::UnknownVariant),
    }

    pub trait Shelf {
        /// A book's cover, or why there is none.
        async fn cover(title: String) -> Result<Cover, Missing>;
        /// Unlocks the shelf; nothing to answer.
        async fn unlock(#[secret] code: Vec<u8>);
        /// A book's pages, one at a time.
        fn pages(title: String) -> Stream<Vec<u8>>;
        /// Shelves `count` books at `op`, a shelf's number, answering how many fit: its
        /// parameters are named as the generated code's own locals are, which they never meet.
        async fn shelve(op: u64, started: u64, decoded: u64) -> u64;
    }

    #[resource]
    pub trait Book {
        #[constructor]
        fn new(title: String);
        /// The page at `at`, none past the last.
        async fn read(&self, at: u32) -> Option<String>;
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

#[cfg(test)]
mod tests;
