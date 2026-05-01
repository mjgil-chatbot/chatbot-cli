//! Skills and subagent management crate for chatbot.
//!
//! Owns: skill discovery, loading, metadata, runtime, subagent orchestration.
//! Must NOT own: provider transport, session storage.

pub mod builtin;
pub mod discovery;
pub mod loader;
pub mod metadata;
#[allow(unused_variables)]
pub mod runtime;
pub mod skill;
pub mod subagent;

pub use discovery::SkillDiscovery;
pub use loader::SkillLoader;
pub use metadata::{SkillMetadata, SkillTool, SkillTrigger};
pub use runtime::{
    FindingSeverity, SubagentError, SubagentFinding, SubagentResult, SubagentRuntime,
};
pub use skill::{Skill, SkillId};
pub use subagent::{Subagent, SubagentConfig, SubagentId};
