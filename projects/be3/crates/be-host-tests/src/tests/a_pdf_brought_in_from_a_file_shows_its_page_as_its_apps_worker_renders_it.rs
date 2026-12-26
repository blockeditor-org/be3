use super::*;

/// A PDF of one page with a red rectangle on it.
fn document() -> Vec<u8> {
    let content = "1 0 0 rg 50 50 300 200 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Contents 4 0 R >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    let mut pdf = "%PDF-1.4\n".to_owned();
    let mut offsets = String::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push_str(&format!("{:010} 00000 n \n", pdf.len()));
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
    }
    let xref = pdf.len();
    let size = objects.len() + 1;
    pdf.push_str(&format!(
        "xref\n0 {size}\n0000000000 65535 f \n{offsets}trailer\n<< /Size {size} /Root 1 0 R \
         >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    pdf.into_bytes()
}

/// The PDF editor renders in a worker, an instance of a module of its app's own, which it spawns
/// through the sandbox its root granted it.
#[test]
fn a_pdf_brought_in_from_a_file_shows_its_page_as_its_apps_worker_renders_it() {
    let folder = std::env::temp_dir().join(format!("be3-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the PDF it brings in");
    let file = folder.join("Red.pdf");
    std::fs::write(&file, document()).expect("the test writes the PDF it brings in");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    host.run(&["upload", &path, "\"Import a file…\""]);
    host.wait("TreeItem \"Red.pdf\"");
    host.wait("#pdf.tile.0");
    assert!(!host.shown("#pdf.error"), "{}", host.tree());
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
