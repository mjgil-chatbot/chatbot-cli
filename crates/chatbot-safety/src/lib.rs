//! Safety and policy enforcement crate for chatbot.
//!
//! Owns: approval engine, audit trail, path checks, guardian pipeline, permission profiles, sandbox.
//! Must NOT own: transcript storage, provider-specific parsing.

pub mod approval_audit;
pub mod approval_engine;
pub mod audit_trail;
pub mod checkpoint;
pub mod checkpoint_manager;
pub mod destructive_command;
pub mod error;
pub mod full_access_warning;
#[allow(unused_imports, unused_variables, clippy::unnecessary_cast)]
pub mod guardian;
pub mod guardian_pipeline;
#[allow(unused_variables, clippy::manual_strip)]
pub mod managed_policy;
pub mod network_policy;
pub mod permission_profiles;
pub mod protected_paths;
#[cfg(test)]
pub mod safety_integration_tests;
pub mod sandbox;
pub mod secret_scanner;
pub mod workspace_boundary;

pub use approval_audit::{ApprovalAuditEmitter, ApprovalAuditRecord, AuditError};
pub use approval_engine::{
    ApprovalDecision, ApprovalEngine, ApprovalRequest, ApprovalResult, RiskClass,
};
pub use audit_trail::{AuditEvent, AuditEventType, AuditTrail};
pub use checkpoint::{CheckpointMetadata, CheckpointStore};
pub use checkpoint_manager::CheckpointManager;
pub use destructive_command::DestructiveClassifier;
pub use error::{Error, Result};
pub use full_access_warning::{FullAccessGate, FullAccessWarning};
pub use guardian::{
    GuardianDecision, GuardianPipeline, GuardianReviewRequest, GuardianReviewResult,
    GuardianReviewer, GuardianRule, ModelBasedGuardian, RuleBasedGuardian,
};
pub use guardian_pipeline::{GuardianApprovalPipeline, GuardianPipelineError};
pub use managed_policy::{ManagedPolicy, PolicyManager};
pub use network_policy::NetworkPolicy;
pub use permission_profiles::{PermissionChecker, PermissionProfile, ToolCategory};
pub use protected_paths::ProtectedPathPolicy;
pub use sandbox::{FilesystemSandbox, NetworkSandbox, OsSandbox, Platform, ProcessSandbox};
pub use secret_scanner::SecretScanner;
pub use workspace_boundary::WorkspaceBoundary;
