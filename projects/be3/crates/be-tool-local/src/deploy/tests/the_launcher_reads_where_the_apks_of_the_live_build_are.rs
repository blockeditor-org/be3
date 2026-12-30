use super::*;

#[test]
fn the_launcher_reads_where_the_apks_of_the_live_build_are() {
    let listed = ["android", "launcher-android"].map(|platform| {
        let download = Download {
            name: apk_name(platform).unwrap().to_owned(),
            size: 12,
            sha256: sha256(platform.as_bytes()),
        };
        (label(platform), download)
    });
    let page = download_page("tree", &listed, "/data/tree/app/");
    let list = downloads_list("tree", listed.map(|(_, file)| file).to_vec()).unwrap();
    let read: Downloads = serde_json::from_slice(&list).unwrap();
    assert_eq!(read.build, "tree");
    let names: Vec<&str> = read.files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, [APP_APK, LAUNCHER_APK]);
    for file in &read.files {
        let path = format!("/{}/{}", downloads_directory(&read.build), file.name);
        assert!(page.contains(&format!("href=\"{path}\"")), "{page}");
        assert!(page.contains(&file.sha256));
    }
    assert!(page.contains("Android launcher"));
    assert_eq!(apk_name("linux-x86_64"), None);
}
