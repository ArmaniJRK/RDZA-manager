use flate2::read::GzDecoder;
use std::fs;
use std::path::Path;

/// Waliduje archiwum TAR.GZ przed rozpakowaniem.
pub(crate) fn validate_archive(bytes: &[u8]) -> Result<(), String> {
    let decoder = GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);

    let entries = archive
        .entries()
        .map_err(|e| format!("invalid package archive: {e}"))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("invalid package archive entry: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("invalid archive path: {e}"))?;

        if path.components().any(|part| {
            matches!(
                part,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        }) {
            return Err(format!(
                "archive path escapes package directory: {}",
                path.display()
            ));
        }

        let kind = entry.header().entry_type();

        if kind.is_symlink() || kind.is_hard_link() {
            return Err(format!("archive links are not allowed: {}", path.display()));
        }
    }

    Ok(())
}

/// Rozpakowuje zweryfikowane archiwum TAR.GZ.
pub(crate) fn unpack_archive(bytes: &[u8], dest: &Path) -> Result<(), String> {
    validate_archive(bytes)?;

    fs::create_dir_all(dest).map_err(|e| e.to_string())?;

    let decoder = GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);

    archive
        .unpack(dest)
        .map_err(|e| format!("unsafe or invalid package archive: {e}"))?;

    // Rejestr może publikować archiwum z jednym katalogiem głównym.
    let entries: Vec<_> = fs::read_dir(dest)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    if entries.len() == 1 && entries[0].file_type().map(|t| t.is_dir()).unwrap_or(false) {
        let nested = entries[0].path();

        let children: Vec<_> = fs::read_dir(&nested)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();

        for child in children {
            let target = dest.join(child.file_name());
            fs::rename(child.path(), target).map_err(|e| e.to_string())?;
        }

        fs::remove_dir(nested).map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use std::io::Cursor;

    fn make_archive(path: &str, entry_type: tar::EntryType, link: Option<&str>) -> Vec<u8> {
        let encoder = GzEncoder::new(Vec::new(), Compression::default());
        let mut builder = tar::Builder::new(encoder);

        let mut header = tar::Header::new_gnu();
        if path.contains("..") {
            let raw = header.as_mut_bytes();
            raw[..100].fill(0);
            raw[..path.len()].copy_from_slice(path.as_bytes());
        } else {
            header.set_path(path).unwrap();
        }
        header.set_entry_type(entry_type);
        header.set_mode(0o644);

        if let Some(target) = link {
            header.set_link_name(target).unwrap();
        }

        let data: &[u8] = if entry_type.is_file() { b"test" } else { b"" };
        header.set_size(data.len() as u64);
        header.set_cksum();

        builder.append(&header, Cursor::new(data)).unwrap();

        builder.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn rejects_parent_directory_traversal() {
        let bytes = make_archive("../outside.txt", tar::EntryType::Regular, None);

        assert!(validate_archive(&bytes)
            .unwrap_err()
            .contains("escapes package directory"));
    }

    #[test]
    fn rejects_symbolic_links() {
        let bytes = make_archive("escape", tar::EntryType::Symlink, Some("../../outside"));

        assert!(validate_archive(&bytes)
            .unwrap_err()
            .contains("archive links are not allowed"));
    }

    #[test]
    fn rejects_hard_links() {
        let bytes = make_archive("escape", tar::EntryType::Link, Some("../../outside"));

        assert!(validate_archive(&bytes)
            .unwrap_err()
            .contains("archive links are not allowed"));
    }
}
