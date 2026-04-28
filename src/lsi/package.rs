// Zip packaging — bundles XLSX + PDFs into a zip file.

use std::io::Write;
use std::path::Path;

use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::lsi::LsiError;

/// Create a zip file from a directory tree. Files are added with paths relative to `base_dir`.
pub fn create_zip(base_dir: &Path, output_path: &Path) -> Result<(), LsiError> {
    let file = std::fs::File::create(output_path)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    add_directory_to_zip(&mut zip, base_dir, base_dir, options)?;

    zip.finish()?;
    Ok(())
}

/// Recursively add files from a directory to the zip.
fn add_directory_to_zip<W: Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    current_dir: &Path,
    base_dir: &Path,
    options: SimpleFileOptions,
) -> Result<(), LsiError> {
    let mut entries: Vec<_> = std::fs::read_dir(current_dir)?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        let relative = path
            .strip_prefix(base_dir)
            .map_err(|e| LsiError::Data(format!("path strip failed: {}", e)))?;
        let name = relative.to_string_lossy().to_string();

        if path.is_dir() {
            // Add directory entry
            zip.add_directory(&format!("{}/", name), options)?;
            add_directory_to_zip(zip, &path, base_dir, options)?;
        } else {
            zip.start_file(&name, options)?;
            let bytes = std::fs::read(&path)?;
            zip.write_all(&bytes)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("content");
        std::fs::create_dir_all(base.join("subdir")).unwrap();

        // Create test files
        std::fs::write(base.join("file1.txt"), "hello").unwrap();
        std::fs::write(base.join("subdir/file2.txt"), "world").unwrap();

        // Create zip
        let zip_path = tmp.path().join("test.zip");
        create_zip(&base, &zip_path).unwrap();

        // Verify zip contents
        let file = std::fs::File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();

        let mut names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        names.sort();

        assert!(names.contains(&"file1.txt".to_string()));
        assert!(names.contains(&"subdir/file2.txt".to_string()));

        // Verify content
        use std::io::Read;
        let mut f1 = archive.by_name("file1.txt").unwrap();
        let mut content = String::new();
        f1.read_to_string(&mut content).unwrap();
        assert_eq!(content, "hello");
    }
}
