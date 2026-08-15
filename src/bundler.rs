mod writer;

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    thread::JoinHandle,
};

use crate::{bundler::writer::Writer, image::ImageExtension};

#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    #[error("io error")]
    Io(#[from] std::io::Error),
    #[error("zip error")]
    Zip(#[from] zip::result::ZipError),
    #[error("failed to persist archive")]
    Persist(#[from] tempfile::PersistError),
    #[error("failed to walk directory")]
    WalkDir(#[from] walkdir::Error),
    #[error("bundling was cancelled")]
    Cancelled,
    #[error("source in {0} is invalid")]
    InvalidSource(PathBuf),
    #[error("destination in {0} is invalid")]
    InvalidDestination(PathBuf),
    #[error("no files found matching filter")]
    NoFilesFound,
    #[error("non-UTF8 path: {0}")]
    NonUtf8Path(PathBuf),
    #[error("failed while bundling at {0}")]
    FailedProcess(PathBuf),
}

#[derive(Debug)]
pub struct BundleReport {
    pub files_bundled: usize,
    pub bytes_written: u64,
    pub skipped: Vec<SkippedFile>,
}

#[derive(Debug)]
pub struct SkippedFile {
    pub path: PathBuf,
    pub reason: SkipReason,
}

#[derive(Debug, Clone)]
pub enum SkipReason {
    IoError(String),
    UnsupportedExtension,
}

#[derive(Debug)]
pub enum Progress {
    Started {
        total: usize,
    },
    FileBundled {
        path: PathBuf,
        index: usize,
        bytes: u64,
    },
    FileSkipped {
        path: PathBuf,
        reason: SkipReason,
    },
    Finished(BundleReport),
    Failed(BundleError),
}

pub struct BundleHandle {
    receiver: Receiver<Progress>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl BundleHandle {
    pub fn try_recv(&self) -> Option<Progress> {
        self.receiver.try_recv().ok()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for BundleHandle {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// Same thing as image formats instead of exposing the dependecy enum
pub enum CompressionMethod {
    Stored,
    Deflated,
    Bzip2,
    Xz,
    Zstd,
}

impl From<CompressionMethod> for zip::CompressionMethod {
    fn from(method: CompressionMethod) -> Self {
        match method {
            CompressionMethod::Stored => zip::CompressionMethod::Stored,
            CompressionMethod::Deflated => zip::CompressionMethod::Deflated,
            CompressionMethod::Bzip2 => zip::CompressionMethod::Bzip2,
            CompressionMethod::Xz => zip::CompressionMethod::Xz,
            CompressionMethod::Zstd => zip::CompressionMethod::Zstd,
        }
    }
}

pub struct Builder {
    source: PathBuf,
    destination: PathBuf,
    compression: CompressionMethod,
    recursive: bool,
    extensions: Vec<ImageExtension>,
}

impl Builder {
    pub fn new(source: impl Into<PathBuf>, destination: impl Into<PathBuf>) -> Self {
        Self {
            source: source.into(),
            destination: destination.into(),
            compression: CompressionMethod::Stored,
            recursive: false,
            extensions: vec![
                ImageExtension::Png,
                ImageExtension::Jpg,
                ImageExtension::Webp,
                ImageExtension::Bmp,
            ],
        }
    }

    pub fn compression(mut self, method: CompressionMethod) -> Self {
        self.compression = method;
        self
    }

    pub fn recursive(mut self, new_val: bool) -> Self {
        self.recursive = new_val;
        self
    }

    pub fn extensions(mut self, exts: Vec<ImageExtension>) -> Self {
        self.extensions = exts;
        self
    }

    pub fn build(self) -> Bundler {
        Bundler {
            source: self.source,
            destination: self.destination,
            compression: self.compression.into(),
            recursive: self.recursive,
            extensions: self.extensions,
        }
    }
}

pub struct Bundler {
    source: PathBuf,
    destination: PathBuf,
    compression: zip::CompressionMethod,
    recursive: bool,
    extensions: Vec<ImageExtension>,
}

impl Bundler {
    pub fn spawn(self) -> BundleHandle {
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_writer = Arc::clone(&cancel);

        let join_handle = std::thread::spawn(move || {
            let writer = Writer::new(self, &tx);

            match writer.run(&cancel_writer) {
                Ok(report) => {
                    let _ = tx.send(Progress::Finished(report));
                }
                Err(e) => {
                    let _ = tx.send(Progress::Failed(e));
                }
            }
        });

        BundleHandle {
            receiver: rx,
            cancel,
            thread: Some(join_handle),
        }
    }
}
