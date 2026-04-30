use crate::session::{SessionId};
use thiserror::Error;

use super::session::ExecutorError;

impl RuntimeExecutor {
    /// Delete a session.
    pub async fn delete_session(&self, session_id: &SessionId) -> Option<crate::session::Session> {
        let mut manager = self.session_manager.write().await;
        manager.delete_session(session_id)
    }
}