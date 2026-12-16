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

/// Turns on tagged PDF and the title in the window, and turns off the update
/// check (the conversion never starts a network request); written into the
/// fresh profile.
const PROFILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<item oor:path="/org.openoffice.Office.Common/Filter/PDF/Export"><prop oor:name="UseTaggedPDF" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Filter/PDF/Export"><prop oor:name="DisplayPDFDocumentTitle" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Filter/PDF/Export"><prop oor:name="ExportBookmarks" oor:op="fuse"><value>true</value></prop></item>
<item oor:path="/org.openoffice.Office.Jobs/Jobs/org.openoffice.Office.Jobs:Job['UpdateCheck']/Arguments"><prop oor:name="AutoCheckEnabled" oor:op="fuse"><value>false</value></prop></item>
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

/// Start of the name of every work folder (`exact-pdf-<id>` in the app cache).
pub const WORK_DIR_PREFIX: &str = "exact-pdf-";

/// Removes the work folder (it holds a filled invoice) whatever happens.
struct WorkDir(PathBuf);

impl Drop for WorkDir {
    fn drop(&mut self) {
        // On Windows a LibreOffice process that was just stopped can hold the
        // folder for a moment.
        for _ in 0..10 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Removes the work folders that a crash or a stuck LibreOffice left in
/// `cache` (they may hold a filled invoice). Run at start-up; folders newer
/// than `older_than` may belong to a conversion still running, and stay.
pub fn remove_stale_work_dirs(cache: &Path, older_than: Duration) -> usize {
    let Ok(entries) = std::fs::read_dir(cache) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let stale = entry
            .file_name()
            .to_string_lossy()
            .starts_with(WORK_DIR_PREFIX)
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
            && entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_none_or(|age| age >= older_than);
        if stale && std::fs::remove_dir_all(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Stops LibreOffice and every process it started: `soffice` is only a
/// launcher, and the `soffice.bin` it starts would keep the work folder.
fn stop(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .status();
    }
    #[cfg(unix)]
    {
        // The whole process group that `docx_to_pdf` gave it.
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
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
    #[cfg(unix)]
    {
        // Its own process group, so `stop` reaches soffice.bin too.
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|_| OfficeError::Missing)?;
    let started = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if started.elapsed() > timeout {
            stop(&mut child);
            return Err(OfficeError::Failed);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let pdf = std::fs::read(out.join("documento.pdf")).map_err(|_| OfficeError::Failed)?;
    check_pdf(&pdf)?;
    Ok(pdf)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle).is_some()
}

/// Largest size of all the object streams of a PDF once inflated.
const MAX_INFLATED: u64 = 64 * 1024 * 1024;

/// The inflated contents of every object stream (`/Type/ObjStm`) of `pdf`:
/// the catalogue, its language and the fonts may be inside. `None` when one
/// cannot be read (another filter, damaged, too big): such a PDF is refused.
fn object_streams(pdf: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut inflated = Vec::new();
    let mut at = 0;
    while let Some(found) = find(&pdf[at..], b"/ObjStm") {
        let key = at + found;
        // The dictionary runs from its `obj` to the `stream` keyword.
        let object = pdf[..key]
            .windows(3)
            .rposition(|w| w == b"obj")
            .unwrap_or(0);
        let keyword = key + find(&pdf[key..], b"stream")?;
        let dict = &pdf[object..keyword];
        let mut data = keyword + b"stream".len();
        if pdf.get(data) == Some(&b'\r') {
            data += 1;
        }
        if pdf.get(data) != Some(&b'\n') {
            return None;
        }
        data += 1;
        let end = data + find(&pdf[data..], b"endstream")?;
        let limit = MAX_INFLATED.checked_sub(inflated.len() as u64)?;
        // Only no filter, or FlateDecode alone (no predictor, no second filter).
        let decoders = dict.windows(6).filter(|w| w == b"Decode").count();
        if contains(dict, b"/FlateDecode") && decoders == 1 {
            flate2::read::ZlibDecoder::new(&pdf[data..end])
                .take(limit + 1)
                .read_to_end(&mut inflated)
                .ok()?;
        } else if contains(dict, b"/Filter") {
            return None;
        } else {
            inflated.extend_from_slice(&pdf[data..end]);
        }
        if inflated.len() as u64 > MAX_INFLATED {
            return None;
        }
        inflated.push(b'\n');
        at = end;
    }
    Some(inflated)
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
/// not use Arial. Compressed object streams are inflated and checked too; a
/// PDF whose object streams cannot be read is refused.
pub fn check_pdf(pdf: &[u8]) -> Result<(), OfficeError> {
    if !pdf.starts_with(b"%PDF-") {
        return Err(OfficeError::Failed);
    }
    let inflated = if contains(pdf, b"/ObjStm") {
        object_streams(pdf).ok_or(OfficeError::Untagged)?
    } else {
        Vec::new()
    };
    let parts = [pdf, inflated.as_slice()];
    if [&b"/StructTreeRoot"[..], b"/Lang", b"/Title"]
        .iter()
        .any(|key| !parts.iter().any(|part| contains(part, key)))
    {
        return Err(OfficeError::Untagged);
    }
    if parts
        .iter()
        .flat_map(|part| base_fonts(part))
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

    /// A PDF whose catalogue and fonts are in a compressed object stream.
    fn with_object_stream(objects: &[u8], filter: &str) -> Vec<u8> {
        use std::io::Write;
        let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        zlib.write_all(objects).unwrap();
        let data = zlib.finish().unwrap();
        [
            &b"%PDF-1.7\n5 0 obj\n<</Type/ObjStm/N 2/First 8"[..],
            filter.as_bytes(),
            format!("/Length {}>>\nstream\r\n", data.len()).as_bytes(),
            &data,
            b"\nendstream\nendobj\n6 0 obj <</Type/XRef>> endobj\n%%EOF\n",
        ]
        .concat()
    }

    #[test]
    fn checks_inside_compressed_object_streams() {
        let tagged =
            b"1 0 2 60 <</Type/Catalog/StructTreeRoot 3 0 R/Lang(es-ES)>> <</Title(Factura)>> \
            <</Type/Font/BaseFont/BAAAAA+LiberationSans>>";
        let pdf = with_object_stream(tagged, "/Filter/FlateDecode");
        assert!(
            !contains(&pdf, b"/StructTreeRoot"),
            "only inside the stream"
        );
        assert_eq!(check_pdf(&pdf), Ok(()));

        let arial = String::from_utf8_lossy(tagged).replace("LiberationSans", "ArialMT");
        let pdf = with_object_stream(arial.as_bytes(), "/Filter/FlateDecode");
        assert_eq!(check_pdf(&pdf), Err(OfficeError::Font));

        let untagged = String::from_utf8_lossy(tagged).replace("/StructTreeRoot 3 0 R", "");
        let pdf = with_object_stream(untagged.as_bytes(), "/Filter/FlateDecode");
        assert_eq!(check_pdf(&pdf), Err(OfficeError::Untagged));

        // A stream that cannot be read is refused, not trusted.
        let pdf = with_object_stream(tagged, "/Filter[/ASCII85Decode/FlateDecode]");
        assert_eq!(check_pdf(&pdf), Err(OfficeError::Untagged));
        let mut damaged = with_object_stream(tagged, "/Filter/FlateDecode");
        let start = find(&damaged, b"stream\r\n").unwrap() + 10;
        damaged[start..start + 6].copy_from_slice(b"oops!!");
        assert_eq!(check_pdf(&damaged), Err(OfficeError::Untagged));
    }

    #[test]
    fn the_profile_turns_off_the_update_check() {
        assert!(PROFILE.contains(
            "Job['UpdateCheck']/Arguments\"><prop oor:name=\"AutoCheckEnabled\" oor:op=\"fuse\"><value>false</value>"
        ));
    }

    #[test]
    fn removes_only_stale_work_folders() {
        let cache = std::env::temp_dir().join(format!("opendocx-cache-{}", std::process::id()));
        let stale = cache.join(format!("{WORK_DIR_PREFIX}1"));
        std::fs::create_dir_all(stale.join("pdf")).unwrap();
        std::fs::create_dir_all(cache.join("other")).unwrap();
        // Too recent: a conversion may still be using it.
        assert_eq!(remove_stale_work_dirs(&cache, Duration::from_secs(3600)), 0);
        assert!(stale.exists());
        assert_eq!(remove_stale_work_dirs(&cache, Duration::ZERO), 1);
        assert!(!stale.exists() && cache.join("other").exists());
        std::fs::remove_dir_all(&cache).unwrap();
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
