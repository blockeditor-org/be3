mod browser_tab;

pub use browser_tab::*;

be_sdk_type_guest::be_block_types![BrowserTabContent];

#[cfg(test)]
mod tests;
