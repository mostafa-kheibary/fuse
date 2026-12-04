//! Uploaded plugin and theme archives (.zip, .tar.gz): reading the upload, safe extraction into a
//! temporary directory, and moving the result into place.
//!
//! Extraction rejects absolute paths, `..` components, links and special files, and stops at
//! [`Limits`] counted from the bytes actually written, so headers that lie about sizes do not help.
use std::fs;
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};

use axum::body::Bytes;
use axum::extract::multipart::{Multipart, MultipartError};
use axum::http::StatusCode;

use crate::{Error, Result};

/// Largest accepted upload (the compressed archive).
pub const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Total bytes of all extracted files.
    pub max_bytes: u64,
    /// Files and directories in the archive.
    pub max_entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { max_bytes: 200 * 1024 * 1024, max_entries: 5_000 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    TarGz,
}

const UNSUPPORTED: &str = "unsupported archive format: upload a .zip or .tar.gz file";

/// Detect the format from the first bytes; the file name only improves the error message.
pub fn detect(bytes: &[u8], file_name: &str) -> Result<Format> {
    let name = file_name.to_ascii_lowercase();
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        Ok(Format::Zip)
    } else if bytes.starts_with(b"\x1f\x8b") {
        Ok(Format::TarGz)
    } else if bytes.starts_with(b"Rar!") || name.ends_with(".rar") {
        Err(Error::BadRequest("RAR archives are not supported: upload a .zip or .tar.gz file instead".into()))
    } else {
        Err(Error::BadRequest(UNSUPPORTED.into()))
    }
}

/// Read the multipart field `file`. Returns its file name and bytes.
pub async fn read_upload(mut mp: Multipart) -> Result<(String, Bytes)> {
    fn err(e: MultipartError) -> Error {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
            too_large()
        } else {
            Error::BadRequest(e.body_text())
        }
    }
    while let Some(field) = mp.next_field().await.map_err(err)? {
        if field.name() != Some("file") {
            continue;
        }
        let name = field.file_name().unwrap_or("upload").to_string();
        let bytes = field.bytes().await.map_err(err)?;
        if bytes.len() > MAX_UPLOAD_BYTES {
            return Err(too_large());
        }
        return Ok((name, bytes));
    }
    Err(Error::BadRequest("multipart field 'file' required".into()))
}

fn too_large() -> Error {
    Error::PayloadTooLarge(format!("archive is larger than {} MiB", MAX_UPLOAD_BYTES / (1024 * 1024)))
}

/// A directory removed (with everything in it) when dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new_in(parent: &Path) -> io::Result<TempDir> {
        fs::create_dir_all(parent)?;
        let dir = parent.join(format!("upload-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir)?;
        Ok(TempDir(dir))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An archive extracted into a temporary directory. Dropping it removes the files that were not
/// installed, and the backup of a replaced directory.
pub struct Unpacked {
    tmp: TempDir,
    /// The extension's files: the extraction root, or the single top-level folder in it.
    pub root: PathBuf,
}

/// Extract an uploaded archive into a new temporary directory under `tmp_parent`. Blocking.
pub fn unpack(bytes: &[u8], file_name: &str, tmp_parent: &Path, limits: Limits) -> Result<Unpacked> {
    let format = detect(bytes, file_name)?;
    let tmp = TempDir::new_in(tmp_parent)?;
    let out = tmp.path().join("files");
    fs::create_dir(&out)?;
    match format {
        Format::Zip => extract_zip(bytes, &out, limits)?,
        Format::TarGz => extract_tar_gz(bytes, &out, limits)?,
    }
    let root = single_folder(&out)?.unwrap_or(out);
    Ok(Unpacked { tmp, root })
}

impl Unpacked {
    fn backup(&self) -> PathBuf {
        self.tmp.path().join("previous")
    }

    /// Move the files to `dest`. An existing `dest` is kept as a backup until this value is dropped
    /// (see [`Unpacked::restore`]). Returns whether `dest` existed.
    pub fn install(&self, dest: &Path) -> Result<bool> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let replaced = dest.symlink_metadata().is_ok();
        if replaced {
            fs::rename(dest, self.backup())?;
        }
        if let Err(e) = fs::rename(&self.root, dest) {
            if replaced {
                let _ = fs::rename(self.backup(), dest);
            }
            return Err(e.into());
        }
        Ok(replaced)
    }

    /// Put the directory replaced by [`Unpacked::install`] back.
    pub fn restore(&self, dest: &Path) -> Result<()> {
        if dest.exists() {
            fs::remove_dir_all(dest)?;
        }
        fs::rename(self.backup(), dest)?;
        Ok(())
    }
}

/// The folder to use when `dir` holds exactly one directory and nothing else (an archived folder).
fn single_folder(dir: &Path) -> Result<Option<PathBuf>> {
    let entries: Vec<_> = fs::read_dir(dir)?.collect::<io::Result<_>>()?;
    match entries.as_slice() {
        [only] if only.file_type()?.is_dir() => Ok(Some(only.path())),
        _ => Ok(None),
    }
}

fn bad(msg: impl Into<String>) -> Error {
    Error::BadRequest(msg.into())
}

/// The relative path an entry may be written to. `None` for the root itself and for metadata
/// that archivers add (`__MACOSX/`, `.DS_Store`), which is skipped.
fn safe_path(name: &str) -> Result<Option<PathBuf>> {
    let name = name.replace('\\', "/");
    let first = name.split('/').next().unwrap_or("");
    if name.starts_with('/') || first.ends_with(':') {
        return Err(bad(format!("archive entry '{name}' has an absolute path")));
    }
    let mut out = PathBuf::new();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => return Err(bad(format!("archive entry '{name}' points outside the archive"))),
            p if p.contains('\0') => return Err(bad("archive entry name contains a NUL byte")),
            p => out.push(p),
        }
    }
    if out.as_os_str().is_empty() || first == "__MACOSX" || out.file_name().is_some_and(|f| f == ".DS_Store") {
        return Ok(None);
    }
    Ok(Some(out))
}

