use std::path::Path;

use proc_macro2::TokenStream;
use wit_bindgen_core::{Files, WorldGenerator as _};

use crate::world::{Wit, waiting};

pub(crate) fn generate(wit: &Wit, root: &Path) -> Result<TokenStream, String> {
    let (mut resolve, world) = wit.read(root)?;
    let options = wit_bindgen_rust::Opts {
        generate_all: true,
        skip: waiting(&resolve, world),
        ..Default::default()
    };
    let mut files = Files::default();
    options
        .build()
        .generate(&mut resolve, world, &mut files)
        .map_err(|error| format!("{error:#}"))?;
    let (_, source) = files.iter().next().ok_or("wit-bindgen generated nothing")?;
    std::str::from_utf8(source)
        .map_err(|error| error.to_string())?
        .parse()
        .map_err(|error| format!("wit-bindgen's bindings do not parse: {error}"))
}
