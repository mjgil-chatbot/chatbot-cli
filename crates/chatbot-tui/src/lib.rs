pub mod error;
pub mod state;

pub use error::{CliError, Error, Result};

pub fn run_tui() -> Result<()> {
    Err(Error::TUI(
        "interactive TUI is unavailable in this workspace snapshot".to_string(),
    ))
}
