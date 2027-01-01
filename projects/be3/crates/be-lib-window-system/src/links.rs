//! Opening a link in the person's browser.

/// Why a link did not open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// The browser blocked the tab: it was opened too long after the press that led to it. The
    /// person opens it with a press of its own.
    Blocked,
    Failed(String),
}

impl std::fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Blocked => formatter.write_str("The browser blocked a new tab."),
            Self::Failed(why) => formatter.write_str(why),
        }
    }
}

/// Whether `url` is a page of the web, the only links opened: another scheme may start any
/// program.
pub fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Whether `url` may be opened (`is_web`).
pub fn check(url: &str) -> Result<(), Unopened> {
    match is_web(url) {
        true => Ok(()),
        false => Err(Unopened::Failed(
            "The link must use HTTP or HTTPS.".to_owned(),
        )),
    }
}

/// A link the program asked to open, and who hears what came of it.
pub struct LinkOpen {
    pub url: String,
    answer: Box<dyn FnOnce(Result<(), Unopened>)>,
}

impl LinkOpen {
    pub fn new(
        url: impl Into<String>,
        answer: impl FnOnce(Result<(), Unopened>) + 'static,
    ) -> Self {
        Self {
            url: url.into(),
            answer: Box::new(answer),
        }
    }

    pub fn answer(self, opened: Result<(), Unopened>) {
        (self.answer)(opened);
    }
}
