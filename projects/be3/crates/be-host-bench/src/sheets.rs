//! A phone's sheets: each opened by a tap, moved by its grip with a finger once a frame at 60 a
//! second, let go and closed by a tap over it. The menu of the page shown is drawn on a
//! surface of the root's own, the picker of what to make by an app.

use crate::drags::{Pointer, middle};
use crate::phone::SIZE;
use crate::{Host, LONG, Settings, server};

const ABOVE: &[&str] = &["tap", "195,40"];
const GRIP: &str = "#sheet.handle";
const GONE: &[&str] = &["wait", "not", GRIP];

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    host.signs_in(server)?;
    host.run(&["tap", "TreeItem \"My files\""])?;
    host.wait("#dock.menu")?;
    for (sheet, button) in [
        ("page's menu", "#dock.menu"),
        ("new picker", "#file-tree.new"),
    ] {
        let open: &[&str] = &["tap", button];
        host.twice(
            &format!("open the {sheet}"),
            open,
            Some(&[GRIP]),
            &[ABOVE, GONE],
        )?;
        host.run(open)?;
        host.wait(GRIP)?;
        host.within(LONG, &["settle"])?;
        let (x, y) = middle(host.place(GRIP)?);
        let around = [(x, y), (x, y + 60.0), (x, y - 30.0), (x, y + 30.0)];
        let name = sheet.replace(' ', "-").replace('\'', "");
        host.drags(&name, Pointer::Finger, &around, Pointer::Finger.lifts())?;
        host.gesture(&format!("close the {sheet}"), ABOVE, None)?;
        host.run(GONE)?;
    }
    host.close()
}
