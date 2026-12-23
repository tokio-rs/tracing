use std::{error::Error, fs, io, path::Path};

use tracing_appender::rolling::{InitError, RollingFileAppender};

#[track_caller]
fn assert_error(error: InitError, context: &str, path: &Path) {
    let source = error
        .source()
        .and_then(|source| source.downcast_ref::<io::Error>())
        .expect("the source should be an `io::Error`");
    assert_eq!(
        error.to_string(),
        format!("{} at {}: {}", context, path.display(), source)
    );
}

#[test]
fn log_directory_error_includes_path() {
    let tempdir = tempfile::tempdir().expect("failed to create tempdir");
    // A regular file can't be used as the log directory.
    let directory = tempdir.path().join("logs");
    fs::write(&directory, "").expect("failed to create file");

    let error = RollingFileAppender::builder()
        .filename_prefix("app.log")
        .build(&directory)
        .unwrap_err();

    assert_error(error, "failed to create log directory", &directory);
}

#[test]
fn log_file_error_includes_path() {
    let tempdir = tempfile::tempdir().expect("failed to create tempdir");
    // The log file can't be opened if a directory has the same name.
    let log_file = tempdir.path().join("app.log");
    fs::create_dir(&log_file).expect("failed to create directory");

    let error = RollingFileAppender::builder()
        .filename_prefix("app.log")
        .build(tempdir.path())
        .unwrap_err();

    assert_error(error, "failed to create log file", &log_file);
}

#[test]
fn latest_symlink_error_includes_path() {
    let tempdir = tempfile::tempdir().expect("failed to create tempdir");
    // The symlink can't replace a directory with the same name.
    let symlink = tempdir.path().join("latest");
    fs::create_dir(&symlink).expect("failed to create directory");

    let error = RollingFileAppender::builder()
        .filename_prefix("app.log")
        .latest_symlink("latest")
        .build(tempdir.path())
        .unwrap_err();

    assert_error(
        error,
        "failed to create symlink to latest log file",
        &symlink,
    );
}
