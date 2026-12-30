use std::path::Path;
use std::process::Command;

use crate::apk;

#[test]
fn only_a_released_app_is_not_debuggable() {
    let root = std::env::temp_dir().join(format!("apk-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let manifest = root.join("AndroidManifest.xml");
    let app = "<application android:label=\"${be3Label}\" />";
    let android = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";
    std::fs::write(&manifest, format!("<manifest {android}>{app}</manifest>")).unwrap();
    let tools = std::env::var("ANDROID_BUILD_TOOLS").unwrap();
    let platform = std::env::var("ANDROID_PLATFORM").unwrap();
    for (signing, debuggable) in [("dev", true), ("ci", true), ("release", false)] {
        let out = root.join(format!("{signing}.apk"));
        let arguments = [
            out.display().to_string(),
            format!("--build-tools={tools}"),
            "--jdk=unused".to_owned(),
            format!("--android-jar={platform}/android.jar"),
            format!("--manifest={}", manifest.display()),
            "--package=com.be3.host".to_owned(),
            "--application-id=com.be3.host.test".to_owned(),
            "--label=be-host".to_owned(),
            format!("--signing={signing}"),
            "--min-sdk=28".to_owned(),
            "--target-sdk=35".to_owned(),
            "--version-code=1".to_owned(),
            "--version-name=0.1.0".to_owned(),
        ];
        apk::run(&arguments).unwrap();
        let badging = Command::new(Path::new(&tools).join("aapt2"))
            .args(["dump", "badging"])
            .arg(&out)
            .output()
            .unwrap();
        let badging = String::from_utf8(badging.stdout).unwrap();
        assert!(badging.contains("com.be3.host.test"), "{badging}");
        let found = badging.contains("application-debuggable");
        assert_eq!(found, debuggable, "{signing}: {badging}");
    }
    std::fs::remove_dir_all(root).unwrap();
}
