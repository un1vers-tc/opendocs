//! Optional exact PDF of a filled Word template through LibreOffice (task 5.13).
//!
//! opendocx never needs LibreOffice: by default the PDF of an imported
//! template is opendocx's own Typst layout in the template's colour and font.
//! On a computer where `soffice` is installed, the user may ask for a PDF
//! that looks exactly like the Word file. The conversion:
//! - runs `soffice --headless --convert-to pdf` with a fresh, private profile
//!   (so it never touches the user's LibreOffice settings or open documents)
//!   that turns on tagged PDF and the document title, with a time limit;
//! - receives a .docx whose fonts the UI already renamed to the Liberation
//!   families (src/lib/export/templateLook.ts);
//! - checks the result: tagged, with language and title, and without Arial.
//!   A PDF that fails is not saved.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Longest wait for LibreOffice (its first start with a new profile is the slow part).
pub const TIMEOUT: Duration = Duration::from_secs(120);

/// Turns on tagged PDF and the title in the window; written into the fresh profile.
const PROFILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<item oor:path="/org.openoffice.Office.Common/Filter/PDF/Export"><prop oor:name="UseTaggedPDF" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Filter/PDF/Export"><prop oor:name="DisplayPDFDocumentTitle" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Filter/PDF/Export"><prop oor:name="ExportBookmarks" oor:op="fuse"><value>true</value></prop></item>
</oor:items>
"#;

/// Library paths of a packaged opendocx (AppImage) that would break the
/// system's LibreOffice if it inherited them.
const PACKAGE_VARS: [&str; 10] = [
    "LD_LIBRARY_PATH",
    "LD_PRELOAD",
    "PYTHONHOME",
    "PYTHONPATH",
    "GTK_PATH",
    "GTK_EXE_PREFIX",
    "GTK_DATA_PREFIX",
    "GDK_PIXBUF_MODULE_FILE",
    "GIO_MODULE_DIR",
    "GSETTINGS_SCHEMA_DIR",
];

#[derive(Debug, PartialEq, Eq)]
pub enum OfficeError {
    /// LibreOffice is not installed (or this is a phone).
    Missing,
    /// It did not produce a PDF, or took too long.
    Failed,
    /// The PDF has no tags, language or title (an old LibreOffice).
    Untagged,
    /// The PDF uses Arial.
    Font,
}

impl OfficeError {
    /// Error code for the UI (src/lib/i18n/es.ts).
    pub fn code(&self) -> &'static str {
        match self {
            OfficeError::Missing => "soffice_missing",
            OfficeError::Failed => "exact_pdf_failed",
            OfficeError::Untagged => "exact_pdf_untagged",
            OfficeError::Font => "exact_pdf_font",
        }
    }
}

impl From<std::io::Error> for OfficeError {
    fn from(_: std::io::Error) -> Self {
        OfficeError::Failed
    }
}

/// Where LibreOffice is installed on this computer, if it is. Never on phones.
/// Sandboxed packages (snap, flatpak) are left out: they cannot read the work folder.
pub fn find_soffice() -> Option<PathBuf> {
    if cfg!(any(target_os = "android", target_os = "ios")) {
        return None;
    }
    let names: &[&str] = if cfg!(windows) {
        &["soffice.exe"]
    } else {
        &["soffice", "libreoffice"]
    };
    let mut candidates: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths)
                .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
                .collect()
        })
        .unwrap_or_default();
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Some(dir) = std::env::var_os(var) {
                candidates.push(PathBuf::from(dir).join("LibreOffice/program/soffice.exe"));
            }
        }
    } else if cfg!(target_os = "macos") {
        candidates.push("/Applications/LibreOffice.app/Contents/MacOS/soffice".into());
    } else {
        candidates.extend(
            [
                "/usr/bin/soffice",
                "/usr/lib/libreoffice/program/soffice",
                "/opt/libreoffice/program/soffice",
            ]
            .map(PathBuf::from),
        );
    }
    candidates
        .into_iter()
        .filter(|path| !path.starts_with("/snap") && !path.starts_with("/var/lib/flatpak"))
        .find(|path| path.is_file())
}

