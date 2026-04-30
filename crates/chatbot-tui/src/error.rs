use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("TUI error: {0}")]
    TUI(String),
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::TUI(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
pub type CliError = Error;
