use super::*;
use crate::primitives::List;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_driver_answers_a_file_dialog_with_a_file() {
    let document = build_node(|| {
        let picked = create_signal(String::from("nothing picked"));
        let picker = create_file_picker(move |file| {
            if let Ok(file) = file {
                // A native dialog's file stays where it is.
                let bytes = match &file.source {
                    FileSource::Path(path) => std::fs::metadata(path).map_or(0, |file| file.len()),
                    _ => 0,
                };
                picked.set(format!("{} has {bytes} bytes", file.name));
            }
        });
        view! {
            <List spacing=8.0>
                <Button
                    label="Open"
                    role=ButtonRole::Primary
                    on_click={move || picker.open(FileFilter::new("Notes", &["txt"], &[]))}
                />
                <Text>{picked}</Text>
            </List>
        }
    });
    let mut driven = headless(crate::native::testing::Showing(document));
    let directory = std::env::temp_dir().join(format!(
        "a_driver_answers_a_file_dialog.{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("the directory is made");
    let file = directory.join("a_driver_answers_a_file_dialog.txt");
    std::fs::write(&file, "hello").expect("the file is written");

    let changed = driven
        .ask(&["upload", &file.display().to_string(), "\"Open\""])
        .expect("the dialog the click opened is answered");
    assert!(
        changed.contains("a_driver_answers_a_file_dialog.txt has 5 bytes"),
        "{changed}"
    );
    assert!(
        driven.ask(&["dismiss"]).is_err(),
        "no dialog is left open to dismiss"
    );
    driven
        .ask(&["dismiss", "\"Open\""])
        .expect("the dialog the click opened is cancelled");
    assert!(driven.ask(&["dismiss"]).is_err());
    let _ = std::fs::remove_dir_all(&directory);
}
