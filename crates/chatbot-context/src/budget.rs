use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProviderModel {
    OpenAIgpt4,
    OpenAIgpt35Turbo,
    AnthropicClaude,
    AnthropicClaudeSonnet,
    AnthropicClaudeHaiku,
    Gemini,
    Generic,
}

impl ProviderModel {
    pub fn tokens_per_1k(&self) -> f32 {
        match self {
            ProviderModel::OpenAIgpt4 => 8.0,
            ProviderModel::OpenAIgpt35Turbo => 4.0,
            ProviderModel::AnthropicClaude => 8.0,
            ProviderModel::AnthropicClaudeSonnet => 8.0,
            ProviderModel::AnthropicClaudeHaiku => 4.0,
            ProviderModel::Gemini => 4.0,
            ProviderModel::Generic => 4.0,
        }
    }

    pub fn max_tokens(&self) -> usize {
        match self {
            ProviderModel::OpenAIgpt4 => 128_000,
            ProviderModel::OpenAIgpt35Turbo => 16_385,
            ProviderModel::AnthropicClaude => 200_000,
            ProviderModel::AnthropicClaudeSonnet => 200_000,
            ProviderModel::AnthropicClaudeHaiku => 200_000,
            ProviderModel::Gemini => 32_000,
            ProviderModel::Generic => 100_000,
        }
    }
}

pub trait Tokenizer: Send + Sync {
    fn encode(&self, text: &str) -> Vec<usize>;
    fn decode(&self, tokens: &[usize]) -> String;
    fn token_count(&self, text: &str) -> usize;
}

pub struct TiktokenTokenizer {
    // Placeholder for tiktoken integration
    bytes_per_token: f32,
}

impl TiktokenTokenizer {
    pub fn new(model: ProviderModel) -> Self {
        let bytes_per_token = match model {
            ProviderModel::OpenAIgpt4 => 2.5,
            _ => 4.0,
        };
        Self { bytes_per_token }
    }
}

impl Tokenizer for TiktokenTokenizer {
    fn encode(&self, text: &str) -> Vec<usize> {
        // Approximate encoding based on bytes
        let token_count = (text.len() as f32 / self.bytes_per_token) as usize;
        (0..token_count).collect()
    }

    fn decode(&self, tokens: &[usize]) -> String {
        // Approximate - tiktoken would provide real decoding
        format!("[{} tokens]", tokens.len())
    }

    fn token_count(&self, text: &str) -> usize {
        // For natural language, ~4 chars per token is a decent estimate
        // For code, ~3 chars per token is better
        let code_estimate = text.len() / 3;
        let text_estimate = text.len() / 4;
        // Prefer the lower estimate for safety
        code_estimate.min(text_estimate)
    }
}

#[cfg(feature = "syn")]
pub struct SynBasedTokenizer;

#[cfg(feature = "syn")]
impl Tokenizer for SynBasedTokenizer {
    fn encode(&self, text: &str) -> Vec<usize> {
        use syn::parse_file;
        // Use syn to count Rust items as a rough proxy
        match parse_file(text) {
            Ok(ast) => ast.items.len(),
            Err(_) => text.len() / 4,
        }
    }

    fn decode(&self, tokens: &[usize]) -> String {
        format!("[{} items]", tokens.len())
    }

    fn token_count(&self, text: &str) -> usize {
        use syn::parse_file;
        match parse_file(text) {
            Ok(ast) => ast.items.len(),
            Err(_) => text.len() / 4,
        }
    }
}

pub struct SimpleTokenizer;

impl Tokenizer for SimpleTokenizer {
    fn encode(&self, text: &str) -> Vec<usize> {
        text.split_whitespace().map(|s| s.len()).collect()
    }

    fn decode(&self, tokens: &[usize]) -> String {
        tokens
            .iter()
            .map(|&n| "x".repeat(n))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn token_count(&self, text: &str) -> usize {
        text.split_whitespace().count()
    }
}

pub struct CodeTokenizer {
    bytes_per_token: f32,
}

impl CodeTokenizer {
    pub fn new() -> Self {
        Self {
            bytes_per_token: 3.5, // Code is typically more token-dense
        }
    }
}

impl Tokenizer for CodeTokenizer {
    fn encode(&self, text: &str) -> Vec<usize> {
        let token_count = (text.len() as f32 / self.bytes_per_token) as usize;
        (0..token_count).collect()
    }

    fn decode(&self, tokens: &[usize]) -> String {
        format!("[{} tokens]", tokens.len())
    }

    fn token_count(&self, text: &str) -> usize {
        // Account for programming language tokens being more dense
        (text.len() as f32 / self.bytes_per_token) as usize
    }
}

impl Default for CodeTokenizer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenBudget {
    pub total_budget: usize,
    pub system_prompt_tokens: usize,
    pub project_instructions_tokens: usize,
    pub files_tokens: usize,
    pub search_results_tokens: usize,
    pub tool_results_tokens: usize,
    pub conversation_history_tokens: usize,
    pub remaining_tokens: usize,
}

impl TokenBudget {
    pub fn new(total_budget: usize) -> Self {
        Self {
            total_budget,
            system_prompt_tokens: 0,
            project_instructions_tokens: 0,
            files_tokens: 0,
            search_results_tokens: 0,
            tool_results_tokens: 0,
            conversation_history_tokens: 0,
            remaining_tokens: total_budget,
        }
    }

