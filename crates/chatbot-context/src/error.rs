use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Context error: {0}")]
    Context(String),
}

pub type Result<T> = std::result::Result<T, Error>;
