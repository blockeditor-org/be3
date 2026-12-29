pub mod root;

be_sdk::app!("../manifest.json", {
    triangle => root::Triangle,
});

#[cfg(test)]
mod tests;