    pub fn set_system_prompt(&mut self, tokens: usize) {
        self.system_prompt_tokens = tokens;
        self.recalculate_remaining();
    }

    pub fn set_project_instructions(&mut self, tokens: usize) {
        self.project_instructions_tokens = tokens;
        self.recalculate_remaining();
    }

    pub fn set_files(&mut self, tokens: usize) {
        self.files_tokens = tokens;
        self.recalculate_remaining();
    }

    pub fn set_search_results(&mut self, tokens: usize) {
        self.search_results_tokens = tokens;
        self.recalculate_remaining();
    }

    pub fn set_tool_results(&mut self, tokens: usize) {
        self.tool_results_tokens = tokens;
        self.recalculate_remaining();
    }

    pub fn set_conversation_history(&mut self, tokens: usize) {
        self.conversation_history_tokens = tokens;
        self.recalculate_remaining();
    }

    fn recalculate_used(&self) -> usize {
        self.system_prompt_tokens
            + self.project_instructions_tokens
            + self.files_tokens
            + self.search_results_tokens
            + self.tool_results_tokens
            + self.conversation_history_tokens
    }

    fn recalculate_remaining(&mut self) {
        let used = self.recalculate_used();
        self.remaining_tokens = self.total_budget.saturating_sub(used);
    }

    pub fn is_exceeded(&self) -> bool {
        self.remaining_tokens == 0
    }

    pub fn usage_percent(&self) -> f32 {
        let used = self.total_budget - self.remaining_tokens;
        (used as f32 / self.total_budget as f32) * 100.0
    }

