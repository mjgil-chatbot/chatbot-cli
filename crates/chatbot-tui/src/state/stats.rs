use std::fmt::Write;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StorageStats {
    pub sessions_size: u64,
    pub transcripts_size: u64,
    pub checkpoints_size: u64,
    pub tasks_size: u64,
    pub logs_size: u64,
}

impl StorageStats {
    pub fn total(&self) -> u64 {
        self.sessions_size
            + self.transcripts_size
            + self.checkpoints_size
            + self.tasks_size
            + self.logs_size
    }

    pub fn formatted(&self) -> String {
        let mut output = String::new();
        let _ = write!(
            output,
            "sessions={} transcripts={} checkpoints={} tasks={} logs={} total={}",
            self.sessions_size,
            self.transcripts_size,
            self.checkpoints_size,
            self.tasks_size,
            self.logs_size,
            self.total()
        );
        output
    }
}
