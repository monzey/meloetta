use super::{CiRun, Publisher};
use crate::{
    adapters::github::publish::GitHubHttp,
    agent::{CiStatus, redact_secrets},
};
use reqwest::{Method, Response, StatusCode, Url, header::LOCATION};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::{Instant, timeout};

const MAX_JOBS: usize = 3;
const JOBS_PER_PAGE: usize = 100;
const MAX_JOB_PAGES: usize = 5;
const MAX_LOG_BYTES: usize = 2 * 1024 * 1024;
const MAX_EXCERPT_BYTES: usize = 4096;
const MAX_EXCERPT_LINES: usize = 40;
const MAX_LABEL_BYTES: usize = 256;
const LOG_TIMEOUT: Duration = Duration::from_secs(10);
const JOB_FAILURES: [&str; 3] = ["failure", "timed_out", "cancelled"];

impl Publisher {
    pub(super) async fn ci_feedback(&self, branch: &str, number: u64, commit: &str) -> Value {
        let workflow = &self
            .review
            .as_ref()
            .expect("verified review configuration")
            .workflow;
        let run = match self.latest_ci_run(workflow, branch, number, commit).await {
            Ok(Some(run)) => run,
            Ok(None) => {
                let mut feedback = json!({"status": "pending", "run_url": null});
                if let Some(limit) = self.fork_ci_limit() {
                    feedback["detail"] = json!(limit);
                }
                return feedback;
            }
            Err(_) => return json!({"status": "unavailable", "run_url": null}),
        };
        let CiRun { id, status, .. } = run;
        let run_url = self.ci_run_url(id);
        let mut feedback = json!({"status": status, "run_url": run_url});
        if status == CiStatus::Failed {
            let (jobs_status, jobs) = self.failed_jobs(id, &run_url).await;
            feedback["jobs_status"] = json!(jobs_status);
            feedback["failed_jobs"] = json!(jobs);
            if let Some(limit) = self.fork_ci_limit() {
                feedback["detail"] = json!(limit);
            }
        }
        feedback
    }

    async fn failed_jobs(&self, run_id: u64, run_url: &str) -> (&'static str, Vec<Value>) {
        let mut selected = Vec::new();
        let mut status = "partial";
        let mut secrets: Vec<_> = [&*self.token, self.tracker_token.as_str()]
            .into_iter()
            .chain(self.fork.as_ref().map(|fork| fork.token.as_ref()))
            .chain(self.additional_log_secrets.iter().map(String::as_str))
            .filter(|secret| !secret.is_empty())
            .collect();
        secrets.sort_unstable_by_key(|secret| std::cmp::Reverse(secret.len()));

        'pages: for page in 1..=MAX_JOB_PAGES {
            let mut url = self.url(&["actions", "runs", &run_id.to_string(), "jobs"]);
            url.query_pairs_mut().extend_pairs([
                ("filter", "latest"),
                ("per_page", &JOBS_PER_PAGE.to_string()),
                ("page", &page.to_string()),
            ]);
            let data = self.api.request(Method::GET, url, None).await;
            let Some(jobs) = data.as_ref().ok().and_then(|data| data["jobs"].as_array()) else {
                status = if page == 1 { "unavailable" } else { "partial" };
                break;
            };
            for job in jobs.iter().take(JOBS_PER_PAGE) {
                let Some(rank) = failure_rank(&job["conclusion"]) else {
                    continue;
                };
                let Some(id) = job["id"].as_u64().filter(|id| *id > 0) else {
                    continue;
                };
                if selected
                    .iter()
                    .any(|(_, selected_id, _)| *selected_id == id)
                {
                    continue;
                }
                let name = job["name"]
                    .as_str()
                    .and_then(|name| clean_label(name, &secrets))
                    .unwrap_or_else(|| format!("Job {id}"));
                let step = job["steps"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|step| {
                        Some((failure_rank(&step["conclusion"])?, step["name"].as_str()?))
                    })
                    .min_by_key(|(rank, _)| *rank)
                    .and_then(|(_, name)| clean_label(name, &secrets));
                selected.push((
                    rank,
                    id,
                    json!({
                        "name": name, "step": step, "url": format!("{run_url}/job/{id}"),
                        "conclusion": JOB_FAILURES[rank],
                    }),
                ));
                selected.sort_by_key(|(rank, _, _)| *rank);
                selected.truncate(MAX_JOBS);
                if selected.len() == MAX_JOBS && selected[MAX_JOBS - 1].0 == 0 {
                    status = "available";
                    break 'pages;
                }
            }
            if jobs.len() < JOBS_PER_PAGE {
                status = "available";
                break;
            }
        }