/// `file:///…` address of a folder, as LibreOffice's `-env:UserInstallation` wants it.
fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut url = String::from("file://");
    if !text.starts_with('/') {
        url.push('/'); // Windows: file:///C:/…
    }
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// Removes the work folder (it holds a filled invoice) whatever happens.
struct WorkDir(PathBuf);

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Converts `docx` to a checked PDF in the new folder `work` (removed after).
pub fn docx_to_pdf(
    soffice: &Path,
    docx: &[u8],
    work: &Path,
    timeout: Duration,
) -> Result<Vec<u8>, OfficeError> {
    let work = WorkDir(work.to_path_buf());
    let profile = work.0.join("profile");
    std::fs::create_dir_all(profile.join("user"))?;
    std::fs::write(profile.join("user/registrymodifications.xcu"), PROFILE)?;
    let input = work.0.join("documento.docx");
    std::fs::write(&input, docx)?;
    let out = work.0.join("pdf");
    std::fs::create_dir_all(&out)?;

    let mut command = Command::new(soffice);
    command
        .arg(format!("-env:UserInstallation={}", file_url(&profile)))
        .args([
            "--headless",
            "--invisible",
            "--nologo",
            "--norestore",
            "--nolockcheck",
            "--nodefault",
            "--convert-to",
            "pdf:writer_pdf_Export",
            "--outdir",
        ])
        .arg(&out)
        .arg(&input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for var in PACKAGE_VARS {
        command.env_remove(var);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(|_| OfficeError::Missing)?;
    let started = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(OfficeError::Failed);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let pdf = std::fs::read(out.join("documento.pdf")).map_err(|_| OfficeError::Failed)?;
    check_pdf(&pdf)?;
    Ok(pdf)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// Names after every `/BaseFont` key (`ABCDEF+LiberationSans`).
fn base_fonts(pdf: &[u8]) -> Vec<String> {
    const KEY: &[u8] = b"/BaseFont";
    let mut names = Vec::new();
    let mut at = 0;
    while let Some(found) = pdf[at..].windows(KEY.len()).position(|w| w == KEY) {
        let mut i = at + found + KEY.len();
        while i < pdf.len() && pdf[i].is_ascii_whitespace() {
            i += 1;
        }
        if pdf.get(i) == Some(&b'/') {
            let start = i + 1;
            let mut end = start;
            while end < pdf.len() && !b" \t\r\n/<>[]()%{}".contains(&pdf[end]) {
                end += 1;
            }
            names.push(String::from_utf8_lossy(&pdf[start..end]).into_owned());
            i = end;
        }
        at = i;
    }
    names
}

/// A PDF made by LibreOffice must be tagged, name its language and title, and
/// not use Arial. Inside compressed object streams nothing can be read, so
/// such a PDF is trusted to the profile settings.
pub fn check_pdf(pdf: &[u8]) -> Result<(), OfficeError> {
    if !pdf.starts_with(b"%PDF-") {
        return Err(OfficeError::Failed);
    }
    if contains(pdf, b"/ObjStm") {
        return Ok(());
    }
    if [&b"/StructTreeRoot"[..], b"/Lang", b"/Title"]
        .iter()
        .any(|key| !contains(pdf, key))
    {
        return Err(OfficeError::Untagged);
    }
    if base_fonts(pdf)
        .iter()
        .any(|name| name.to_ascii_lowercase().contains("arial"))
    {
        return Err(OfficeError::Font);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAGGED: &[u8] = b"%PDF-1.7\n1 0 obj <</Type/Catalog/StructTreeRoot 2 0 R/Lang(es-ES)>> endobj\n\
        3 0 obj <</Title<FEFF0046>>> endobj\n4 0 obj <</Type/Font/BaseFont /BAAAAA+LiberationSans>> endobj";

    #[test]
    fn accepts_only_tagged_pdfs_without_arial() {
        assert_eq!(check_pdf(TAGGED), Ok(()));
        assert_eq!(base_fonts(TAGGED), ["BAAAAA+LiberationSans"]);
        let arial = [
            TAGGED,
            b"\n5 0 obj <</BaseFont/CAAAAA+Arial-BoldMT>> endobj",
        ]
        .concat();
        assert_eq!(check_pdf(&arial), Err(OfficeError::Font));
        let plain = String::from_utf8_lossy(TAGGED).replace("/StructTreeRoot 2 0 R", "");
        assert_eq!(check_pdf(plain.as_bytes()), Err(OfficeError::Untagged));
        assert_eq!(check_pdf(b"<html>"), Err(OfficeError::Failed));
    }

    #[test]
    fn profile_addresses_are_file_urls() {
        assert_eq!(
            file_url(Path::new("/var/tmp/opendocx/pdf 1")),
            "file:///var/tmp/opendocx/pdf%201"
        );
        assert_eq!(file_url(Path::new(r"C:\Datos\pdf")), "file:///C:/Datos/pdf");
    }

    /// Runs only where LibreOffice is installed (it is never required).
    #[test]
    fn converts_a_docx_with_libreoffice_when_installed() {
        let Some(soffice) = find_soffice() else {
            eprintln!("LibreOffice not installed: skipped");
            return;
        };
        let docx = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/editor-libreoffice.docx"),
        )
        .unwrap();
        let work = std::env::temp_dir().join(format!("opendocx-office-{}", std::process::id()));
        let pdf = docx_to_pdf(&soffice, &docx, &work, TIMEOUT).unwrap();
        assert!(contains(&pdf, b"/StructTreeRoot"));
        assert!(base_fonts(&pdf).iter().all(|f| f.contains("Liberation")));
        assert!(!work.exists(), "the work folder is removed");
    }
}