    pub fn suggested_compaction(&self) -> Option<CompactionSuggestion> {
        if self.conversation_history_tokens > self.total_budget / 3 {
            Some(CompactionSuggestion::CompactHistory)
        } else if self.files_tokens > self.total_budget / 2 {
            Some(CompactionSuggestion::ReduceFiles)
        } else if self.tool_results_tokens > self.total_budget / 4 {
            Some(CompactionSuggestion::SummarizeToolResults)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CompactionSuggestion {
    CompactHistory,
    ReduceFiles,
    SummarizeToolResults,
}

pub struct TokenBudgetAllocator {
    default_budget: usize,
    min_system_prompt: usize,
    min_project_instructions: usize,
    min_conversation_history: usize,
}

impl TokenBudgetAllocator {
    pub fn new() -> Self {
        Self {
            default_budget: 100_000, // 100k tokens default
            min_system_prompt: 1000,
            min_project_instructions: 500,
            min_conversation_history: 2000,
        }
    }

    pub fn with_default_budget(mut self, budget: usize) -> Self {
        self.default_budget = budget;
        self
    }

    pub fn allocate(&self, inputs: &TokenAllocationRequest) -> TokenBudget {
        let mut budget = TokenBudget::new(self.default_budget);

        // Reserve minimums
        let mut flexible_tokens = self.default_budget
            - self.min_system_prompt
            - self.min_project_instructions
            - self.min_conversation_history;

        // Allocate system prompt (usually fixed)
        let system_tokens = inputs.system_prompt_len.min(self.default_budget / 4);
        budget.set_system_prompt(system_tokens);
        flexible_tokens -= system_tokens;

        // Allocate project instructions
        let instruction_tokens = inputs.project_instructions_len.min(5000);
        budget.set_project_instructions(instruction_tokens);
        flexible_tokens -= instruction_tokens;

        // Allocate based on request
        let file_tokens = self.estimate_tokens(inputs.files_content);
        let search_tokens = self.estimate_tokens(inputs.search_results);
        let tool_tokens = self.estimate_tokens(inputs.tool_results);

        let requested_flexible = file_tokens + search_tokens + tool_tokens;

        // Scale down proportionally if we exceed flexible budget
        if requested_flexible > flexible_tokens {
            let scale = flexible_tokens as f32 / requested_flexible as f32;
            budget.set_files((file_tokens as f32 * scale) as usize);
            budget.set_search_results((search_tokens as f32 * scale) as usize);
            budget.set_tool_results((tool_tokens as f32 * scale) as usize);
        } else {
            budget.set_files(file_tokens);
            budget.set_search_results(search_tokens);
            budget.set_tool_results(tool_tokens);
            // Remaining goes to conversation history
            let history_tokens = flexible_tokens - requested_flexible;
            budget.set_conversation_history(history_tokens.max(self.min_conversation_history));
        }

        budget
    }

    fn estimate_tokens(&self, content: &[String]) -> usize {
        // Rough estimate: 4 chars per token
        content.iter().map(|s| s.len() / 4).sum()
    }
}

impl Default for TokenBudgetAllocator {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct TokenAllocationRequest<'a> {
    pub system_prompt_len: usize,
    pub project_instructions_len: usize,
    pub files_content: &'a [String],
    pub search_results: &'a [String],
    pub tool_results: &'a [String],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_budget_new() {
        let budget = TokenBudget::new(100_000);
        assert_eq!(budget.total_budget, 100_000);
        assert_eq!(budget.remaining_tokens, 100_000);
    }

    #[test]
    fn test_set_system_prompt() {
        let mut budget = TokenBudget::new(100_000);
        budget.set_system_prompt(5000);
        assert_eq!(budget.system_prompt_tokens, 5000);
        assert!(budget.remaining_tokens < 100_000);
    }

    #[test]
    fn test_is_exceeded() {
        let mut budget = TokenBudget::new(1000);
        budget.set_system_prompt(500);
        budget.set_files(600); // exceeds
        assert!(budget.is_exceeded());
    }

    #[test]
    fn test_usage_percent() {
        let mut budget = TokenBudget::new(100_000);
        budget.set_system_prompt(25000);
        assert!((budget.usage_percent() - 25.0).abs() < 0.1);
    }

    #[test]
    fn test_suggested_compaction_history() {
        let mut budget = TokenBudget::new(100_000);
        budget.set_conversation_history(50_000);
        assert_eq!(
            budget.suggested_compaction(),
            Some(CompactionSuggestion::CompactHistory)
        );
    }

    #[test]
    fn test_suggested_compaction_files() {
        let mut budget = TokenBudget::new(100_000);
        budget.set_files(60_000);
        assert_eq!(
            budget.suggested_compaction(),
            Some(CompactionSuggestion::ReduceFiles)
        );
    }

    #[test]
    fn test_allocator_new() {
        let allocator = TokenBudgetAllocator::new();
        assert_eq!(allocator.default_budget, 100_000);
    }

    #[test]
    fn test_allocate() {
        let allocator = TokenBudgetAllocator::new();
        let request = TokenAllocationRequest {
            system_prompt_len: 2000,
            project_instructions_len: 1000,
            files_content: &["fn main() {}".to_string(), "let x = 1;".to_string()],
            search_results: &["Result 1: foo bar".to_string()],
            tool_results: &["Tool output here".to_string()],
        };
        let budget = allocator.allocate(&request);
        assert!(budget.total_budget > 0);
        assert!(budget.remaining_tokens <= budget.total_budget);
    }

    #[test]
    fn test_estimate_tokens() {
        let allocator = TokenBudgetAllocator::new();
        let content = vec!["test content".to_string()];
        let tokens = allocator.estimate_tokens(&content);
        assert!(tokens > 0);
    }

    #[test]
    fn test_budget_serialization() {
        let budget = TokenBudget::new(100_000);
        let json = serde_json::to_string(&budget).unwrap();
        assert!(json.contains("total_budget"));
    }

    #[test]
    fn test_provider_model_tokens_per_1k() {
        assert_eq!(ProviderModel::OpenAIgpt4.tokens_per_1k(), 8.0);
        assert_eq!(ProviderModel::AnthropicClaude.tokens_per_1k(), 8.0);
        assert_eq!(ProviderModel::OpenAIgpt35Turbo.tokens_per_1k(), 4.0);
    }

    #[test]
    fn test_provider_model_max_tokens() {
        assert_eq!(ProviderModel::AnthropicClaude.max_tokens(), 200_000);
        assert_eq!(ProviderModel::OpenAIgpt35Turbo.max_tokens(), 16_385);
    }

    #[test]
    fn test_simple_tokenizer() {
        let tokenizer = SimpleTokenizer;
        let text = "hello world";
        assert_eq!(tokenizer.token_count(text), 2);
        let encoded = tokenizer.encode(text);
        assert_eq!(encoded.len(), 2);
    }

    #[test]
    fn test_code_tokenizer() {
        let tokenizer = CodeTokenizer::new();
        let code = "fn main() { println!(\"hello\"); }";
        let count = tokenizer.token_count(code);
        assert!(count > 0);
        // Code tokenizer should give more tokens than simple tokenizer
        let simple = SimpleTokenizer;
        assert!(count > simple.token_count(code));
    }

    #[test]
    fn test_tiktoken_tokenizer() {
        let tokenizer = TiktokenTokenizer::new(ProviderModel::OpenAIgpt4);
        let text = "hello world";
        let count = tokenizer.token_count(text);
        assert!(count > 0);
    }

    #[test]
    fn test_tokenizer_trait_objects() {
        // Test that we can use tokenizers through trait objects
        let tokenizers: Vec<Box<dyn Tokenizer>> = vec![
            Box::new(SimpleTokenizer),
            Box::new(CodeTokenizer::new()),
            Box::new(TiktokenTokenizer::new(ProviderModel::Generic)),
        ];
        let text = "test content for tokenization";
        for tokenizer in tokenizers {
            let count = tokenizer.token_count(text);
            assert!(count > 0, "All tokenizers should return count > 0");
        }
    }
}
