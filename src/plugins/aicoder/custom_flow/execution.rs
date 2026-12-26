use std::collections::HashMap;
use std::path::Path;

use crate::flow_canvas::card::{CardKind, CardPayloadKind, CardStatus, FlowCard};
use crate::flow_canvas::edge::FlowEdge;
use crate::flow_canvas::loop_container::topological_order_for;

use super::super::openai::{ChatMessage, DummyOpenAiClient};
use super::runner::{evaluate_condition_truthiness, run_program_command_with_mode};
use crate::trust::TrustMode;
use super::session::{
    build_effective_prompt, collect_parent_session_in, parse_loop_repeat_count, push_session_turn,
    run_prompt_in_session,
};

/// Recursively executes a graph level (outer canvas or inner Loop sub-DAG).
#[allow(clippy::too_many_arguments)]
pub(super) fn execute_graph(
    cards: &mut [FlowCard],
    edges: &mut [FlowEdge],
    cwd: Option<&Path>,
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    base_session: &[ChatMessage],
    card_sessions: &mut HashMap<String, Vec<ChatMessage>>,
    trust_mode: TrustMode,
) -> String {
    let mut last_res = String::new();
    let (topo_order, _) = topological_order_for(cards, edges);

    for id in &topo_order {
        let Some(idx) = cards.iter().position(|c| c.id == *id) else {
            continue;
        };

        let mut session = collect_parent_session_in(edges, &topo_order, id, card_sessions, base_session);
        let prompt = cards[idx].prompt.clone();
        let payload_kind = cards[idx].payload_kind;
        let card_kind = cards[idx].card_kind;
        let files = cards[idx].files.clone();

        let (response, summary_text) = match card_kind {
            CardKind::Condition => execute_condition_card(&prompt, payload_kind, &files, cwd, openai, file_path, &mut session, trust_mode),
            CardKind::Task => execute_task_card(&prompt, payload_kind, &files, cwd, openai, file_path, &mut session, trust_mode),
            CardKind::Loop => execute_loop_card(&mut cards[idx], &prompt, payload_kind, &files, cwd, openai, file_path, &mut session, trust_mode),
        };

        card_sessions.insert(id.clone(), session);
        last_res = response.clone();
        cards[idx].status = CardStatus::Complete;
        cards[idx].response = response;
        cards[idx].summary = summary_text;
    }

    for edge in edges.iter_mut() {
        edge.active = true;
    }

    last_res
}

#[allow(clippy::too_many_arguments)]
fn execute_condition_card(
    prompt: &str,
    payload_kind: CardPayloadKind,
    files: &[String],
    cwd: Option<&Path>,
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &mut Vec<ChatMessage>,
    trust_mode: TrustMode,
) -> (String, String) {
    if payload_kind == CardPayloadKind::Program {
        let (cmd, result) = run_program_command_with_mode(prompt, files, cwd, "true", trust_mode);
        let (is_true, exec_res) = match result {
            Ok(out) => (evaluate_condition_truthiness(&out), out),
            Err(err) => (false, err),
        };
        let decision = if is_true { "[TRUE / PASSED]" } else { "[FALSE / NOT MET]" };
        let response = format!(
            "### Condition Evaluation: {}\n\n\
            ⚙ Logic: Program\n\
            Command: `{}`\n\
            Output:\n{}\n\
            Decision: {}",
            decision,
            prompt,
            exec_res,
            if is_true {
                "Condition satisfied (Branch True)"
            } else {
                "Condition not met (Branch False)"
            }
        );
        push_session_turn(session, cmd, response.clone());
        return (
            response,
            if is_true { "Condition: True" } else { "Condition: False" }.to_string(),
        );
    }

    let effective_prompt = build_effective_prompt(prompt, files);
    let cond_prompt = format!(
        "Evaluate whether the following condition is met based on codebase context. Answer with TRUE or FALSE and explain briefly:\n{}",
        effective_prompt
    );
    let raw_res = run_prompt_in_session(openai, file_path, &cond_prompt, session);
    let is_true = evaluate_condition_truthiness(&raw_res);
    let decision = if is_true { "[TRUE / PASSED]" } else { "[FALSE / NOT MET]" };
    (
        format!(
            "### Condition Evaluation: {}\n\n\
            ✦ Logic: Prompt Evaluation\n\
            Query: {}\n\
            Assessment:\n{}",
            decision, effective_prompt, raw_res
        ),
        if is_true { "Condition: True" } else { "Condition: False" }.to_string(),
    )
}

