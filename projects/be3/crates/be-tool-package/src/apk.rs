use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

#[derive(Default)]
struct Options {
    out: String,
    values: BTreeMap<String, String>,
    java: Vec<String>,
    libraries: Vec<String>,
}

impl Options {
    fn get(&self, key: &str) -> Result<&str, String> {
        self.values
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| format!("--{key} is required"))
    }
}

fn parse(arguments: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let Some(key) = argument.strip_prefix("--") else {
            options.out = argument.clone();
            continue;
        };
        let (key, value) = match key.split_once('=') {
            Some((key, value)) => (key.to_owned(), value.to_owned()),
            None => (
                key.to_owned(),
                rest.next().ok_or(format!("--{key} needs a value"))?.clone(),
            ),
        };
        match key.as_str() {
            "java" => options.java.push(value),
            "library" => options.libraries.push(value),
            _ => {
                options.values.insert(key, value);
            }
        }
    }
    if options.out.is_empty() {
        return Err(
            "usage: apk OUT --jdk DIR --build-tools DIR --android-jar FILE --manifest FILE ..."
                .into(),
        );
    }
    Ok(options)
}

fn entry<W: Write + std::io::Seek>(
    archive: &mut ZipWriter<W>,
    name: &str,
    data: &[u8],
    stored: bool,
) -> Result<(), String> {
    let method = if stored {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    let options = SimpleFileOptions::default()
        .compression_method(method)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);
    archive
        .start_file(name, options)
        .map_err(|error| error.to_string())?;
    archive.write_all(data).map_err(|error| error.to_string())
}

fn sorted_files(directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    files(directory, &mut found)?;
    found.sort();
    Ok(found)
}

fn compile_resources(build_tools: &Path, resources: &Path, out: &Path) -> Result<(), String> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    crate::status(
        Command::new(build_tools.join("aapt2"))
            .arg("compile")
            .arg("--dir")
            .arg(resources)
            .arg("-o")
            .arg(out),
    )
}