        let mut jobs = Vec::with_capacity(selected.len());
        for (_, id, mut job) in selected {
            let url = self.url(&["actions", "jobs", &id.to_string(), "logs"]);
            job["log"] = self
                .api
                .job_log(url)
                .await
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .and_then(|text| log_excerpt(&text, &secrets))
                .unwrap_or_else(|| json!({"status": "unavailable"}));
            jobs.push(job);
        }
        (status, jobs)
    }
}

fn failure_rank(conclusion: &Value) -> Option<usize> {
    let conclusion = conclusion.as_str()?;
    JOB_FAILURES
        .iter()
        .position(|&failure| conclusion == failure)
}

impl GitHubHttp {
    pub(in crate::adapters::github::publish) async fn download_job_log(
        &self,
        url: Url,
    ) -> Option<Vec<u8>> {
        timeout(LOG_TIMEOUT, async {
            let mut response = {
                let mut limit = self.limit.lock().await;
                if limit.until.is_some_and(|until| until > Instant::now()) {
                    return None;
                }
                let response = self
                    .authenticated(Method::GET, url.clone())
                    .send()
                    .await
                    .ok()?;
                limit.observe(response.status(), response.headers(), None);
                response
            };
            if response.status() == StatusCode::FOUND {
                let location = response.headers().get(LOCATION)?.to_str().ok()?;
                let signed = signed_log_url(&url, location)?;
                // HTTP redirects are disabled on this client. Only the API request above is authenticated.
                response = self.client.get(signed).send().await.ok()?;
            }
            read_log_body(response).await
        })
        .await
        .ok()
        .flatten()
    }
}

fn signed_log_url(api: &Url, location: &str) -> Option<Url> {
    let url = Url::parse(location).ok()?;
    let loopback = |url: &Url| {
        url.scheme() == "http"
            && url
                .host_str()
                .map(|host| host.trim_matches(['[', ']']))
                .and_then(|host| host.parse::<std::net::IpAddr>().ok())
                .is_some_and(|ip| ip.is_loopback())
    };
    (url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && (url.scheme() == "https" || loopback(api) && loopback(&url)))
    .then_some(url)
}

