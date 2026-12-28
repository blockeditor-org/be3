//! A phone's sheets: each opened by a tap, moved by its grip with a finger once a frame at 60 a
//! second, let go and closed by a tap over it. The host menu is drawn on a surface of the root's
//! own, the files' New menu by their app.

use crate::drags::{Pointer, middle};
use crate::phone::SIZE;
use crate::{Host, LONG, Settings, server};

const ABOVE: &[&str] = &["tap", "195,40"];
const GRIP: &str = "#sheet.handle";

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    host.signs_in(server)?;
    for (sheet, button) in [
        ("host menu", "#file-tree.host-menu"),
        ("new menu", "#file-tree.new"),
    ] {
        let open: &[&str] = &["tap", button];
        host.twice(&format!("open the {sheet}"), open, Some(&[GRIP]), &[ABOVE])?;
        host.run(open)?;
        host.within(LONG, &["settle"])?;
        let (x, y) = middle(host.place(GRIP)?);
        let around = [(x, y), (x, y + 60.0), (x, y - 30.0), (x, y + 30.0)];
        let name = sheet.replace(' ', "-");
        host.drags(&name, Pointer::Finger, &around, Pointer::Finger.lifts())?;
        host.gesture(&format!("close the {sheet}"), ABOVE, None)?;
    }
    host.close()
}
