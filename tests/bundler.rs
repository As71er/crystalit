use std::{collections::BTreeSet, fs, path::Path};

use crystalit::bundler::{Builder, BundleHandle, BundleReport, Bundler, Progress};
use crystalit::image::ImageExtension;
use tempfile::{TempDir, tempdir};
use zip::ZipArchive;

#[test]
fn bundles_recursive_exclusion() {
    let source = build_dir_tree();
    let dest_dir = tempdir().expect("tempdir");
    let dest_zip = dest_dir.path().join("bundle.zip");

    let bundler = create(
        vec![ImageExtension::Png, ImageExtension::Jpg],
        source.path(),
        &dest_zip,
        true, // recursive
    );
    let handle = bundler.spawn();
    let report = drain(&handle);

    assert_eq!(report.files_bundled, 6);
    assert_eq!(report.skipped.len(), 1);

    let expected: BTreeSet<String> = [
        "image.png",
        "image-2.png",
        "image.jpg",
        "subdir/",
        "subdir/image.jpg",
        "another-subdir/",
        "another-subdir/image.png",
        "another-subdir/image.jpg",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    assert_eq!(zip_entries(&dest_zip), expected);
}

#[test]
fn bundles_non_recursive_exclusion() {
    let source = build_dir_tree();
    let dest_dir = tempdir().expect("tempdir");
    let dest_zip = dest_dir.path().join("bundle.zip");

    let bundler = create(
        vec![ImageExtension::Png, ImageExtension::Jpg],
        source.path(),
        &dest_zip,
        false, // non-recursive
    );
    let handle = bundler.spawn();
    let report = drain(&handle);

    assert_eq!(report.files_bundled, 3);
    assert_eq!(report.skipped.len(), 0);

    let expected: BTreeSet<String> = [
        "image.png",
        "image-2.png",
        "image.jpg",
        "subdir/",
        "another-subdir/",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    assert_eq!(zip_entries(&dest_zip), expected);
}

fn create(
    extensions: Vec<ImageExtension>,
    source: &Path,
    destination: &Path,
    enable_recursion: bool,
) -> Bundler {
    Builder::new(source, destination)
        .extensions(extensions)
        .recursive(enable_recursion)
        .build()
}

fn write_files(base: &Path, names: &[&str]) {
    for name in names {
        fs::write(base.join(name), "image contents").unwrap();
    }
}

pub fn build_dir_tree() -> TempDir {
    let dir = tempdir().expect("tempdir");
    let subdir = dir.path().join("subdir");
    let another_subdir = dir.path().join("another-subdir");
    fs::create_dir_all(&subdir).expect("create subdir");
    fs::create_dir_all(&another_subdir).expect("create subdir");

    write_files(dir.path(), &["image.png", "image-2.png", "image.jpg"]);
    write_files(&subdir, &["image.webp", "image.jpg"]);
    write_files(&another_subdir, &["image.png", "image.jpg"]);

    dir
}

fn drain(handle: &BundleHandle) -> BundleReport {
    loop {
        if let Some(msg) = handle.try_recv() {
            match msg {
                Progress::Finished(report) => return report,
                Progress::Failed(e) => panic!("bundle failed: {e}"),
                _ => {}
            }
        }
    }
}

/// Entry names
fn zip_entries(path: &Path) -> BTreeSet<String> {
    let file = fs::File::open(path).unwrap();
    let mut archive = ZipArchive::new(file).unwrap();

    (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().replace('\\', "/")) // Windows
        .collect()
}