/// Counts entries and bytes against the limits while extracting.
struct Budget {
    limits: Limits,
    entries: usize,
    bytes: u64,
}

impl Budget {
    fn entry(&mut self) -> Result<()> {
        self.entries += 1;
        if self.entries > self.limits.max_entries {
            return Err(bad(format!("archive has more than {} entries", self.limits.max_entries)));
        }
        Ok(())
    }

    fn over(&self) -> Error {
        bad(format!("archive expands to more than {} MiB", self.limits.max_bytes / (1024 * 1024)))
    }

    /// Write one file, counting the bytes actually read. `declared` is the header's size (fail fast).
    fn write(&mut self, out: &Path, rel: &Path, declared: u64, reader: &mut dyn Read) -> Result<()> {
        let left = self.limits.max_bytes - self.bytes;
        if declared > left {
            return Err(self.over());
        }
        let path = out.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // create_new: a duplicate entry fails instead of overwriting; the mode is the umask default.
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                bad(format!("archive contains '{}' twice", rel.display()))
            } else {
                e.into()
            }
        })?;
        let n = io::copy(&mut reader.take(left + 1), &mut file).map_err(|e| bad(format!("cannot read '{}' from the archive: {e}", rel.display())))?;
        if n > left {
            return Err(self.over());
        }
        file.flush()?;
        self.bytes += n;
        Ok(())
    }
}

fn extract_zip(bytes: &[u8], out: &Path, limits: Limits) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad(format!("invalid zip file: {e}")))?;
    let mut budget = Budget { limits, entries: 0, bytes: 0 };
    for i in 0..zip.len() {
        budget.entry()?;
        let mut f = zip.by_index(i).map_err(|e| bad(format!("invalid zip entry: {e}")))?;
        let name = f.name().to_string();
        // Unix file type bits, when the archiver recorded them: only plain files and directories.
        let kind = f.unix_mode().map(|m| m & 0o170000).unwrap_or(0);
        if !matches!(kind, 0 | 0o100000 | 0o040000) {
            return Err(bad(format!("archive entry '{name}' is a link or special file, which is not allowed")));
        }
        let Some(rel) = safe_path(&name)? else { continue };
        if f.is_dir() || kind == 0o040000 {
            fs::create_dir_all(out.join(&rel))?;
        } else {
            let size = f.size();
            budget.write(out, &rel, size, &mut f)?;
        }
    }
    Ok(())
}

/// Fails reads past a byte count, so skipped tar entries cannot make us inflate without bound.
struct Capped<R> {
    inner: R,
    left: u64,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.left = self.left.checked_sub(n as u64).ok_or_else(|| io::Error::other("archive expands beyond the size limit"))?;
        Ok(n)
    }
}

