pub mod copilot_responses;
pub mod feature_responses;

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use super::add_feature::AddFeatureStage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiCoderSection {
    Summarize,
    Explain,
    UnitTests,
    Ask,
    AddFlow,
}

#[allow(non_upper_case_globals)]
impl AiCoderSection {
    pub const CustomFlow: AiCoderSection = AiCoderSection::AddFlow;

    pub fn id(&self) -> &'static str {
        match self {
            AiCoderSection::Summarize => "summarize",
            AiCoderSection::Explain => "explain",
            AiCoderSection::UnitTests => "unit_tests",
            AiCoderSection::Ask => "ask",
            AiCoderSection::AddFlow => "add_flow",
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            AiCoderSection::Summarize => "Summarize",
            AiCoderSection::Explain => "Explain",
            AiCoderSection::UnitTests => "Add Missing Unit Tests",
            AiCoderSection::Ask => "Ask Copilot",
            AiCoderSection::AddFlow => "Add Flow",
        }
    }

    /// Default Copilot prompt loaded dynamically from `prompt.md` matching /summarize, /explain, /tests, /ask, and /add_flow
    pub fn default_copilot_prompt(&self) -> &'static str {
        let book = super::prompts::PromptBook::global();
        match self {
            AiCoderSection::Summarize => &book.summarize_system,
            AiCoderSection::Explain => &book.explain_system,
            AiCoderSection::UnitTests => &book.unit_tests_system,
            AiCoderSection::Ask => &book.ask_copilot_system,
            AiCoderSection::AddFlow => "Autonomous agent flow execution",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChoice {
    pub index: usize,
    pub message: ChatMessage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub object: String,
    pub model: String,
    pub choices: Vec<ChatChoice>,
}

#[derive(Debug, Clone)]
pub struct DummyOpenAiClient {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
}

impl Default for DummyOpenAiClient {
    fn default() -> Self {
        Self::new(None)
    }
}

fn read_target_context(file_path: Option<&Path>) -> (String, String, String) {
    let (file_name, code_content) = if let Some(path) = file_path {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "code".to_string());
        let content = fs::read_to_string(path).unwrap_or_default();
        (name, content)
    } else {
        ("workspace".to_string(), String::new())
    };
    let snippet = crate::shared::truncate_utf8(&code_content, 3000).to_string();
    (file_name, code_content, snippet)
}

impl DummyOpenAiClient {
    pub fn new(model: Option<String>) -> Self {
        let base_url = std::env::var("OPENAI_BASE_URL")
            .unwrap_or_else(|_| "https://api.openai.com/v1".to_string());
        let api_key = std::env::var("OPENAI_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let model = model
            .map(|m| {
                if m.starts_with("${env:") && m.ends_with('}') {
                    let inner = &m[6..m.len() - 1];
                    if let Some(def_idx) = inner.find(":-") {
                        let var_name = &inner[..def_idx];
                        let default_val = &inner[def_idx + 2..];
                        std::env::var(var_name).unwrap_or_else(|_| default_val.to_string())
                    } else {
                        std::env::var(inner).unwrap_or_else(|_| m)
                    }
                } else {
                    m
                }
            })
            .or_else(|| std::env::var("OPENAI_MODEL").ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "gpt-4o".to_string());

        Self {
            base_url,
            api_key,
            model,
        }
    }

    /// Build standard OpenAI ChatCompletion payload
    pub fn build_request(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        code_context: Option<&str>,
        target_name: &str,
    ) -> ChatCompletionRequest {
        self.build_chat_request(section, custom_prompt, code_context, target_name, &[])
    }

    /// Build standard OpenAI ChatCompletion payload with multi-turn session history
    pub fn build_chat_request(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        code_context: Option<&str>,
        target_name: &str,
        session_history: &[ChatMessage],
    ) -> ChatCompletionRequest {
        let system_prompt = section.default_copilot_prompt();
        let code = code_context.unwrap_or("(no code available)");
        let user_content = match section {
            AiCoderSection::Summarize => {
                format!("Summarize the following code file: {}\n\n```\n{}\n```", target_name, code)
            }
            AiCoderSection::Explain => {
                format!("Explain the following code step-by-step: {}\n\n```\n{}\n```", target_name, code)
            }
            AiCoderSection::UnitTests => {
                format!("Generate comprehensive unit tests for: {}\n\n```\n{}\n```", target_name, code)
            }
            AiCoderSection::Ask => {
                let question = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("What does this code do and how can I use or improve it?");
                format!("Question: {}\nTarget File: {}\n\n```\n{}\n```", question, target_name, code)
            }
            AiCoderSection::AddFlow => {
                let prompt_text = custom_prompt
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Flow step");
                format!("Add Flow Request: {}\nTarget: {}\n\n```\n{}\n```", prompt_text, target_name, code)
            }
        };

        let mut messages = vec![ChatMessage {
            role: "system".to_string(),
            content: system_prompt.to_string(),
        }];
        messages.extend(session_history.iter().cloned());
        messages.push(ChatMessage {
            role: "user".to_string(),
            content: user_content,
        });

        ChatCompletionRequest {
            model: self.model.clone(),
            messages,
            temperature: Some(0.2),
        }
    }

    /// Connect to dummy OpenAI-based API and return completion response with session history
    pub fn complete_with_history(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_path: Option<&Path>,
        session_history: &[ChatMessage],
    ) -> String {
        let (file_name, _, snippet) = read_target_context(file_path);
        let _req =
            self.build_chat_request(section, custom_prompt, Some(&snippet), &file_name, session_history);
        self.generate_dummy_response_with_history(
            section,
            custom_prompt,
            &file_name,
            &snippet,
            session_history,
        )
    }

    /// Connect to dummy OpenAI-based API and return completion response (starts new session)
    pub fn complete(
        &self,
        section: AiCoderSection,
        custom_prompt: Option<&str>,
        file_path: Option<&Path>,
    ) -> String {
        self.complete_with_history(section, custom_prompt, file_path, &[])
    }

    pub fn complete_add_feature_stage(
        &self,
        stage: &AddFeatureStage,
        user_prompt: &str,
        file_path: Option<&Path>,
        session_history: &[ChatMessage],
    ) -> String {
        let (file_name, code_content, snippet) = read_target_context(file_path);
        let _req = self.build_chat_request(
            AiCoderSection::AddFlow,
            Some(user_prompt),
            Some(&snippet),
            &file_name,
            session_history,
        );

        match stage {
            AddFeatureStage::Implementation => {
                self.generate_add_feature_implementation(user_prompt, &file_name, &code_content)
            }
            AddFeatureStage::UnitTestsInSession => {
                self.generate_add_feature_unit_tests(user_prompt, &file_name)
            }
            AddFeatureStage::CompletenessVerification => {
                self.generate_add_feature_standards_verification(user_prompt, &file_name)
            }
            AddFeatureStage::TestCoverageAudit => {
                self.generate_add_feature_coverage_and_mocking_audit(user_prompt, &file_name)
            }
        }
    }
}
