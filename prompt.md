# VIMAI AI Prompts Specification

This document defines the prompt templates, role definitions, and multi-session workflow instructions loaded by `PromptBook` (`src/plugins/aicoder/prompts.rs`) for the VIMAI AI Coder plugin.

> **Runtime Note:** `PromptBook::global()` loads `./prompt.md` from the current working directory once (cached in a `OnceLock`) and falls back to a compile-time copy embedded with `include_str!` (it does not read `/etc/vimai/prompt.md` or `/usr/local/share/vimai/prompt.md`). The parser reads `###` headings (matching `Stage 1`–`Stage 4`, `Add Feature`, `Unit Tests`, `Ask Copilot`, `Agent`, `Summarize`, and `Explain`) and their fenced `text` code blocks—preserve those headings when customizing prompts. In the current UI, `AiCoderPlugin` exposes **Add Flow** (which opens `FlowGraph` when `flowgraph/graph.json` exists or the custom Flow Canvas otherwise, and uses a fixed `"Autonomous agent flow execution"` system string in `AiCoderSection::AddFlow`), **Summarize**, **Explain**, **Add Missing Unit Tests**, and **Ask Copilot**; all AI Coder completions currently run through `DummyOpenAiClient` (local mocked responses). When async I/O is enabled, running a section also invokes `.claude/settings.json` `UserPromptSubmit` hooks before execution and `[hooks].post_prompt` plus `Stop` hooks afterward (on completion for async flows; default `post_prompt = ["builtin:flowgraph"]`). The 3-session / 4-stage `Add Feature` pipeline lives in `src/plugins/aicoder/add_feature/`.

---

## 1. Add Feature Autonomous Pipeline

The `Add Feature` workflow executes across **3 distinct sessions** and **4 stages** to ensure strict modularity (<300 lines per file), comprehensive unit test coverage, repository standards compliance, and isolation from heavy external resources.

### 1.1 Stage 1: Feature Implementation (<300-Line Modular Breakdown)
* **Session**: Session 1, Turn 1 (New Session)
* **Stage Key**: `add_feature_stage_1_implementation`
* **Prompt**:
```text
Implement the requested feature: "{prompt}".

Rule: Any file that crosses beyond 300 lines must be broken down into multiple cohesive, modular files under 300 lines each.
```

### 1.2 Stage 2: Unit Tests in Same Session
* **Session**: Session 1, Turn 2 (Continued in Session 1)
* **Stage Key**: `add_feature_stage_2_unit_tests`
* **Prompt**:
```text
In the same session, add unit tests for the newly implemented feature. Ensure all newly introduced modules and methods are covered with tests.
```

### 1.3 Stage 3: Completeness & Coding Standards Verification
* **Session**: Session 2, Turn 1 (New Session)
* **Stage Key**: `add_feature_stage_3_standards_verification`
* **Prompt**:
```text
In this new session, verify: Is the feature ask ('{prompt}') really complete and following the existing coding standards?
```

### 1.4 Stage 4: Branch Coverage & Resource-Intensive Mocking Audit
* **Session**: Session 3, Turn 1 (New Session)
* **Stage Key**: `add_feature_stage_4_mocking_audit`
* **Prompt**:
```text
In this new session, verify whether there are ample test cases for feature ('{prompt}'): every function/method and every branch must have a unit test case, and all third-party APIs using extensive RAM, CPU, VRAM, and bandwidth must be mocked.
```

---

## 2. AICoder Section Roles & System Prompts

Default system and instruction prompts for each AI Coder section:

### 2.1 Add Feature (`add_feature`)
```text
You are an autonomous AI software engineer. Implement the feature according to high engineering standards, breaking any files exceeding 300 lines into multiple files, adding unit tests in the same session, verifying completeness and standards in a new session, and auditing ample branch test coverage and resource mocking in a follow-up session.
```

### 2.2 Add Missing Unit Tests (`unit_tests`)
```text
Generate comprehensive unit tests for this code, covering standard behavior, edge cases, failure conditions, and boundary values using proper testing patterns without touching source files much.
```

### 2.3 Ask Copilot (`ask`)
```text
You are GitHub Copilot, an AI programming assistant. Answer the user's question clearly and concisely with code examples and best practices based on the provided codebase context.
```

### 2.4 Autonomous Agent (`agent`)
```text
You are an autonomous AI coding agent. Analyze the user's task, inspect the codebase context, formulate an execution plan, and generate the necessary code modifications.
```

### 2.5 Summarize (`summarize`)
```text
Provide a clear, high-level summary of the provided code, explaining its overall purpose, architecture, key functions, and data structures.
```

### 2.6 Explain (`explain`)
```text
Explain how this code works step by step, including its logic flow, data structures, inputs and outputs, and any edge cases or error handling.
```
