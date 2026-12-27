//! What a device new to a workspace of thousands of notes does until it has taken it in: reads the
//! listings and keys, and looks each note up in the search index another device made.

use std::time::Instant;

use crate::documents::{NOTES, notes};
use crate::phone::SIZE;
use crate::{Host, LONG, Settings, server};

const COUNT: usize = 3_000;

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    let phrase = host.signs_in(server)?;
    host.imports("fresh, import", settings, NOTES, &notes(COUNT))?;
    host.close()?;

    let mut host = Host::start(settings, SIZE)?;
    host.add_account(server, &server.url)?;
    host.recover(&phrase)?;
    let before = host.begins()?;
    let started = Instant::now();
    host.click("Button \"Personal\"")?;
    host.within(LONG, &["wait", "Pane \"Files\""])?;
    host.measured("fresh, files", started, Some(started.elapsed()), before)?;
    host.close()
}
