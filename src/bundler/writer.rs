use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
};

use tempfile::NamedTempFile;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;

use crate::{
    bundler::{BundleError, BundleReport, Bundler, Progress, SkipReason, SkippedFile},
    image::ImageExtension,
};

struct ProgressReporter<'a> {
    tx: &'a Sender<Progress>,
}

impl<'a> ProgressReporter<'a> {
    fn new(tx: &'a Sender<Progress>) -> Self {
        Self { tx }
    }

    fn started(&self, total: usize) {
        let _ = self.tx.send(Progress::Started { total });
    }

    fn bundled(&self, path: PathBuf, index: usize, bytes: u64) {
        let _ = self.tx.send(Progress::FileBundled { path, index, bytes });
    }

    fn skipped(&self, path: PathBuf, reason: SkipReason) {
        let _ = self.tx.send(Progress::FileSkipped { path, reason });
    }
}

struct ArchiveEntry {
    source: PathBuf,
    archive_path: String,
    kind: EntryKind,
}

enum EntryKind {
    File,
    Directory,
}

pub(super) struct Writer<'a> {
    source: PathBuf,
    destination: PathBuf,
    compression: zip::CompressionMethod,
    recursive: bool,
    extensions: Vec<ImageExtension>,
    reporter: ProgressReporter<'a>,
}

impl<'a> Writer<'a> {
    pub(super) fn new(bundler: Bundler, tx: &'a Sender<Progress>) -> Self {
        Self {
            source: bundler.source,
            destination: bundler.destination,
            compression: bundler.compression,
            recursive: bundler.recursive,
            extensions: bundler.extensions,
            reporter: ProgressReporter::new(tx),
        }
    }

    pub(super) fn run(&self, cancel: &AtomicBool) -> Result<BundleReport, BundleError> {
        let source = &self.source;
        let destination = &self.destination;

        if !source.is_dir() {
            return Err(BundleError::InvalidSource(source.clone()));
        }

        if destination.exists() {
            return Err(BundleError::InvalidDestination(destination.clone()));
        }

        let dir = destination.parent().unwrap_or_else(|| Path::new("."));
        let tmp = NamedTempFile::new_in(dir)?;

        let (entries, initial_skips) = self.collect_entries()?;
        self.reporter.started(entries.len());

        for skip in &initial_skips {
            self.reporter
                .skipped(skip.path.clone(), skip.reason.clone());
        }

        let mut report = self.write_archive(entries, tmp.as_file(), cancel)?;
        report.skipped = initial_skips;

        tmp.persist(destination)?;
        Ok(report)
    }

    fn collect_entries(&self) -> Result<(Vec<ArchiveEntry>, Vec<SkippedFile>), BundleError> {
        let source = &self.source;
        let mut entries = Vec::new();
        let mut skipped = Vec::new();

        let walker = Self::build_walker(&self, source);

        for result in walker {
            match result {
                Ok(entry) => {
                    let path = entry.path();

                    let relative = path
                        .strip_prefix(source)
                        .expect("entry must be under source root");
                    if relative.as_os_str().is_empty() {
                        continue;
                    }

                    let archive_path = match relative.to_str() {
                        Some(s) => s.to_string(),
                        None => {
                            skipped.push(SkippedFile {
                                path: path.to_path_buf(),
                                reason: SkipReason::IoError("non-UTF8 path".into()),
                            });

                            continue;
                        }
                    };

                    if entry.file_type().is_dir() {
                        entries.push(ArchiveEntry {
                            source: path.to_path_buf(),
                            archive_path,
                            kind: EntryKind::Directory,
                        });
                    } else if entry.file_type().is_file() {
                        if is_supported_extension(path, &self.extensions) {
                            entries.push(ArchiveEntry {
                                source: path.to_path_buf(),
                                archive_path,
                                kind: EntryKind::File,
                            });
                        } else {
                            skipped.push(SkippedFile {
                                path: path.to_path_buf(),
                                reason: SkipReason::UnsupportedExtension,
                            });
                        }
                    }
                }
                Err(e) => {
                    let path = e
                        .path()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| source.clone());

                    skipped.push(SkippedFile {
                        path,
                        reason: SkipReason::IoError(e.to_string()),
                    });
                }
            }
        }

        if entries.is_empty() {
            return Err(BundleError::NoFilesFound);
        }

        Ok((entries, skipped))
    }

    fn build_walker(&self, source: &PathBuf) -> WalkDir {
        let walker = WalkDir::new(source).min_depth(1);
        if self.recursive {
            walker
        } else {
            walker.max_depth(1)
        }
    }

    fn write_archive(
        &self,
        entries: Vec<ArchiveEntry>,
        tmp_file: &File,
        cancel: &AtomicBool,
    ) -> Result<BundleReport, BundleError> {
        let mut zip = zip::ZipWriter::new(tmp_file);
        let options = SimpleFileOptions::default().compression_method(self.compression);

        let mut report = BundleReport {
            files_bundled: 0,
            bytes_written: 0,
            skipped: Vec::new(),
        };

        for (idx, entry) in entries.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(BundleError::Cancelled);
            }

            match entry.kind {
                EntryKind::Directory => {
                    zip.add_directory(&entry.archive_path, options)?;
                }
                EntryKind::File => {
                    let bytes = Self::write_file(entry, &mut zip, options)?;

                    report.files_bundled += 1;
                    report.bytes_written += bytes;
                    self.reporter.bundled(entry.source.clone(), idx + 1, bytes);
                }
            }
        }

        zip.finish()?;
        Ok(report)
    }

    fn write_file(
        entry: &ArchiveEntry,
        zip: &mut zip::ZipWriter<&File>,
        options: SimpleFileOptions,
    ) -> Result<u64, BundleError> {
        zip.start_file(&entry.archive_path, options)?;

        let mut file = File::open(&entry.source)
            .map_err(|_| BundleError::FailedProcess(entry.source.clone()))?;

        std::io::copy(&mut file, zip).map_err(|_| BundleError::FailedProcess(entry.source.clone()))
    }
}

fn is_supported_extension(path: &Path, allowed: &[ImageExtension]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .and_then(|ext| ext.parse::<ImageExtension>().ok())
        .map(|parsed| allowed.contains(&parsed))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use crate::image::ImageExtension;

    use super::*;

    #[test]
    fn allow_extensions() {
        let allowed = vec![
            ImageExtension::Png,
            ImageExtension::Jpg,
            ImageExtension::Webp,
            ImageExtension::Bmp,
        ];

        assert!(is_supported_extension(
            &PathBuf::from("images/photo.png"),
            &allowed
        ));
        assert!(is_supported_extension(
            &PathBuf::from("images/subdir/photo.jpg"),
            &allowed
        ));
        assert!(is_supported_extension(
            &PathBuf::from("images/sub/subdir/photo.webp"),
            &allowed
        ));
        assert!(is_supported_extension(
            &PathBuf::from("images/photo.bmp"),
            &allowed
        ));
    }

    #[test]
    fn reject_extensions() {
        let allowed = vec![ImageExtension::Png, ImageExtension::Webp];

        assert!(!is_supported_extension(
            &PathBuf::from("images/photo.jpg"),
            &allowed
        ));
        assert!(!is_supported_extension(
            &PathBuf::from("images/subdir/photo.bmp"),
            &allowed
        ));
        assert!(!is_supported_extension(
            &PathBuf::from("images/sub/subdir/photo.jpg"),
            &allowed
        ));
    }
}
