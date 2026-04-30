//! Context management crate for chatbot.
//!
//! Owns: repo map, ignore rules, token budgeting, context assembly, memory store.
//! Must NOT own: provider transport, runtime orchestration.

pub mod budget;
pub mod cache;
pub mod context;
pub mod dep_graph;
pub mod error;
pub mod fixtures;
pub mod ignore;
pub mod instructions;
pub mod memory;
pub mod mentions;
pub mod ranking;
pub mod repo_map;
pub mod symbols;
pub mod workspace;

pub use budget::{
    CodeTokenizer, CompactionSuggestion, ProviderModel, SimpleTokenizer, TiktokenTokenizer,
    TokenAllocationRequest, TokenBudget, TokenBudgetAllocator, Tokenizer,
};
pub use cache::{CacheEntry, CacheError, SearchCache, SearchCacheValue, SearchResult};
pub use context::{
    ContextAssemblerConfig, ContextAssemblyRequest, ContextBundle, FileContext, FileInput,
    ToolInput, ToolSchema,
};
pub use dep_graph::{DependencyEdge, DependencyGraph, ModuleNode};
pub use error::{Error, Result};
pub use fixtures::{
    Fixtures, IgnoreFixture, IgnoreTestCase, InstructionFixture, InstructionFixtureFile,
    RankingFixture, RepoMapFixture, SymbolFixture,
};
pub use ignore::IgnoreRules;
pub use instructions::{InstructionFile, InstructionLoader, ProjectInstructions};
pub use memory::{MemoryEntry, MemoryError, MemoryStore, SharedMemoryStore};
pub use mentions::{FileMention, MentionKind, MentionParser};
pub use ranking::{RankReason, RankedContext, RankedItem, SemanticRanker};
pub use repo_map::{
    DirectoryEntry, FileCategory, GitStatusSummary, ImportantFile, LanguageStat, RepoMap,
    RepoMapGenerator,
};
pub use symbols::{Symbol, SymbolExtractor, SymbolIndex, SymbolKind};
pub use workspace::{
    DiscoveredWorkspace, LanguageEcosystem, PackageManager, WorkspaceDiscovery, WorkspaceInfo,
    WorkspaceKind, WorkspaceRoot, WorkspaceRootMetadata,
};
