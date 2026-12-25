//! Which of Claude Code's permission prompts wait for the person.
//!
//! `PermissionRequest` comes when a prompt opens, and no event when it is
//! answered: a command allowed at once and then running for minutes looks the
//! same as one still waiting. Six seconds later a `Notification` of type
//! `permission_prompt` says that nobody answered yet. Until then the ask is
//! deferrable.
//!
//! With permissions bypassed the only prompts left are the agent's own
//! questions and the check on dangerous commands. The check refuses by itself
//! after two minutes and the agent finds another way, so it stays deferrable.

use serde_json::{Value, json};

use super::payload::{get_str, notification_type};
use crate::model::Job;

/// What the last prompt was, for the notification that follows without saying.
pub(crate) const PROMPT_EXTENSION: &str = "approvalPrompt";

const BYPASSED: &str = "bypassPermissions";
/// Tools that ask the person something: nobody else can answer.
const QUESTIONS: [&str; 2] = ["AskUserQuestion", "ExitPlanMode"];

/// Fill in `job`, about to replace `stored`, after the Claude Code `event`.
pub(super) fn weigh(event: &str, payload: &Value, stored: Option<&Job>, job: &mut Job) {
    match event {
        "permissionrequest" => {
            let tool = get_str(payload, &["tool_name"]).unwrap_or_default();
            let question = QUESTIONS.contains(&tool);
            let bypassed = get_str(payload, &["permission_mode"]) == Some(BYPASSED);
            job.attention.deferrable = (!question).then_some(true);
            job.extensions.insert(
                PROMPT_EXTENSION.into(),
                json!({"tool": tool, "resolvesItself": bypassed && !question}),
            );
        }
        "notification" if notification_type(payload) == "permission_prompt" => {
            let Some(stored) = stored else { return };
            let resolves_itself = stored
                .extensions
                .get(PROMPT_EXTENSION)
                .is_some_and(|prompt| prompt["resolvesItself"] == true);
            // The request said which command; this says only that it waits.
            if stored.attention.reason.as_deref() == Some("approval") {
                job.attention = stored.attention.clone();
                job.current = stored.current.clone();
            }
            job.attention.deferrable = resolves_itself.then_some(true);
        }
        _ => {}
    }
}
