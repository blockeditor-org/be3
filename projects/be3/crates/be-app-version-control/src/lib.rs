pub mod checkout;
pub mod repository;

/// The least of a branch's name that stands beside its buttons: with less, they go below it.
const NAME_LEAST: f32 = 120.0;

be_sdk_beui::beui_app!("../manifest.json", {
    repository => repository::RepositoryRoot,
    checkout => checkout::CheckoutRoot,
});

#[cfg(test)]
mod tests;
