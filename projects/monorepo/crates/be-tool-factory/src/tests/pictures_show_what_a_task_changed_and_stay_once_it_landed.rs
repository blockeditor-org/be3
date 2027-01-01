use image::{Rgba, RgbaImage};

use super::*;

/// A `scripts/buck` whose project draws `PAINTING` as the images beside the checkout, and only
/// says what it was given for the rest.
const BUCK: &str = "\
echo \"$@\" >> ../built
case \"$*\" in *:changed*)
    mkdir -p \"$7/projects/p/crates/a/snapshots/a.paint\"
    cp ../was.png \"$7/projects/p/crates/a/snapshots/a.paint/3.before.png\"
    cp ../is.png \"$7/projects/p/crates/a/snapshots/a.paint/3.after.png\"
    cp ../is.png \"$7/projects/p/crates/a/snapshots/a.paint/10.after.png\"
esac
";

#[test]
fn pictures_show_what_a_task_changed_and_stay_once_it_landed() {
    let world = World::new();
    let image = |name: &str, width: u32| {
        let path = world.directory.join(name);
        let color = Rgba([width as u8, 0, 0, 255]);
        RgbaImage::from_pixel(width, 2, color).save(&path).unwrap();
        path.to_str().unwrap().to_owned()
    };
    image("was.png", 3);
    image("is.png", 4);
    let screenshot = image("screenshot.png", 5);
    world
        .git("orchestrator")
        .run(&["switch", "-q", "main"])
        .unwrap();
    world.write("orchestrator", "scripts/buck", BUCK);
    world.write("orchestrator", ".gitignore", "target\n");
    world.commit("orchestrator", "main", "chore: a drawer");

    world.add("=== a: One\nbuilder: ada\n");
    world.ok("ada", &["next"]);
    let task = world.state().tasks[0].clone();
    let git = world.git("ada");
    git.run(&["fetch", "--quiet", "origin"]).unwrap();
    let start = [
        "switch",
        "-q",
        "--no-track",
        "-C",
        &task.branch,
        "origin/main",
    ];
    git.run(&start).unwrap();
    world.write("ada", A, "a2\n");
    world.commit("ada", &task.branch, "fix: a");

    let painting = format!("{PAINTING}: the corner is round");
    let screenshot = format!("{screenshot}: all of it");
    world.ok("ada", &["pictures", &painting, &screenshot]);
    let built = std::fs::read_to_string(world.directory.join("built")).unwrap();
    let base = git.needed_tip("main").unwrap();
    assert!(built.contains(&format!(
        "run //projects/p:changed -- --base {base} --images "
    )));
    assert!(built.trim_end().ends_with(PAINTING), "{built}");

    let pictures = world.state().tasks[0].pictures.clone().unwrap();
    let sizes = pictures.shown.iter().map(|picture| {
        let width = |image: &state::Image| image.width;
        (
            &*picture.says,
            picture.before.as_ref().map(width),
            width(&picture.after),
        )
    });
    // The first frame that was drawn is the third.
    assert_eq!(
        sizes.collect::<Vec<_>>(),
        [("the corner is round", Some(3), 4), ("all of it", None, 5)]
    );
    assert_eq!(pictures.shown[1].after.url, "https://pictures/3");
    let kept = image::load_from_memory(&world.gallery.kept.borrow()[2]).unwrap();
    assert_eq!(kept.to_rgba8().get_pixel(0, 0), &Rgba([5, 0, 0, 255]));
    let shown = world.ok("ada", &["show", "1"]);
    assert!(
        shown.contains("the corner is round\n  before https://pictures/1"),
        "{shown}"
    );

    world.ok("ada", &["review", "1", "pass"]);
    world.ok("ada", &["submit", "done"]);
    world.ok("orchestrator", &["run"]);
    world.passes();
    world.ok("orchestrator", &["run"]);
    assert_eq!(world.state().landed[0].pictures, Some(pictures));
}
