//! Every wasm link's linker (projects/monorepo/buck/tools:wasm-ld): rust-lld, without the
//! -fuse-ld=lld prelude//os_lookup adds (it has no case for WebAssembly and falls back to
//! linux). A project that links wasm its own way runs its own linker on this library, its plans
//! naming it (wasm_linker, projects/monorepo/buck/platforms/plans.bzl).

/// The arguments with each `@FILE` replaced by the arguments the file holds.
pub fn expand(arguments: Vec<String>) -> Result<Vec<String>, String> {
    let mut expanded = Vec::with_capacity(arguments.len());
    for argument in arguments {
        match argument.strip_prefix('@') {
            Some(path) => {
                let contents = std::fs::read_to_string(path).map_err(|error| {
                    format!("the response file {path} could not be read: {error}")
                })?;
                expanded.extend(expand(tokenize(&contents))?);
            }
            None => expanded.push(argument),
        }
    }
    Ok(expanded)
}

/// A response file's arguments, split as a shell would.
pub fn tokenize(contents: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote = None;
    let mut characters = contents.chars();
    while let Some(character) = characters.next() {
        match (quote, character) {
            (_, '\\') => {
                if let Some(next) = characters.next() {
                    current.push(next);
                }
                started = true;
            }
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => current.push(character),
            (None, '"' | '\'') => {
                quote = Some(character);
                started = true;
            }
            (None, _) if character.is_whitespace() => {
                if started {
                    tokens.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            (None, _) => {
                current.push(character);
                started = true;
            }
        }
    }
    if started {
        tokens.push(current);
    }
    tokens
}

/// The arguments lld takes: all but -fuse-ld.
pub fn for_lld(arguments: Vec<String>) -> Vec<String> {
    arguments
        .into_iter()
        .filter(|argument| !argument.starts_with("-fuse-ld="))
        .collect()
}

#[cfg(test)]
mod tests;