fn files(directory: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
    for item in
        std::fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?
    {
        let path = item.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            files(&path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

pub fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let options = parse(arguments)?;
    let build_tools = Path::new(options.get("build-tools")?);
    let jdk = Path::new(options.get("jdk")?);
    let android_jar = Path::new(options.get("android-jar")?);
    let scratch = std::env::temp_dir().join(format!("apk-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|error| error.to_string())?;

    let manifest = crate::read(options.get("manifest")?)?
        .replace("${be3Label}", options.get("label")?)
        .replacen(
            "<manifest ",
            &format!("<manifest package=\"{}\" ", options.get("package")?),
            1,
        )
        .replacen(
            "<application ",
            // The libraries are compressed below, so Android unpacks them as it installs.
            "<application android:extractNativeLibs=\"true\" ",
            1,
        );
    let manifest_path = scratch.join("AndroidManifest.xml");
    std::fs::write(&manifest_path, manifest).map_err(|error| error.to_string())?;

    let mut resources = Vec::new();
    if let Ok(directory) = options.get("resources") {
        let compiled = scratch.join("res/app.zip");
        compile_resources(build_tools, Path::new(directory), &compiled)?;
        resources.push(compiled);
    }

    let linked = scratch.join("linked.apk");
    let generated = scratch.join("generated");
    let mut link = Command::new(build_tools.join("aapt2"));
    link.arg("link");
    for compiled in &resources {
        link.arg("-R").arg(compiled);
    }
    if !resources.is_empty() {
        link.arg("--auto-add-overlay");
    }
    if !options.java.is_empty() {
        link.arg("--java").arg(&generated);
    }
    // Whoever has adb on an unlocked phone reads the private files of a debuggable app.
    if options.get("signing")? != "release" {
        link.arg("--debug-mode");
    }
    crate::status(
        link.arg("--manifest")
            .arg(&manifest_path)
            .arg("-I")
            .arg(android_jar)
            .args(["--min-sdk-version", options.get("min-sdk")?])
            .args(["--target-sdk-version", options.get("target-sdk")?])
            .args(["--version-code", options.get("version-code")?])
            .args(["--version-name", options.get("version-name")?])
            .args(["--rename-manifest-package", options.get("application-id")?])
            .arg("-o")
            .arg(&linked),
    )?;

    let mut dexes = Vec::new();
    if !options.java.is_empty() {
        let mut sources = Vec::new();
        for source in &options.java {
            let source = PathBuf::from(source);
            if source.is_dir() {
                sources.extend(sorted_files(&source)?.into_iter().filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == "java")
                }));
            } else {
                sources.push(source);
            }
        }
        if generated.is_dir() {
            sources.extend(sorted_files(&generated)?);
        }
        let classes = scratch.join("classes");
        crate::status(
            Command::new(jdk.join("bin/javac"))
                .args([
                    "-nowarn",
                    "-Xlint:-options",
                    "-source",
                    "11",
                    "-target",
                    "11",
                    "-classpath",
                ])
                .arg(android_jar)
                .arg("-d")
                .arg(&classes)
                .args(&sources),
        )?;
        let mut compiled = Vec::new();
        files(&classes, &mut compiled)?;
        compiled.retain(|path| {
            path.extension()
                .is_some_and(|extension| extension == "class")
        });
        compiled.sort();
        let dexed = scratch.join("dex");
        std::fs::create_dir_all(&dexed).map_err(|error| error.to_string())?;
        crate::status(
            Command::new(jdk.join("bin/java"))
                .arg("-cp")
                .arg(build_tools.join("lib/d8.jar"))
                .args([
                    "com.android.tools.r8.D8",
                    "--debug",
                    "--min-api",
                    options.get("min-sdk")?,
                    "--lib",
                ])
                .arg(android_jar)
                .arg("--output")
                .arg(&dexed)
                .args(&compiled),
        )?;
        dexes = sorted_files(&dexed)?;
    }

    let unaligned = scratch.join("unaligned.apk");
    let mut archive =
        ZipWriter::new(std::fs::File::create(&unaligned).map_err(|error| error.to_string())?);
    let mut source =
        ZipArchive::new(std::fs::File::open(&linked).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    let mut names: Vec<String> = source.file_names().map(str::to_owned).collect();
    names.sort();
    for name in names {
        let mut file = source.by_name(&name).map_err(|error| error.to_string())?;
        let stored = file.compression() == CompressionMethod::Stored;
        let mut data = Vec::new();
        file.read_to_end(&mut data)
            .map_err(|error| error.to_string())?;
        entry(&mut archive, &name, &data, stored)?;
    }
    for dex in dexes {
        let name = dex
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let data = std::fs::read(&dex).map_err(|error| error.to_string())?;
        entry(&mut archive, &name, &data, false)?;
    }
    let mut libraries: Vec<PathBuf> = options.libraries.iter().map(PathBuf::from).collect();
    libraries.sort_by_key(|library| library.file_name().map(|name| name.to_owned()));
    for library in libraries {
        let name = library
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let data =
            std::fs::read(&library).map_err(|error| format!("{}: {error}", library.display()))?;
        entry(&mut archive, &format!("lib/arm64-v8a/{name}"), &data, false)?;
    }
    if let Ok(assets) = options.get("assets") {
        let assets = Path::new(assets);
        let mut found = Vec::new();
        files(assets, &mut found)?;
        let mut named: Vec<(String, PathBuf)> = found
            .into_iter()
            .map(|path| {
                let name = path
                    .strip_prefix(assets)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                (name, path)
            })
            .collect();
        named.sort();
        for (name, path) in named {
            let data = std::fs::read(&path).map_err(|error| error.to_string())?;
            entry(&mut archive, &format!("assets/{name}"), &data, false)?;
        }
    }
    archive.finish().map_err(|error| error.to_string())?;

    crate::status(
        Command::new(build_tools.join("zipalign"))
            .args(["-f", "4"])
            .arg(&unaligned)
            .arg(&options.out),
    )?;
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(ExitCode::SUCCESS)
}
