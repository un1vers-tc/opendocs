//! Content-addressed files (the issuer's logo; imported templates later).
//! The bytes live in `<app data>/blobs/<sha256>`, outside the database and
//! never in the repository; `blobs` has one row per file. A hash never
//! changes its bytes, so issued invoices keep showing the logo they had.

use crate::db::WriteTx;
use crate::error::{Error, Result};
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Largest logo accepted (the UI resizes it to a small PNG first).
pub const MAX_LOGO_BYTES: usize = 1024 * 1024;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// A lowercase SHA-256 in hex: the only names accepted inside the blobs folder.
pub fn is_hash(name: &str) -> bool {
    name.len() == 64
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Stores the bytes (once) and returns their hash.
pub fn put(tx: &WriteTx<'_>, dir: &Path, bytes: &[u8], mime: &str) -> Result<String> {
    let hash = hash(bytes);
    let path = dir.join(&hash);
    if !path.is_file() {
        std::fs::create_dir_all(dir)?;
        // Write aside and rename, so a crash never leaves half a file under the hash.
        let partial = dir.join(format!("{hash}.part"));
        std::fs::write(&partial, bytes)?;
        std::fs::rename(&partial, &path)?;
    }
    let size = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    tx.execute(
        "INSERT INTO blobs (hash, mime, size, local_seq) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (hash) DO NOTHING",
        (&hash, mime, size, tx.next_seq()?),
    )?;
    Ok(hash)
}

/// Stores the issuer's logo: a PNG of at most 1 MiB.
pub fn put_logo(tx: &WriteTx<'_>, dir: &Path, bytes: &[u8]) -> Result<String> {
    if bytes.len() > MAX_LOGO_BYTES || !bytes.starts_with(PNG_SIGNATURE) {
        return Err(Error::Invalid {
            field: "logo",
            code: "format",
        });
    }
    put(tx, dir, bytes, "image/png")
}

pub fn exists(conn: &Connection, hash: &str) -> Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM blobs WHERE hash = ?1", [hash], |_| Ok(()))
        .optional()?
        .is_some())
}

pub fn read(dir: &Path, hash: &str) -> Result<Vec<u8>> {
    if !is_hash(hash) {
        return Err(Error::NotFound("blob"));
    }
    std::fs::read(dir.join(hash)).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Error::NotFound("blob"),
        _ => Error::Io(e),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn logo_is_stored_once_and_read_back() {
        let dir = std::env::temp_dir().join(format!("opendocx-blobs-{}", std::process::id()));
        let mut db = Db::open_in_memory().unwrap();
        let png = [PNG_SIGNATURE, b"invented image"].concat();
        let first = db.write(|tx| put_logo(tx, &dir, &png)).unwrap();
        let again = db.write(|tx| put_logo(tx, &dir, &png)).unwrap();
        assert_eq!(first, again);
        assert!(is_hash(&first));
        assert!(exists(db.conn(), &first).unwrap());
        assert_eq!(read(&dir, &first).unwrap(), png);

        let not_png = db.write(|tx| put_logo(tx, &dir, b"GIF89a"));
        assert!(matches!(not_png, Err(Error::Invalid { field: "logo", .. })));
        assert!(matches!(
            read(&dir, "../opendocx.sqlite3"),
            Err(Error::NotFound(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
