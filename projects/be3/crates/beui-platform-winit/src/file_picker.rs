use std::path::PathBuf;

use be_lib_ui_types::{DroppedFile, FileFilter, FilePick};
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};

pub fn open(request: FilePickRequest, answer: FilePickAnswer) {
    let unanswered = answer.clone();
    let spawned = std::thread::Builder::new()
        .name("beui-file-picker".into())
        .spawn(move || answer.send(pick(&request.filter)));
    if let Err(error) = spawned {
        unanswered.send(Err(format!("Could not open a file picker: {error}")));
    }
}

fn pick(filter: &FileFilter) -> FilePick {
    let Some(path) = choose(filter)? else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned();
    // Read where it is, by range, as a dropped file is: a large one is never held whole.
    Ok(Some(DroppedFile {
        name,
        path: Some(path),
        bytes: None,
        kept: None,
    }))
}

#[cfg(not(target_os = "linux"))]
fn choose(filter: &FileFilter) -> Result<Option<PathBuf>, String> {
    let extensions: Vec<&str> = filter.extensions.iter().map(String::as_str).collect();
    let mut dialog = rfd::AsyncFileDialog::new();
    if !extensions.is_empty() {
        dialog = dialog.add_filter(&filter.name, &extensions);
    }
    Ok(pollster::block_on(dialog.pick_file()).map(|file| file.path().to_path_buf()))
}

#[cfg(target_os = "linux")]
fn choose(filter: &FileFilter) -> Result<Option<PathBuf>, String> {
    let portal = match pollster::block_on(portal(filter)) {
        Ok(path) => return Ok(path),
        Err(error) => error,
    };
    zenity(filter).map_err(|zenity| {
        eprintln!("No file dialog: the portal failed with \"{portal}\", zenity with \"{zenity}\"");
        "Choosing a file needs xdg-desktop-portal with a file chooser backend, such as xdg-desktop-portal-gtk, or zenity. Install either one.".to_owned()
    })
}

#[cfg(target_os = "linux")]
async fn portal(filter: &FileFilter) -> Result<Option<PathBuf>, ashpd::Error> {
    use ashpd::desktop::{
        ResponseError,
        file_chooser::{FileFilter as PortalFilter, OpenFileRequest},
    };

    let accepted = filter
        .extensions
        .iter()
        .fold(PortalFilter::new(&filter.name), |accepted, extension| {
            accepted.glob(&glob(extension))
        });
    let request = OpenFileRequest::default()
        .modal(true)
        .multiple(false)
        .filters((!filter.extensions.is_empty()).then_some(accepted))
        .send()
        .await?;
    match request.response() {
        Ok(files) => Ok(files.uris().first().and_then(|uri| uri.to_file_path().ok())),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(target_os = "linux")]
fn zenity(filter: &FileFilter) -> Result<Option<PathBuf>, String> {
    let mut command = std::process::Command::new("zenity");
    command.args(["--no-markup", "--file-selection"]);
    if !filter.extensions.is_empty() {
        let globs: Vec<String> = filter.extensions.iter().map(|end| glob(end)).collect();
        command.arg("--file-filter");
        command.arg(format!("{} | {}", filter.name, globs.join(" ")));
    }
    let output = command.output().map_err(|error| error.to_string())?;
    let chosen = String::from_utf8_lossy(&output.stdout);
    let chosen = chosen.trim_end_matches('\n');
    Ok((output.status.success() && !chosen.is_empty()).then(|| PathBuf::from(chosen)))
}

#[cfg(target_os = "linux")]
fn glob(extension: &str) -> String {
    match extension {
        "" | "*" => "*".to_owned(),
        extension => format!("*.{extension}"),
    }
}
