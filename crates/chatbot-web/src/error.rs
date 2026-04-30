use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Web error: {0}")]
    Web(String),
}

pub type Result<T> = std::result::Result<T, Error>;
