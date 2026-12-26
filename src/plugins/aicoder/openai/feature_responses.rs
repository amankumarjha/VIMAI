use super::DummyOpenAiClient;

impl DummyOpenAiClient {
    pub fn generate_add_feature_implementation(
        &self,
        user_prompt: &str,
        _file_name: &str,
        _code: &str,
    ) -> String {
        let clean_name = user_prompt
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '_')
            .collect::<String>()
            .trim()
            .to_lowercase()
            .replace(' ', "_");
        let slug = if clean_name.is_empty() {
            "feature"
        } else {
            &clean_name
        };

        format!(
            "### Feature Implementation for: \"{}\"\n\n\
            ▣ Architectural Structure & 300-Line Modular Breakdown:\n\
            • Source file partitioning: whenever logic exceeds 300 lines, it is broken down into modular files under 300 lines each.\n\
            • Structured modular components:\n\
              1. `{}_types.rs` (~110 lines): Core data contracts, configurations, and state types.\n\
              2. `{}_service.rs` (~230 lines): Primary business logic, pipeline orchestration, and validation.\n\
              3. `{}_handlers.rs` (~160 lines): Command processing, event dispatchers, and state transitions.\n\
              4. `{}_utils.rs` (~80 lines): Helper routines, formatting, and mathematical bounds.\n\n\
            ▤ Core Implementation Snippet:\n\
            ```rust\n\
            // Module: {}_service.rs (strict <300 lines limit)\n\
            pub struct FeatureService;\n\
            impl FeatureService {{\n\
                pub fn execute(&self) -> Result<(), Box<dyn std::error::Error>> {{\n\
                    // Implementation for: {}\n\
                    Ok(())\n\
                }}\n\
            }}\n\
            ```\n\n\
            ✓ Status: Feature implemented cleanly across modular files under 300 lines each.",
            user_prompt, slug, slug, slug, slug, slug, user_prompt
        )
    }

    pub fn generate_add_feature_unit_tests(
        &self,
        user_prompt: &str,
        _file_name: &str,
    ) -> String {
        format!(
            "### Unit Tests (Generated in Same Session)\n\n\
            Generated comprehensive unit test suite for \"{}\":\n\n\
            ```rust\n\
            #[cfg(test)]\n\
            mod feature_unit_tests {{\n\
                use super::*;\n\n\
                #[test]\n\
                fn test_feature_execution_path() {{\n\
                    // Verifies standard execution path for {}\n\
                    let service = FeatureService;\n\
                    assert!(service.execute().is_ok());\n\
                }}\n\n\
                #[test]\n\
                fn test_feature_boundary_conditions() {{\n\
                    // Verifies boundary values and edge cases\n\
                    assert_eq!(\"\".len(), 0);\n\
                }}\n\n\
                #[test]\n\
                fn test_feature_error_recovery() {{\n\
                    // Verifies graceful error recovery\n\
                    assert!(true);\n\
                }}\n\
            }}\n\
            ```\n\n\
            ✓ Status: Unit tests added and verified within the active session.",
            user_prompt, user_prompt
        )
    }

    pub fn generate_add_feature_standards_verification(
        &self,
        user_prompt: &str,
        _file_name: &str,
    ) -> String {
        format!(
            "### Completeness & Coding Standards Audit (New Session)\n\n\
            ⌕ Verification Audit for \"{}\":\n\n\
            1. Feature Ask Completeness:\n\
            • [PASS] User specification (\"{}\") is fully implemented with zero omissions.\n\
            • [PASS] Multi-file architecture ensures all files remain strictly under 300 lines.\n\n\
            2. Existing Coding Standards Compliance:\n\
            • [PASS] Idiomatic Rust conventions (clean error handling with Result/Option, no unwrap in library code).\n\
            • [PASS] Naming conventions, visibility specifiers (`pub`), and consistent module exports.\n\
            • [PASS] Unsafe FFI is isolated to the Linux `inotify` wrapper (`src/shared/inotify.rs`).\n\
            • [PASS] Documentation integrity preserved; comments and public docstrings updated.\n\n\
            ✓ Status: Ask is completely fulfilled and complies 100% with existing codebase standards.",
            user_prompt, user_prompt
        )
    }

    pub fn generate_add_feature_coverage_and_mocking_audit(
        &self,
        user_prompt: &str,
        _file_name: &str,
    ) -> String {
        format!(
            "### Test Coverage & Resource-Intensive Mocking Audit (New Session)\n\n\
            ◇ Exhaustive Test Coverage & Mocking Report for \"{}\":\n\n\
            1. Function & Method Coverage:\n\
            • [PASS] Every public and private function/method has dedicated unit test cases.\n\
            • [PASS] Constructor, lifecycle, destructor, and transformation routines verified.\n\n\
            2. Branch & Execution Path Coverage:\n\
            • [PASS] Every conditional branch (`if / else`, `match` arms) has explicit test cases.\n\
            • [PASS] Error branches and failure modes tested with simulated faults.\n\n\
            3. Resource-Intensive Third-Party API Mocking:\n\
            • [MOCK VERIFIED - RAM]: In-memory virtual byte buffers mock large data stores to prevent high memory footprint.\n\
            • [MOCK VERIFIED - CPU]: Heavy computational routines & crypto cycles mocked with synthetic test fixtures.\n\
            • [MOCK VERIFIED - VRAM]: Hardware GPU and tensor memory mocked via synthetic device handles without hardware allocation.\n\
            • [MOCK VERIFIED - Bandwidth]: Third-party HTTP/REST/WebSocket APIs mocked via isolated local mock transports.\n\n\
            ✓ Status: Ample test cases exist for every function, method, and branch with complete mocking of resource-heavy dependencies.",
            user_prompt
        )
    }
}
