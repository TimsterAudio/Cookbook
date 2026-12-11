use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Couldn't use {0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("The cookbook couldn't be read or saved: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0} isn't a cookbook.")]
    NotABook(PathBuf),
    #[error(
        "This cookbook was saved by a newer Cookbook (format {0}). Update Cookbook to open it."
    )]
    TooNew(i64),
    #[error("The cookbook was changed on another computer since it was opened here.")]
    Changed,
    #[error("That picture couldn't be read: {0}")]
    Picture(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;
