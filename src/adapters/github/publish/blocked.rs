use super::{Publisher, review::matching_label, ticket_issue_id, ticket_number};
use crate::{
    agent::{BlockedReport, SecretRedactor},
    tracker::{Ticket, normalized},
    workflow::AgentKind,
};
use reqwest::Method;
use serde_json::json;

const MAX_COMMENT_PAGES: u64 = 50;

impl Publisher {
    pub async fn report_blocked(
        &self,
        ticket: &Ticket,
        report: &BlockedReport,
    ) -> Result<(), String> {
        let Some(blocked) = self.blocked.as_ref().filter(|blocked| blocked.is_active()) else {
            return Ok(());
        };
        let issue = ticket_number(ticket)?.to_string();
        let data = self
            .api
            .request(Method::GET, self.tracker_url(&["issues", &issue]), None)
            .await
            .map_err(|error| format!("read_issue: {error}"))?;
        let expected_id = ticket_issue_id(ticket);
        if data["number"]
            .as_u64()
            .map(|number| number.to_string())
            .as_deref()
            != Some(issue.as_str())
            || data["id"].as_u64().map(|id| id.to_string()).as_deref() != Some(expected_id.as_str())
            || !data["pull_request"].is_null()
        {
            return Err("read_issue: expected the target GitHub issue".into());
        }
        if data["state"] != "open" {
            return Ok(());
        }

        if let Some(label) = blocked.label.as_deref() {
            let target = normalized(label);
            let existing = matching_label(&data["labels"], &target)
                .map_err(|error| format!("add_label: {error}"))?;
            if existing.is_none() {
                let labels = self
                    .api
                    .request(
                        Method::POST,
                        self.tracker_url(&["issues", &issue, "labels"]),
                        Some(json!({"labels": [label]})),
                    )
                    .await
                    .map_err(|error| format!("add_label: {error}"))?;
                if matching_label(&labels, &target)
                    .map_err(|error| format!("add_label: {error}"))?
                    .is_none()
                {
                    return Err("add_label: blocked label is absent from response".into());
                }
            }
        }

        if let Some(status) = blocked.status.as_deref() {
            self.update_project_item_status(ticket, status, false)
                .await
                .map_err(|error| format!("update_status: {error}"))?;
        }

        if blocked.comment {
            let marker = blocked_marker(&report.reason);
            if !self.has_blocked_comment(&issue, &marker).await? {
                let secrets = SecretRedactor::new(
                    [self.token.to_string(), self.tracker_token.clone()]
                        .into_iter()
                        .chain(self.fork.as_ref().map(|fork| fork.token.to_string()))
                        .chain(self.additional_log_secrets.iter().cloned()),
                );
                let body = format_blocked_comment(report, &marker, &secrets);
                let created = self
                    .api
                    .request(
                        Method::POST,
                        self.tracker_url(&["issues", &issue, "comments"]),
                        Some(json!({"body": body})),
                    )
                    .await
                    .map_err(|error| format!("add_comment: {error}"))?;
                if created["id"].as_u64().is_none() {
                    return Err("add_comment: invalid GitHub comment response".into());
                }
            }
        }

        Ok(())
    }

    async fn has_blocked_comment(&self, issue: &str, marker: &str) -> Result<bool, String> {
        for page in 1..=MAX_COMMENT_PAGES {
            let mut url = self.tracker_url(&["issues", issue, "comments"]);
            url.query_pairs_mut()
                .extend_pairs([("per_page", "100"), ("page", &page.to_string())]);
            let data = self
                .api
                .request(Method::GET, url, None)
                .await
                .map_err(|error| format!("read_comments: {error}"))?;
            let comments = data
                .as_array()
                .ok_or("read_comments: invalid GitHub comments response")?;
            if comments.iter().any(|comment| {
                comment["body"]
                    .as_str()
                    .is_some_and(|body| body.contains(marker))
            }) {
                return Ok(true);
            }
            if comments.len() < 100 {
                break;
            }
        }
        Ok(false)
    }
}

fn sanitize_reason_code(reason: &str) -> String {
    let cleaned = reason
        .trim()
        .replace("-->", "")
        .replace("<!--", "")
        .chars()
        .map(|ch| {
            if ch.is_control() || ch.is_whitespace() || ch == '`' {
                '_'
            } else {
                ch
            }
        })
        .collect::<String>();
    if cleaned.is_empty() {
        "unknown".into()
    } else {
        cleaned
    }
}

fn blocked_marker(reason: &str) -> String {
    format!(
        "<!-- meloetta:blocked reason={} -->",
        sanitize_reason_code(reason)
    )
}