#[allow(clippy::too_many_arguments)]
fn execute_task_card(
    prompt: &str,
    payload_kind: CardPayloadKind,
    files: &[String],
    cwd: Option<&Path>,
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &mut Vec<ChatMessage>,
    trust_mode: TrustMode,
) -> (String, String) {
    if payload_kind == CardPayloadKind::Program {
        let (_, exec_res) = run_program_command_with_mode(prompt, files, cwd, "", trust_mode);
        let (response, summary) = match exec_res {
            Ok(out) => (
                format!("### Execution Completed: `{}`\n\nOutput:\n{}", prompt, out),
                "Completed".to_string(),
            ),
            Err(err) => (
                format!("### Execution Failed: `{}`\n\nError:\n{}", prompt, err),
                "Failed".to_string(),
            ),
        };
        push_session_turn(session, prompt.to_string(), response.clone());
        return (response, summary);
    }

    let effective_prompt = build_effective_prompt(prompt, files);
    let res = run_prompt_in_session(openai, file_path, &effective_prompt, session);
    (
        format!(
            "### Task Execution: [COMPLETED]\n\n\
            ✦ Agent: Autonomous Execution\n\
            Prompt: {}\n\n\
            Result:\n{}",
            effective_prompt, res
        ),
        "Completed".to_string(),
    )
}

fn run_loop_inner_iterations(
    loop_card: &mut FlowCard,
    iterations: usize,
    cwd: Option<&Path>,
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &[ChatMessage],
    trust_mode: TrustMode,
) -> Vec<String> {
    if loop_card.inner_cards.is_empty() || iterations == 0 {
        return Vec::new();
    }

    let mut iter_logs = Vec::with_capacity(iterations);
    for iter_idx in 0..iterations {
        let mut iter_base = session.to_vec();
        if iterations > 1 {
            iter_base.push(ChatMessage {
                role: "user".to_string(),
                content: format!("Loop iteration {}/{}", iter_idx + 1, iterations),
            });
        }
        let mut inner_sessions = HashMap::new();
        let inner_last = execute_graph(
            &mut loop_card.inner_cards,
            &mut loop_card.inner_edges,
            cwd,
            openai,
            file_path,
            &iter_base,
            &mut inner_sessions,
            trust_mode,
        );
        let preview = inner_last.lines().next().unwrap_or("Completed").trim();
        iter_logs.push(format!(
            "Iteration {} ({} inner cards): {}",
            iter_idx + 1,
            loop_card.inner_cards.len(),
            preview
        ));
    }
    iter_logs
}

#[allow(clippy::too_many_arguments)]
fn execute_loop_card(
    loop_card: &mut FlowCard,
    prompt: &str,
    payload_kind: CardPayloadKind,
    files: &[String],
    cwd: Option<&Path>,
    openai: &DummyOpenAiClient,
    file_path: Option<&Path>,
    session: &mut Vec<ChatMessage>,
    trust_mode: TrustMode,
) -> (String, String) {
    if payload_kind == CardPayloadKind::Program {
        let (cmd, result) =
            run_program_command_with_mode(prompt, files, cwd, "echo Iteration 1", trust_mode);
        let (exec_ok, exec_res) = match result {
            Ok(out) => (true, out),
            Err(err) => (false, err),
        };
        let iterations = if let Some(n) = parse_loop_repeat_count(prompt) {
            n
        } else if !prompt.trim().is_empty() && (!exec_ok || !evaluate_condition_truthiness(&exec_res))
        {
            0
        } else {
            1
        };
        let iter_logs = run_loop_inner_iterations(
            loop_card,
            iterations,
            cwd,
            openai,
            file_path,
            session,
            trust_mode,
        );
        let inner_section = if iter_logs.is_empty() {
            String::new()
        } else {
            format!("\n\nInner Cards ({} runs):\n{}", iter_logs.len(), iter_logs.join("\n"))
        };
        let response = format!(
            "### Loop Execution: [COMPLETED]\n\n\
            ⚙ Logic: Program\n\
            Command:\n`{}`\n\n\
            Iteration Output:\n{}{}\n\
            Status: Loop completed successfully.",
            prompt, exec_res, inner_section
        );
        push_session_turn(session, cmd, response.clone());
        return (response, "Loop Completed".to_string());
    }

    let effective_prompt = build_effective_prompt(prompt, files);
    let iterations = parse_loop_repeat_count(prompt).unwrap_or(1);
    let loop_prompt = if effective_prompt.trim().is_empty() {
        format!(
            "Execute iterative workflow loop across {} inner card(s).",
            loop_card.inner_cards.len()
        )
    } else {
        format!(
            "Execute iterative workflow loop for task:\n{}\nPerform required iterations and summarize progress.",
            effective_prompt
        )
    };
    let raw_res = run_prompt_in_session(openai, file_path, &loop_prompt, session);
    let iter_logs = run_loop_inner_iterations(
        loop_card,
        iterations,
        cwd,
        openai,
        file_path,
        session,
        trust_mode,
    );
    let inner_section = if iter_logs.is_empty() {
        String::new()
    } else {
        format!("\n\nInner Cards ({} runs):\n{}", iter_logs.len(), iter_logs.join("\n"))
    };
    let response = format!(
        "### Loop Execution: [COMPLETED]\n\n\
        ✦ Logic: Prompt Iteration\n\
        Task: {}\n\n\
        Iterations Summary:\n{}{}",
        effective_prompt, raw_res, inner_section
    );
    push_session_turn(session, loop_prompt, response.clone());
    (response, "Loop Completed".to_string())
}
