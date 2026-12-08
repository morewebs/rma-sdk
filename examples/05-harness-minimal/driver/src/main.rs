use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use rma_harness_sdk::{
    AgentEntry, ApprovalOption, CatalogOutput, CommandEntry, CommandsOutput, DaemonCommand,
    DriverEvent, Emitter, HarnessDriver, ModelDescriptor, ProbeResult, run_stdio,
};
use serde_json::json;

struct MinimalDriver {
    model: String,
    permission_mode: String,
    pending_prompt: Option<String>,
}

impl HarnessDriver for MinimalDriver {
    fn probe(&self) -> ProbeResult {
        ProbeResult {
            available: true,
            version: Some("0.1.0".into()),
            signed_in: Some(true),
            reason: None,
        }
    }

    fn catalog(&self) -> Option<CatalogOutput> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Some(CatalogOutput {
            captured_at: now_ms,
            default: Some("minimal-fast".into()),
            models: vec![
                ModelDescriptor {
                    model: "minimal-fast".into(),
                    display_name: Some("Minimal Fast".into()),
                    reasoning_efforts: vec!["low".into(), "high".into()],
                    is_default: Some(true),
                    detail: Some("Reference model".into()),
                    note: None,
                },
                ModelDescriptor {
                    model: "minimal-deep".into(),
                    display_name: Some("Minimal Deep".into()),
                    reasoning_efforts: vec!["medium".into(), "high".into()],
                    is_default: Some(false),
                    detail: Some("Extended reasoning demo".into()),
                    note: None,
                },
            ],
        })
    }

    fn commands(&self, _workspace: &str) -> CommandsOutput {
        CommandsOutput {
            commands: vec![CommandEntry {
                name: "echo-check".into(),
                description: Some("Verify driver connectivity and active model".into()),
                argument_hint: Some("[text]".into()),
                aliases: vec!["ec".into()],
            }],
            agents: vec![AgentEntry {
                name: "helper".into(),
                description: Some("Demo subagent entry".into()),
            }],
        }
    }

    fn on_command<W: Write>(
        &mut self,
        cmd: DaemonCommand,
        emit: &mut Emitter<'_, W>,
    ) -> io::Result<bool> {
        match cmd {
            DaemonCommand::Spawn {
                model,
                permission_mode,
                ..
            } => {
                if let Some(m) = model {
                    self.model = m;
                }
                if let Some(p) = permission_mode {
                    self.permission_mode = p;
                }
                emit.emit(&DriverEvent::Initialized {
                    session_ref: "minimal-session-1".into(),
                    model: Some(self.model.clone()),
                    permission_mode: Some(self.permission_mode.clone()),
                })?;
                Ok(true)
            }
            DaemonCommand::Prompt { text } => {
                if text.starts_with("SHOUT:") && self.permission_mode != "auto" {
                    self.pending_prompt = Some(text.clone());
                    emit.emit(&DriverEvent::ApprovalRequested {
                        harness_ref: "shout-1".into(),
                        request: json!({ "text": text }),
                        kind: "approval".into(),
                        options: vec![
                            ApprovalOption {
                                id: "allow".into(),
                                label: "Allow shout".into(),
                            },
                            ApprovalOption {
                                id: "deny".into(),
                                label: "Deny".into(),
                            },
                        ],
                        tool_name: Some("shout".into()),
                        summary: Some("Confirm shouting in uppercase".into()),
                        interrupts_turn: vec!["deny".into()],
                        session_grant: vec![],
                    })?;
                    return Ok(true);
                }
                emit.emit(&DriverEvent::ReasoningDelta {
                    text: format!("Using {}... ", self.model),
                })?;
                emit.emit(&DriverEvent::TextDelta {
                    text: format!("[{}] ", self.model),
                })?;
                emit.emit(&DriverEvent::TextDelta { text })?;
                emit.emit(&DriverEvent::ContextUsed {
                    used: 256,
                    window: Some(128_000),
                })?;
                emit.emit(&DriverEvent::TurnCompleted {
                    subtype: "success".into(),
                    coarse: "completed".into(),
                    is_error: false,
                    error_message: None,
                })?;
                Ok(true)
            }
            DaemonCommand::Answer { choice, .. } => {
                let text = self.pending_prompt.take().unwrap_or_default();
                if choice == "allow" {
                    emit.emit(&DriverEvent::Text {
                        text: text.to_uppercase(),
                    })?;
                    emit.emit(&DriverEvent::TurnCompleted {
                        subtype: "success".into(),
                        coarse: "completed".into(),
                        is_error: false,
                        error_message: None,
                    })?;
                } else {
                    emit.emit(&DriverEvent::TurnCompleted {
                        subtype: "denied".into(),
                        coarse: "interrupted".into(),
                        is_error: false,
                        error_message: None,
                    })?;
                }
                Ok(true)
            }
            DaemonCommand::Settings { model, .. } => {
                if let Some(m) = model {
                    if m == "minimal-fast" || m == "minimal-deep" {
                        self.model = m.clone();
                        emit.emit(&DriverEvent::ModelReported { model: m })?;
                    } else {
                        emit.emit(&DriverEvent::SettingsRefused {
                            message: format!("Unknown model '{m}'."),
                        })?;
                    }
                }
                Ok(true)
            }
            DaemonCommand::Interrupt => {
                emit.emit(&DriverEvent::TurnCompleted {
                    subtype: "interrupted".into(),
                    coarse: "interrupted".into(),
                    is_error: false,
                    error_message: None,
                })?;
                Ok(true)
            }
            DaemonCommand::Shutdown => {
                emit.emit(&DriverEvent::Closed)?;
                Ok(false)
            }
        }
    }
}

fn main() {
    let mut driver = MinimalDriver {
        model: "minimal-fast".into(),
        permission_mode: "ask".into(),
        pending_prompt: None,
    };
    if let Err(err) = run_stdio(&mut driver) {
        eprintln!("minimal-harness-driver failed: {err}");
        std::process::exit(1);
    }
}