fn readable_reason(code: &str) -> String {
    match code {
        "agent_turn_failed" => "Le tour Codex a échoué".into(),
        "agent_command_unavailable" => "Commande Codex indisponible".into(),
        "agent_encoding_error" => "Erreur d’encodage Codex".into(),
        "agent_request_rejected" => "Requête refusée par Codex".into(),
        "agent_thread_missing" => "Fil Codex introuvable".into(),
        "agent_turn_missing" => "Tour Codex introuvable".into(),
        "invalid_agent_frame" => "Trame Codex invalide".into(),
        "invalid_agent_json" => "Sortie JSON Codex invalide".into(),
        "invalid_session_directory" => "Répertoire de session invalide".into(),
        "invalid_session_git_directory" => "Répertoire Git de session invalide".into(),
        "antigravity_executable_unavailable" => "Exécutable Antigravity indisponible".into(),
        "antigravity_authentication_required" => "Authentification Antigravity requise".into(),
        "antigravity_permission_denied" => "Action refusée par Antigravity".into(),
        "antigravity_waiting_for_input" => "Antigravity attend une intervention".into(),
        "antigravity_invalid_frame" => "Trame Antigravity invalide".into(),
        "antigravity_invalid_json" => "Sortie JSON Antigravity invalide".into(),
        "antigravity_publication_channel_unavailable" => {
            "Canal de publication Antigravity indisponible".into()
        }
        "grok_executable_unavailable" => "Exécutable Grok indisponible".into(),
        "grok_authentication_required" => "Authentification Grok requise".into(),
        "grok_permission_denied" => "Action refusée par Grok".into(),
        "grok_invalid_frame" => "Trame Grok invalide".into(),
        "grok_invalid_json" => "Sortie JSON Grok invalide".into(),
        "grok_prompt_file_unavailable" => "Fichier temporaire de prompt Grok indisponible".into(),
        "grok_publication_channel_unavailable" => "Canal de publication Grok indisponible".into(),
        "claude_executable_unavailable" => "Exécutable Claude indisponible".into(),
        "claude_authentication_required" => "Authentification Claude requise".into(),
        "claude_permission_denied" => "Action refusée par Claude".into(),
        "claude_turn_timeout" => "Délai de la tentative Claude dépassé".into(),
        "claude_missing_result" => "Résultat Claude manquant".into(),
        "claude_result_failed" => "Échec signalé par Claude".into(),
        "claude_exit_failed" => "Le processus Claude a échoué".into(),
        "claude_read_failed" => "Lecture du flux Claude impossible".into(),
        "claude_wait_failed" => "Attente du processus Claude impossible".into(),
        "claude_invalid_json" => "Sortie JSON Claude invalide".into(),
        "claude_invalid_frame" => "Trame Claude invalide".into(),
        "claude_prompt_write_failed" => "Transmission du prompt à Claude impossible".into(),
        "claude_publication_channel_unavailable" => {
            "Canal de publication Claude indisponible".into()
        }
        "claude_publication_pending" => "Publication Claude en attente".into(),
        "workspace_preparation_failed" => "Préparation de la copie de travail impossible".into(),
        "workspace_handoff_failed" => "Enregistrement de la remise locale impossible".into(),
        "prompt_render_failed" => "Construction du prompt impossible".into(),
        "publication_agent_unavailable" => "Aucun agent configuré ne peut publier".into(),
        "review_pull_blocked" => "PR indisponible pour la revue".into(),
        "max_failures_reached" => "Plafond d’échecs consécutifs atteint".into(),
        other => sanitize_reason_code(other).replace('_', " "),
    }
}

fn format_blocked_comment(
    report: &BlockedReport,
    marker: &str,
    secrets: &SecretRedactor,
) -> String {
    let agent = match report.agent_kind {
        Some(AgentKind::Codex) => "Codex (`codex`)",
        Some(AgentKind::Antigravity) => "Antigravity (`antigravity`)",
        Some(AgentKind::Grok) => "Grok (`grok`)",
        Some(AgentKind::Claude) => "Claude (`claude`)",
        Some(AgentKind::Unknown) | None => "Meloetta (orchestrateur)",
    };
    let readable = readable_reason(&report.reason);
    let code = sanitize_reason_code(&report.reason);
    let mut body = format!(
        "{marker}\nMeloetta a interrompu le traitement automatique de ce ticket (échec définitif).\n\n- **Agent** : {agent}\n- **Motif** : {readable} (`{code}`)"
    );
    if let Some(excerpt) = report
        .excerpt
        .as_deref()
        .and_then(|text| secrets.excerpt(text))
    {
        body.push_str("\n\nExtrait :\n> ");
        body.push_str(excerpt.as_str());
    }
    body
}