fn extract_tar_gz(bytes: &[u8], out: &Path, limits: Limits) -> Result<()> {
    use tar::EntryType;
    // File data plus headers and padding (at most ~1.5 KiB per entry), plus slack for long names.
    let cap = limits.max_bytes + limits.max_entries as u64 * 1536 + 1024 * 1024;
    let gz = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(Capped { inner: gz, left: cap });
    let mut budget = Budget { limits, entries: 0, bytes: 0 };
    let invalid = |e: io::Error| bad(format!("invalid .tar.gz file: {e}"));
    for entry in archive.entries().map_err(invalid)? {
        let mut entry = entry.map_err(invalid)?;
        let kind = entry.header().entry_type();
        if matches!(kind, EntryType::XGlobalHeader | EntryType::XHeader | EntryType::GNULongName | EntryType::GNULongLink) {
            continue;
        }
        budget.entry()?;
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        match kind {
            EntryType::Directory => {
                if let Some(rel) = safe_path(&name)? {
                    fs::create_dir_all(out.join(rel))?;
                }
            }
            EntryType::Regular | EntryType::Continuous => {
                let Some(rel) = safe_path(&name)? else { continue };
                let size = entry.header().size().unwrap_or(0);
                budget.write(out, &rel, size, &mut entry)?;
            }
            _ => return Err(bad(format!("archive entry '{name}' is a link or special file, which is not allowed"))),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            z.start_file(*name, SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn tar_gz_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut t = tar::Builder::new(gz);
        for (name, data) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            t.append_data(&mut h, name, *data).unwrap();
        }
        t.into_inner().unwrap().finish().unwrap()
    }

    fn scratch() -> TempDir {
        TempDir::new_in(&std::env::temp_dir().join("fuse-archive-tests")).unwrap()
    }

    fn unpack_in(t: &TempDir, bytes: &[u8], name: &str, limits: Limits) -> Result<Unpacked> {
        unpack(bytes, name, t.path(), limits)
    }

    #[test]
    fn detects_formats() {
        assert_eq!(detect(b"PK\x03\x04rest", "x.zip").unwrap(), Format::Zip);
        assert_eq!(detect(b"\x1f\x8b\x08", "x.tgz").unwrap(), Format::TarGz);
        let rar = detect(b"Rar!\x1a\x07\x00", "x.zip").unwrap_err().to_string();
        assert!(rar.contains("RAR") && rar.contains(".zip"), "{rar}");
        assert!(detect(b"garbage", "plugin.rar").unwrap_err().to_string().contains("RAR"));
        assert!(detect(b"garbage", "plugin.7z").unwrap_err().to_string().contains(".tar.gz"));
    }

    #[test]
    fn zip_root_and_folder_layouts() {
        let t = scratch();
        let flat = zip_of(&[("plugin.json", b"{}"), ("src/main.lua", b"-- hi")]);
        let u = unpack_in(&t, &flat, "a.zip", Limits::default()).unwrap();
        assert!(u.root.join("plugin.json").is_file() && u.root.join("src/main.lua").is_file());
        let nested = zip_of(&[("notes/plugin.json", b"{}"), ("notes/main.lua", b"x"), ("__MACOSX/notes/._main.lua", b"junk")]);
        let u = unpack_in(&t, &nested, "b.zip", Limits::default()).unwrap();
        assert!(u.root.ends_with("notes") && u.root.join("main.lua").is_file());
    }

    #[test]
    fn tar_gz_root_and_folder_layouts() {
        let t = scratch();
        let flat = tar_gz_of(&[("theme.json", b"{}"), ("src/pages/Home.svelte", b"<h1/>")]);
        let u = unpack_in(&t, &flat, "a.tar.gz", Limits::default()).unwrap();
        assert!(u.root.join("theme.json").is_file() && u.root.join("src/pages/Home.svelte").is_file());
        let nested = tar_gz_of(&[("./demo/theme.json", b"{}"), ("./demo/src/x.css", b"a{}")]);
        let u = unpack_in(&t, &nested, "b.tgz", Limits::default()).unwrap();
        assert!(u.root.ends_with("demo") && u.root.join("theme.json").is_file());
    }

    #[test]
    fn rejects_path_traversal() {
        let t = scratch();
        for name in ["../evil.txt", "a/../../evil.txt", "/etc/evil", "C:/evil"] {
            let z = zip_of(&[("ok.txt", b"1"), (name, b"bad")]);
            let e = unpack_in(&t, &z, "x.zip", Limits::default()).err().unwrap().to_string();
            assert!(e.contains("outside") || e.contains("absolute"), "{name}: {e}");
        }
        // tar::Builder refuses to write such names, so patch one into the raw header.
        let mut h = tar::Header::new_old();
        h.as_old_mut().name[..11].copy_from_slice(b"../evil.txt");
        h.set_size(3);
        h.set_cksum();
        let mut t2 = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default()));
        t2.append(&h, &b"bad"[..]).unwrap();
        let gz = t2.into_inner().unwrap().finish().unwrap();
        assert!(unpack_in(&t, &gz, "x.tar.gz", Limits::default()).err().unwrap().to_string().contains("outside"));
        assert!(!t.path().join("evil.txt").exists() && !t.path().parent().unwrap().join("evil.txt").exists());
    }

    #[test]
    fn rejects_links() {
        let t = scratch();
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.add_symlink("link", "/etc/passwd", SimpleFileOptions::default()).unwrap();
        let z = z.finish().unwrap().into_inner();
        let e = unpack_in(&t, &z, "x.zip", Limits::default()).err().unwrap();
        assert!(e.to_string().contains("link"), "{e}");

        let mut b = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default()));
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Symlink);
        h.set_size(0);
        b.append_link(&mut h, "link", "/etc/passwd").unwrap();
        let gz = b.into_inner().unwrap().finish().unwrap();
        assert!(unpack_in(&t, &gz, "x.tgz", Limits::default()).err().unwrap().to_string().contains("link"));
    }

    #[test]
    fn enforces_limits() {
        let t = scratch();
        let small = Limits { max_bytes: 1024, max_entries: 3 };
        let zeros = vec![0u8; 4096];
        let z = zip_of(&[("big.bin", &zeros)]);
        assert!(unpack_in(&t, &z, "x.zip", small).err().unwrap().to_string().contains("MiB"));
        let gz = tar_gz_of(&[("big.bin", &zeros)]);
        assert!(unpack_in(&t, &gz, "x.tgz", small).is_err());
        // split over several files
        let z = zip_of(&[("a", &zeros[..600]), ("b", &zeros[..600])]);
        assert!(unpack_in(&t, &z, "x.zip", small).is_err());
        let many = zip_of(&[("a", b"1"), ("b", b"1"), ("c", b"1"), ("d", b"1")]);
        assert!(unpack_in(&t, &many, "x.zip", small).err().unwrap().to_string().contains("entries"));
        let many = tar_gz_of(&[("a", b"1"), ("b", b"1"), ("c", b"1"), ("d", b"1")]);
        assert!(unpack_in(&t, &many, "x.tgz", small).err().unwrap().to_string().contains("entries"));
    }

    #[test]
    fn size_limit_ignores_lying_headers() {
        // A zip whose entry claims 10 bytes but holds 4 KiB: the copy still stops at the limit.
        let t = scratch();
        let small = Limits { max_bytes: 1024, max_entries: 10 };
        let zeros = vec![0u8; 4096];
        let mut z = zip_of(&[("big.bin", &zeros)]);
        // patch the uncompressed size in the central directory (offset 24 from its signature)
        let cd = z.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        z[cd + 24..cd + 28].copy_from_slice(&10u32.to_le_bytes());
        assert!(unpack_in(&t, &z, "x.zip", small).is_err());
    }

    #[test]
    fn install_replaces_and_restores() {
        let t = scratch();
        let dest = t.path().join("installed/demo");
        let u = unpack_in(&t, &zip_of(&[("v", b"1")]), "a.zip", Limits::default()).unwrap();
        assert!(!u.install(&dest).unwrap());
        drop(u);
        let u = unpack_in(&t, &zip_of(&[("v", b"2")]), "b.zip", Limits::default()).unwrap();
        assert!(u.install(&dest).unwrap());
        assert_eq!(fs::read(dest.join("v")).unwrap(), b"2");
        u.restore(&dest).unwrap();
        assert_eq!(fs::read(dest.join("v")).unwrap(), b"1");
        let tmp = u.tmp.path().to_path_buf();
        drop(u);
        assert!(!tmp.exists());
    }
}