async fn read_log_body(mut response: Response) -> Option<Vec<u8>> {
    if response.status() != StatusCode::OK
        || response
            .content_length()
            .is_some_and(|size| size > MAX_LOG_BYTES as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX_LOG_BYTES - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    // GitHub serves job logs as text. Reject archives and other binary responses.
    (!bytes.contains(&0)
        && ![b"PK\x03\x04", b"PK\x05\x06", b"PK\x07\x08"]
            .iter()
            .any(|magic| bytes.starts_with(*magic)))
    .then_some(bytes)
}

fn clean_label(text: &str, secrets: &[&str]) -> Option<String> {
    let clean = clean_text(text, secrets);
    let trimmed = clean.trim();
    (!trimmed.is_empty())
        .then(|| trimmed[..trimmed.floor_char_boundary(MAX_LABEL_BYTES)].to_owned())
}

fn log_excerpt(raw: &str, secrets: &[&str]) -> Option<Value> {
    let clean = clean_text(raw, secrets);
    let text = clean.trim_end();
    if text.is_empty() {
        return None;
    }
    let byte_start = text.ceil_char_boundary(text.len().saturating_sub(MAX_EXCERPT_BYTES));
    let line_start = text
        .rmatch_indices('\n')
        .nth(MAX_EXCERPT_LINES - 1)
        .map_or(0, |(position, _)| position + 1);
    let start = byte_start.max(line_start);
    Some(json!({"status": "available", "excerpt": &text[start..], "truncated": start > 0}))
}

fn clean_text(raw: &str, secrets: &[&str]) -> String {
    fn redact_configured(mut text: String, secrets: &[&str]) -> String {
        for secret in secrets {
            if text.contains(secret) {
                text = text.replace(secret, "[REDACTED]");
            }
        }
        text
    }
    // Match exact values before dropping controls and again after joining text split by formatting.
    let redacted = redact_configured(raw.to_owned(), secrets);
    let cleaned = strip_terminal_sequences(&redacted);
    redact_secrets(&redact_configured(cleaned, secrets))
}

fn strip_terminal_sequences(raw: &str) -> String {
    let mut chars = raw.chars().peekable();
    let mut clean = String::with_capacity(raw.len());
    while let Some(ch) = chars.next() {
        let escape = match ch {
            '\x1b' => match chars.next_if(|next| (' '..='~').contains(next)) {
                Some(escape) => escape,
                None => continue,
            },
            '\u{9b}' => '[',
            '\u{9d}' => ']',
            '\u{90}' | '\u{98}' | '\u{9e}' | '\u{9f}' => 'P',
            '\n' | '\t' => {
                clean.push(ch);
                continue;
            }
            ch => {
                if !ch.is_control() {
                    clean.push(ch);
                }
                continue;
            }
        };
        match escape {
            '[' => {
                while chars.next_if(|ch| (' '..='?').contains(ch)).is_some() {}
                chars.next_if(|ch| ('@'..='~').contains(ch));
            }
            ']' | 'P' | 'X' | '^' | '_' => {
                while let Some(ch) = chars.next() {
                    if ch == '\u{9c}'
                        || (escape == ']' && ch == '\x07')
                        || (ch == '\x1b' && chars.next_if_eq(&'\\').is_some())
                    {
                        break;
                    }
                }
            }
            ' '..='/' => {
                while chars.next_if(|ch| (' '..='/').contains(ch)).is_some() {}
                chars.next_if(|ch| ('0'..='~').contains(ch));
            }
            _ => {}
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpts_keep_the_last_lines_and_bound_utf8_after_redaction() {
        let lines = (1..=42).map(|line| format!("{line}\n")).collect::<String>();
        let log = log_excerpt(&lines, &[]).unwrap();
        let excerpt = log["excerpt"].as_str().unwrap();
        assert_eq!(excerpt.lines().count(), 40);
        assert!(excerpt.starts_with("3\n"));
        assert!(excerpt.ends_with("\n42"));
        assert_eq!(log["truncated"], true);

        let long = format!("{}abc-opaque-secret", "🦀".repeat(2000));
        let log = log_excerpt(&long, &["opaque-secret"]).unwrap();
        let excerpt = log["excerpt"].as_str().unwrap();
        assert!(excerpt.len() <= MAX_EXCERPT_BYTES);
        assert!(excerpt.len() > MAX_EXCERPT_BYTES - 4);
        assert!(excerpt.ends_with("abc-[REDACTED]"));
        assert!(!excerpt.contains("opaque-secret"));
    }

    #[test]
    fn log_and_labels_strip_csi_osc_and_mask_configured_values() {
        let text = "bad \x1b[31mopaque-\x1b[0msecret\r\n\x1b]8;;https://elsewhere.test/\x1b\\details\x1b]8;;\x07";
        let log = log_excerpt(text, &["opaque-secret"]).unwrap();
        assert_eq!(log["excerpt"], "bad [REDACTED]\ndetails");
        assert_eq!(log["truncated"], false);
        assert_eq!(
            clean_label("\u{9b}31mopaque-secret\x1b[0m", &["opaque-secret"]).as_deref(),
            Some("[REDACTED]")
        );
    }

    #[test]
    fn signed_log_urls_require_https_without_embedded_credentials() {
        let api = Url::parse("https://api.github.com/").unwrap();
        assert!(signed_log_url(&api, "https://storage.example/log?sig=temporary").is_some());
        for url in [
            "/relative",
            "http://127.0.0.1/log",
            "file:///etc/hosts",
            "https://user@storage.example/log",
            "https://user:pass@storage.example/log",
        ] {
            assert!(signed_log_url(&api, url).is_none());
        }
    }
}
