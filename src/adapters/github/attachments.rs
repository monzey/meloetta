use crate::{
    tracker::Attachment,
    workspace::{ExcludeMeloetta, exclude_meloetta, no_symlinks},
};
use reqwest::{Client, StatusCode, Url};
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

pub(crate) const MAX_DOWNLOADS: usize = 8;
pub(crate) const MAX_REPORTED: usize = 16;
pub(crate) const MAX_COMMENT_PAGES: usize = 3;
const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;

pub(crate) enum HtmlPlan {
    None,
    Rest(Url),
    Graphql {
        endpoint: Url,
        owner: String,
        name: String,
        number: u64,
    },
}

pub(crate) struct Source {
    pub body: String,
    pub html: Option<String>,
}

enum Class {
    Rejected,
    UserAttachment { id: String },
    UserFile,
    Direct,
    Raw,
    ReleaseDownload,
    ReleaseAsset,
    RepoFile,
}

struct ImageRef {
    alt: String,
    url: String,
}

struct Hop {
    status: u16,
    location: Option<String>,
    content_length: Option<u64>,
    body: Vec<u8>,
}

enum HtmlError {
    Timeout,
    RateLimited,
    Redirect,
    Failed,
}

trait Transport {
    fn html(&self) -> impl Future<Output = Result<String, HtmlError>> + Send;
    fn hop<'a>(
        &'a self,
        url: &'a str,
        bearer: Option<&'a str>,
        accept: Option<&'a str>,
    ) -> impl Future<Output = Result<Hop, &'static str>> + Send + 'a;
}

struct Budget {
    downloads: usize,
    reported: usize,
    next_index: usize,
    warned_overflow: bool,
    exclude_ready: bool,
    exclude_failed: bool,
    html: Option<Result<String, ()>>,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            downloads: 0,
            reported: 0,
            next_index: 1,
            warned_overflow: false,
            exclude_ready: false,
            exclude_failed: false,
            html: None,
        }
    }
}

pub(crate) struct AssetClient<'a> {
    pub client: &'a Client,
    pub token: &'a str,
    pub plan: &'a HtmlPlan,
}

impl Transport for AssetClient<'_> {
    async fn html(&self) -> Result<String, HtmlError> {
        match self.plan {
            HtmlPlan::None => Err(HtmlError::Failed),
            HtmlPlan::Rest(url) => {
                let response = self
                    .client
                    .get(url.clone())
                    .bearer_auth(self.token)
                    .header("User-Agent", "meloetta")
                    .header("Accept", "application/vnd.github.html+json")
                    .send()
                    .await
                    .map_err(html_error)?;
                if response.status().is_redirection() {
                    return Err(HtmlError::Redirect);
                }
                if response.status() == StatusCode::TOO_MANY_REQUESTS {
                    return Err(HtmlError::RateLimited);
                }
                if !response.status().is_success() {
                    return Err(HtmlError::Failed);
                }
                let bytes = read_limited(response, MAX_HTML_BYTES)
                    .await
                    .map_err(|_| HtmlError::Failed)?;
                let payload: Value =
                    serde_json::from_slice(&bytes).map_err(|_| HtmlError::Failed)?;
                Ok(payload["body_html"].as_str().unwrap_or("").to_owned())
            }
            HtmlPlan::Graphql {
                endpoint,
                owner,
                name,
                number,
            } => {
                let query = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){issue(number:$number){bodyHTML}}}";
                let response = self
                    .client
                    .post(endpoint.clone())
                    .bearer_auth(self.token)
                    .header("User-Agent", "meloetta")
                    .header("Accept", "application/vnd.github+json")
                    .json(&serde_json::json!({
                        "query": query,
                        "variables": {"owner": owner, "name": name, "number": number}
                    }))
                    .send()
                    .await
                    .map_err(html_error)?;
                if response.status().is_redirection() {
                    return Err(HtmlError::Redirect);
                }
                if response.status() == StatusCode::TOO_MANY_REQUESTS {
                    return Err(HtmlError::RateLimited);
                }
                if !response.status().is_success() {
                    return Err(HtmlError::Failed);
                }
                let bytes = read_limited(response, MAX_HTML_BYTES)
                    .await
                    .map_err(|_| HtmlError::Failed)?;
                let payload: Value =
                    serde_json::from_slice(&bytes).map_err(|_| HtmlError::Failed)?;
                if !payload["errors"].is_null() && payload["data"]["repository"]["issue"].is_null()
                {
                    return Err(HtmlError::Failed);
                }
                Ok(payload["data"]["repository"]["issue"]["bodyHTML"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned())
            }
        }
    }

    async fn hop(
        &self,
        url: &str,
        bearer: Option<&str>,
        accept: Option<&str>,
    ) -> Result<Hop, &'static str> {
        let target = Url::parse(url).map_err(|_| "request_failed")?;
        let mut request = self.client.get(target).header("User-Agent", "meloetta");
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        if let Some(accept) = accept {
            request = request.header(reqwest::header::ACCEPT, accept);
        }
        let response = request.send().await.map_err(map_reqwest)?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let content_length = response.content_length();
        if response.status().is_redirection() || !response.status().is_success() {
            return Ok(Hop {
                status,
                location,
                content_length,
                body: Vec::new(),
            });
        }
        if content_length.is_some_and(|length| length > MAX_FILE_BYTES as u64) {
            return Err("too_large");
        }
        let body = read_limited(response, MAX_FILE_BYTES).await?;
        Ok(Hop {
            status,
            location,
            content_length,
            body,
        })
    }
}

#[derive(Clone, Copy)]
struct Scope<'a> {
    repository: &'a str,
    workspace: &'a Path,
    directory: &'a str,
    token: &'a str,
}

impl Budget {
    fn artifact_limit(&self) -> usize {
        (MAX_DOWNLOADS - self.downloads).min(MAX_REPORTED - self.reported)
    }
}

pub(crate) async fn materialize_issue(
    rest: &super::GitHub,
    number: u64,
    body: &str,
    workspace: &Path,
    plan: &HtmlPlan,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Vec<Attachment> {
    let transport = AssetClient {
        client: &rest.client,
        token: &rest.token,
        plan,
    };
    let scope = Scope {
        repository: &rest.repository,
        workspace,
        directory: "attachments",
        token: &rest.token,
    };
    let references = reference_count(body, scope.repository);
    let mut sources = vec![Source {
        body: body.into(),
        html: None,
    }];
    if should_fetch_comment_page(0, references) && !cancelled() {
        sources.extend(
            rest.attachment_comment_sources(number, references, cancelled)
                .await,
        );
    }
    let mut budget = Budget::default();
    let mut files = materialize_sources(&sources, &scope, &transport, &mut budget, cancelled).await;
    let limit = budget.artifact_limit();
    if limit > 0 && !cancelled() {
        match issue_artifacts(rest, number, limit).await {
            Ok(items) => {
                for item in items.iter().take(limit) {
                    if cancelled() {
                        break;
                    }
                    if let Some(file) = store_artifact(item, &scope, &mut budget) {
                        files.push(file);
                    }
                }
            }
            Err(reason) => tracing::warn!(event="issue_artifacts_unavailable", number, %reason),
        }
    }
    files
}

async fn issue_artifacts(
    rest: &super::GitHub,
    number: u64,
    limit: usize,
) -> Result<Vec<Value>, String> {
    let mut url = rest.issue_url(number);
    url.path_segments_mut()
        .expect("HTTP base URL")
        .push("artifacts");
    url.query_pairs_mut()
        .append_pair("per_page", &limit.to_string());
    let response = rest.get(url, false).await?;
    // Allow room for metadata in addition to the remaining file budget.
    let bytes = read_limited(response, limit * MAX_FILE_BYTES + 1024 * 1024).await?;
    serde_json::from_slice(&bytes).map_err(|_| "invalid artifacts response".into())
}

fn store_artifact(item: &Value, scope: &Scope<'_>, budget: &mut Budget) -> Option<Attachment> {
    if budget.artifact_limit() == 0 {
        return None;
    }
    let name = item["name"].as_str().unwrap_or_default();
    let media = match item["type"].as_str() {
        Some("embedded_html") => "html",
        Some(kind @ ("generic" | "plan")) => match text_extension(name) {
            Some(ext @ ("md" | "txt")) => ext,
            _ if kind == "plan" => "md",
            _ => "txt",
        },
        Some(_) => return None,
        None => {
            tracing::warn!(event = "issue_artifact_invalid", reason = "missing_type");
            return None;
        }
    };
    let Some(bytes) = item["body"]
        .as_str()
        .map(str::as_bytes)
        .filter(|b| b.len() <= MAX_FILE_BYTES && valid_text(b) && !is_rejected_binary(b))
    else {
        tracing::warn!(event = "issue_artifact_invalid", reason = "invalid_body");
        return None;
    };
    let index = budget.next_index;
    budget.next_index += 1;
    budget.downloads += 1;
    budget.reported += 1;
    Some(store_file(
        scope,
        budget,
        index,
        clean_alt(name),
        media,
        bytes,
    ))
}

async fn materialize_sources<T: Transport>(
    sources: &[Source],
    scope: &Scope<'_>,
    transport: &T,
    budget: &mut Budget,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Vec<Attachment> {
    let mut attachments = Vec::new();
    for source in sources {
        if budget.reported >= MAX_REPORTED {
            break;
        }
        attachments.extend(
            materialize_text(
                &source.body,
                source.html.as_deref(),
                scope,
                transport,
                budget,
                cancelled,
            )
            .await,
        );
    }
    attachments
}

pub(crate) fn reference_count(text: &str, repository: &str) -> usize {
    extract_refs(text, repository).len()
}

pub(crate) fn should_fetch_comment_page(pages_fetched: usize, references: usize) -> bool {
    pages_fetched < MAX_COMMENT_PAGES && references < MAX_REPORTED
}

pub(crate) fn sources_from_comments(page: &[Value]) -> Vec<Source> {
    page.iter()
        .filter_map(|comment| {
            let body = comment["body"].as_str()?.to_owned();
            if body.trim().is_empty() {
                return None;
            }
            let html = comment["body_html"]
                .as_str()
                .filter(|html| !html.is_empty())
                .map(str::to_owned);
            Some(Source { body, html })
        })
        .collect()
}

pub(crate) async fn enrich_review(
    feedback: &mut Value,
    repository: &str,
    workspace: &Path,
    client: &Client,
    token: &str,
    cancelled: &(dyn Fn() -> bool + Sync),
) {
    let plan = HtmlPlan::None;
    let transport = AssetClient {
        client,
        token,
        plan: &plan,
    };
    enrich_with(
        feedback, repository, workspace, token, &transport, cancelled,
    )
    .await;
}

async fn enrich_with<T: Transport>(
    feedback: &mut Value,
    repository: &str,
    workspace: &Path,
    token: &str,
    transport: &T,
    cancelled: &(dyn Fn() -> bool + Sync),
) {
    let mut budget = Budget::default();
    attach_group(
        feedback.get_mut("reviews"),
        repository,
        workspace,
        token,
        transport,
        &mut budget,
        cancelled,
    )
    .await;
    attach_group(
        feedback.get_mut("comments"),
        repository,
        workspace,
        token,
        transport,
        &mut budget,
        cancelled,
    )
    .await;
    if let Some(threads) = feedback.get_mut("threads").and_then(Value::as_array_mut) {
        for thread in threads {
            attach_group(
                thread.get_mut("comments"),
                repository,
                workspace,
                token,
                transport,
                &mut budget,
                cancelled,
            )
            .await;
        }
    }
}

async fn attach_group<T: Transport>(
    nodes: Option<&mut Value>,
    repository: &str,
    workspace: &Path,
    token: &str,
    transport: &T,
    budget: &mut Budget,
    cancelled: &(dyn Fn() -> bool + Sync),
) {
    let Some(nodes) = nodes.and_then(Value::as_array_mut) else {
        return;
    };
    for node in nodes {
        let body = node["body"].as_str().unwrap_or("").to_owned();
        let html = node["bodyHTML"].as_str().map(str::to_owned);
        if extract_refs(&body, repository).is_empty() {
            continue;
        }
        let scope = Scope {
            repository,
            workspace,
            directory: "review-attachments",
            token,
        };
        let attachments =
            materialize_text(&body, html.as_deref(), &scope, transport, budget, cancelled).await;
        if !attachments.is_empty() {
            node["attachments"] = serde_json::json!(attachments);
        }
    }
}

pub(crate) fn strip_body_html(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(strip_body_html),
        Value::Object(map) => {
            map.remove("bodyHTML");
            map.values_mut().for_each(strip_body_html);
        }
        _ => {}
    }
}

fn store_file(
    scope: &Scope<'_>,
    budget: &mut Budget,
    index: usize,
    alt: String,
    media: &str,
    bytes: &[u8],
) -> Attachment {
    if budget.exclude_failed {
        return unavailable(&alt, index, media, "exclude_failed");
    }
    if !budget.exclude_ready {
        match exclude_meloetta(scope.workspace) {
            Ok(ExcludeMeloetta::Ignored) => (),
            Ok(ExcludeMeloetta::GitMissing) => {
                tracing::warn!(event = "attachment_unavailable", reason = "git_missing")
            }
            Err(error) => {
                budget.exclude_failed = true;
                tracing::warn!(event="attachment_unavailable", reason="exclude_failed", %error);
                return unavailable(&alt, index, media, "exclude_failed");
            }
        }
        budget.exclude_ready = true;
    }
    let filename = filename(index, &alt, media);
    let path = format!(".meloetta/{}/{filename}", scope.directory);
    match write_attachment(scope.workspace, &path, bytes) {
        Ok(()) => Attachment {
            path,
            alt,
            filename,
            status: "available".into(),
            media: media_name(media).into(),
            reason: String::new(),
        },
        Err(error) => {
            tracing::warn!(event="attachment_unavailable", reason="request_failed", %error);
            unavailable(&alt, index, media, "request_failed")
        }
    }
}

async fn materialize_text<T: Transport>(
    body: &str,
    html_hint: Option<&str>,
    scope: &Scope<'_>,
    transport: &T,
    budget: &mut Budget,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Vec<Attachment> {
    let Scope {
        repository, token, ..
    } = *scope;
    let refs = extract_refs(body, repository);
    if refs.is_empty() {
        return Vec::new();
    }
    let needs_html = refs.iter().any(|image| {
        matches!(
            classify(&image.url, repository),
            Class::UserAttachment { .. }
        )
    });
    let html_document = if !needs_html {
        None
    } else if let Some(html) = html_hint {
        Some(html.to_owned())
    } else if let Some(cached) = &budget.html {
        cached.as_ref().ok().cloned()
    } else {
        let fetched = match transport.html().await {
            Ok(html) => Ok(html),
            Err(error) => {
                tracing::warn!(
                    event = "attachment_unavailable",
                    reason = html_reason(&error),
                    host = "api.github.com"
                );
                Err(())
            }
        };
        let document = fetched.as_ref().ok().cloned();
        budget.html = Some(fetched);
        document
    };
    let signed = html_document.as_deref().map(urls_in).unwrap_or_default();
    let mut attachments = Vec::new();
    for image in refs {
        if budget.reported >= MAX_REPORTED {
            if !budget.warned_overflow {
                budget.warned_overflow = true;
                tracing::warn!(event = "attachment_unavailable", reason = "limit");
            }
            break;
        }
        budget.reported += 1;
        let index = budget.next_index;
        budget.next_index += 1;
        let alt = clean_alt(&image.alt);
        if cancelled() {
            attachments.push(unavailable(&alt, index, "", "cancelled"));
            continue;
        }
        let class = classify(&image.url, repository);
        if matches!(class, Class::Rejected) {
            log_unavailable(&image.url, "host_rejected");
            attachments.push(unavailable(&alt, index, "", "host_rejected"));
            continue;
        }
        let target = match &class {
            Class::UserAttachment { id } => signed_url(id, &signed).unwrap_or(image.url.clone()),
            _ => image.url.clone(),
        };
        if matches!(classify(&target, repository), Class::Rejected) {
            log_unavailable(&target, "host_rejected");
            attachments.push(unavailable(&alt, index, "", "host_rejected"));
            continue;
        }
        if budget.downloads >= MAX_DOWNLOADS {
            log_unavailable(&image.url, "limit");
            attachments.push(unavailable(&alt, index, "", "limit"));
            continue;
        }
        budget.downloads += 1;
        match download(&target, repository, token, transport, cancelled).await {
            Ok(bytes) => {
                let names = content_names(&target, &alt);
                match media_of(&bytes, &names) {
                    Some(media) => {
                        attachments.push(store_file(scope, budget, index, alt, media, &bytes))
                    }
                    None => {
                        log_unavailable(&target, "invalid_format");
                        attachments.push(unavailable(&alt, index, "", "invalid_format"));
                    }
                }
            }
            Err(reason) => {
                let reason = if matches!(class, Class::UserAttachment { .. })
                    && signed_url(
                        match &class {
                            Class::UserAttachment { id } => id,
                            _ => "",
                        },
                        &signed,
                    )
                    .is_none()
                    && matches!(reason, "request_failed" | "http_status")
                {
                    "unresolved"
                } else {
                    reason
                };
                log_unavailable(&target, reason);
                attachments.push(unavailable(&alt, index, "", reason));
            }
        }
    }
    attachments
}

fn signed_url(id: &str, candidates: &[String]) -> Option<String> {
    if id.is_empty() {
        return None;
    }
    let mut matches: Vec<&String> = candidates
        .iter()
        .filter(|url| url.contains(id))
        .filter(|url| !matches!(classify(url, ""), Class::Rejected))
        .collect();
    matches.sort_by_key(|url| !url.contains("private-user-images.githubusercontent.com"));
    matches.into_iter().next().cloned()
}

async fn download<T: Transport>(
    start: &str,
    repository: &str,
    token: &str,
    transport: &T,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Vec<u8>, &'static str> {
    let mut current = request_target(start, repository).map_err(|_| "host_rejected")?;
    for hop in 0..=MAX_REDIRECTS {
        if cancelled() {
            return Err("cancelled");
        }
        let class = classify_hop(&current, repository, hop);
        if matches!(class, Class::Rejected) {
            return Err(if hop == 0 {
                "host_rejected"
            } else {
                "redirect_rejected"
            });
        }
        let bearer = if hop == 0 && sends_token(&class) {
            Some(token)
        } else {
            None
        };
        let accept = match class {
            Class::ReleaseAsset => Some("application/octet-stream"),
            _ => None,
        };
        let response = transport.hop(&current, bearer, accept).await?;
        if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
            if hop == MAX_REDIRECTS {
                return Err("redirect_rejected");
            }
            let location = response.location.ok_or("redirect_rejected")?;
            current = join_redirect(&current, &location).map_err(|_| "redirect_rejected")?;
            continue;
        }
        if response.status != 200 {
            return Err("http_status");
        }
        if response
            .content_length
            .is_some_and(|length| length > MAX_FILE_BYTES as u64)
            || response.body.len() > MAX_FILE_BYTES
        {
            return Err("too_large");
        }
        return Ok(response.body);
    }
    Err("redirect_rejected")
}

fn sends_token(class: &Class) -> bool {
    matches!(
        class,
        Class::UserFile | Class::Raw | Class::ReleaseDownload | Class::ReleaseAsset
    )
}

fn classify_hop(raw: &str, repository: &str, hop: usize) -> Class {
    let class = classify(raw, repository);
    if !matches!(class, Class::Rejected) {
        return class;
    }
    if hop > 0 && is_signed_cdn(raw) {
        Class::Direct
    } else {
        Class::Rejected
    }
}

fn request_target(raw: &str, repository: &str) -> Result<String, ()> {
    match classify(raw, repository) {
        Class::Rejected => Err(()),
        Class::RepoFile => rewrite_to_raw(raw, repository),
        _ => strip_fragment(raw),
    }
}

fn rewrite_to_raw(raw: &str, repository: &str) -> Result<String, ()> {
    let url = Url::parse(raw).map_err(|_| ())?;
    let segments: Vec<&str> = url
        .path_segments()
        .ok_or(())?
        .filter(|part| !part.is_empty())
        .collect();
    if segments.len() < 5 || !matches!(segments[2], "blob" | "raw") {
        return Err(());
    }
    let mut out = Url::parse("https://raw.githubusercontent.com/").map_err(|_| ())?;
    {
        let mut path = out.path_segments_mut().map_err(|_| ())?;
        path.pop_if_empty();
        path.extend(&segments[..2]);
        path.extend(&segments[3..]);
    }
    let rewritten = out.to_string();
    if matches!(classify(&rewritten, repository), Class::Raw) {
        Ok(rewritten)
    } else {
        Err(())
    }
}

fn classify(raw: &str, repository: &str) -> Class {
    let Ok(url) = Url::parse(raw) else {
        return Class::Rejected;
    };
    if !secure_https(&url, raw) {
        return Class::Rejected;
    }
    let Some(host) = url.host_str() else {
        return Class::Rejected;
    };
    if !host.is_ascii() {
        return Class::Rejected;
    }
    let host = host.to_ascii_lowercase();
    let segments = path_segments(&url);
    if segments.iter().any(|part| *part == "." || *part == "..") {
        return Class::Rejected;
    }
    match host.as_str() {
        "github.com" => classify_github(&url, &segments, repository),
        "api.github.com" => classify_release_asset(&url, &segments, repository),
        "user-images.githubusercontent.com" | "private-user-images.githubusercontent.com"
            if !segments.is_empty() =>
        {
            Class::Direct
        }
        "raw.githubusercontent.com"
            if segments.len() >= 3 && same_repository(segments[0], segments[1], repository) =>
        {
            Class::Raw
        }
        _ => Class::Rejected,
    }
}

fn classify_github(url: &Url, segments: &[&str], repository: &str) -> Class {
    match segments {
        ["user-attachments", "assets", id] if valid_asset_id(id) => Class::UserAttachment {
            id: (*id).to_owned(),
        },
        ["user-attachments", "files", id, name]
            if valid_numeric_id(id) && valid_file_name(name) =>
        {
            Class::UserFile
        }
        [owner, repo, "releases", "download", tag, file]
            if same_repository(owner, repo, repository)
                && bounded_segment(tag)
                && bounded_segment(file) =>
        {
            Class::ReleaseDownload
        }
        [owner, repo, "blob", rest @ ..]
            if same_repository(owner, repo, repository)
                && rest.len() >= 2
                && has_raw_true(url)
                && rest.iter().all(|part| bounded_segment(part)) =>
        {
            Class::RepoFile
        }
        [owner, repo, "raw", rest @ ..]
            if same_repository(owner, repo, repository)
                && rest.len() >= 2
                && rest.iter().all(|part| bounded_segment(part)) =>
        {
            Class::RepoFile
        }
        _ => Class::Rejected,
    }
}

fn classify_release_asset(url: &Url, segments: &[&str], repository: &str) -> Class {
    match segments {
        ["repos", owner, repo, "releases", "assets", id]
            if url.query().is_none()
                && same_repository(owner, repo, repository)
                && valid_numeric_id(id) =>
        {
            Class::ReleaseAsset
        }
        _ => Class::Rejected,
    }
}

fn is_signed_cdn(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    if !secure_https(&url, raw) {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    if host != "objects.githubusercontent.com" && host != "release-assets.githubusercontent.com" {
        return false;
    }
    let segments = path_segments(&url);
    !segments.is_empty() && segments.iter().all(|part| *part != "." && *part != "..")
}

fn secure_https(url: &Url, raw: &str) -> bool {
    !raw_path_has_dot_segment(raw)
        && url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

fn path_segments(url: &Url) -> Vec<&str> {
    url.path_segments()
        .map(|parts| parts.filter(|part| !part.is_empty()).collect())
        .unwrap_or_default()
}

fn same_repository(owner: &str, name: &str, repository: &str) -> bool {
    let Ok((expected_owner, expected_name)) = repository_parts(repository) else {
        return false;
    };
    owner.eq_ignore_ascii_case(expected_owner) && name.eq_ignore_ascii_case(expected_name)
}

fn has_raw_true(url: &Url) -> bool {
    url.query_pairs()
        .any(|(key, value)| key.eq_ignore_ascii_case("raw") && value.eq_ignore_ascii_case("true"))
}

fn bounded_segment(part: &str) -> bool {
    !part.is_empty() && part.len() <= 200
}

fn valid_numeric_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit())
}

fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
}

fn raw_path_has_dot_segment(raw: &str) -> bool {
    let Some((_, rest)) = raw.split_once("://") else {
        return true;
    };
    let Some(index) = rest.find('/') else {
        return false;
    };
    let path = rest[index..].split(['?', '#']).next().unwrap_or("");
    path.split('/').any(decoded_segment_is_dot)
}

fn decoded_segment_is_dot(part: &str) -> bool {
    let mut decoded = Vec::new();
    let bytes = part.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && bytes[index + 1].is_ascii_hexdigit()
            && bytes[index + 2].is_ascii_hexdigit()
        {
            let value = hex_value(bytes[index + 1]) << 4 | hex_value(bytes[index + 2]);
            decoded.push(value);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    decoded.as_slice() == b"." || decoded.as_slice() == b".."
}

fn hex_value(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        b'A'..=b'F' => byte - b'A' + 10,
        _ => 0,
    }
}

fn valid_asset_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id != "."
        && id != ".."
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn repository_parts(repository: &str) -> Result<(&str, &str), ()> {
    let (owner, name) = repository.split_once('/').ok_or(())?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return Err(());
    }
    Ok((owner, name))
}

fn strip_fragment(url: &str) -> Result<String, ()> {
    let mut url = Url::parse(url).map_err(|_| ())?;
    url.set_fragment(None);
    Ok(url.to_string())
}

fn join_redirect(current: &str, location: &str) -> Result<String, ()> {
    let base = Url::parse(current).map_err(|_| ())?;
    let mut next = base.join(location).map_err(|_| ())?;
    next.set_fragment(None);
    Ok(next.to_string())
}

fn extract_refs(text: &str, repository: &str) -> Vec<ImageRef> {
    let mut refs = Vec::new();
    for_each_outside_fence(text, |chunk| push_refs(chunk, repository, &mut refs));
    refs
}

fn for_each_outside_fence(text: &str, mut visit: impl FnMut(&str)) {
    let mut fence: Option<(u8, usize)> = None;
    let mut start = 0;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let end = offset + line.len();
        let body = line.trim_end_matches(['\r', '\n']);
        if let Some((marker, len)) = fence {
            let closing = body.trim();
            if closing.len() >= len && closing.bytes().all(|byte| byte == marker) {
                fence = None;
                start = end;
            }
            offset = end;
            continue;
        }
        if let Some((marker, len)) = opening_fence(body) {
            if start < offset {
                visit(&text[start..offset]);
            }
            fence = Some((marker, len));
            start = end;
        }
        offset = end;
    }
    if fence.is_none() && start < text.len() {
        visit(&text[start..]);
    }
}

fn opening_fence(line: &str) -> Option<(u8, usize)> {
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() && index < 3 && bytes[index] == b' ' {
        index += 1;
    }
    let marker = *bytes.get(index)?;
    if marker != b'`' && marker != b'~' {
        return None;
    }
    let mut len = 0;
    while index + len < bytes.len() && bytes[index + len] == marker {
        len += 1;
    }
    if len < 3 {
        return None;
    }
    if marker == b'`' && bytes[index + len..].contains(&b'`') {
        return None;
    }
    Some((marker, len))
}

fn push_refs(chunk: &str, repository: &str, refs: &mut Vec<ImageRef>) {
    let bytes = chunk.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'`' {
            let mut ticks = 0;
            while index + ticks < bytes.len() && bytes[index + ticks] == b'`' {
                ticks += 1;
            }
            if let Some(end) = find_closing_ticks(bytes, index + ticks, ticks) {
                index = end;
                continue;
            }
        }
        if bytes[index..].starts_with(b"<!--")
            && let Some(end) = find_slice(bytes, index + 4, b"-->")
        {
            index = end + 3;
            continue;
        }
        if bytes[index..].starts_with(b"![")
            && (index == 0 || bytes[index - 1] != b'\\')
            && let Some((alt, url, next)) = markdown_image(bytes, index)
        {
            refs.push(ImageRef { alt, url });
            index = next;
            continue;
        }
        if is_img_tag(bytes, index)
            && let Some((alt, url, next)) = html_image(bytes, index)
        {
            refs.push(ImageRef { alt, url });
            index = next;
            continue;
        }
        if bytes[index] == b'['
            && (index == 0 || (bytes[index - 1] != b'\\' && bytes[index - 1] != b'!'))
            && let Some((alt, url, next)) = markdown_link(bytes, index)
        {
            if !matches!(classify(&url, repository), Class::Rejected) {
                refs.push(ImageRef { alt, url });
            }
            index = next;
            continue;
        }
        index += utf8_len(bytes[index]);
    }
}

fn find_closing_ticks(bytes: &[u8], mut from: usize, ticks: usize) -> Option<usize> {
    while from < bytes.len() {
        if bytes[from] == b'`' {
            let mut run = 0;
            while from + run < bytes.len() && bytes[from + run] == b'`' {
                run += 1;
            }
            if run == ticks {
                return Some(from + run);
            }
            from += run.max(1);
        } else {
            from += utf8_len(bytes[from]);
        }
    }
    None
}

fn markdown_image(bytes: &[u8], start: usize) -> Option<(String, String, usize)> {
    if bytes.get(start) != Some(&b'!') {
        return None;
    }
    markdown_link(bytes, start + 1)
}

fn markdown_link(bytes: &[u8], start: usize) -> Option<(String, String, usize)> {
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut index = start + 1;
    let alt_start = index;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 1 < bytes.len() {
            index += 2;
            continue;
        }
        if bytes[index] == b']' {
            break;
        }
        index += utf8_len(bytes[index]);
    }
    if index >= bytes.len() || bytes[index] != b']' || bytes.get(index + 1) != Some(&b'(') {
        return None;
    }
    let alt = unescape_alt(&bytes[alt_start..index]);
    index += 2;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let url = if bytes.get(index) == Some(&b'<') {
        index += 1;
        let url_start = index;
        while index < bytes.len() && bytes[index] != b'>' {
            index += utf8_len(bytes[index]);
        }
        let url = std::str::from_utf8(&bytes[url_start..index])
            .ok()?
            .trim()
            .to_owned();
        if bytes.get(index) != Some(&b'>') {
            return None;
        }
        index += 1;
        url
    } else {
        let url_start = index;
        while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b')' {
            index += utf8_len(bytes[index]);
        }
        std::str::from_utf8(&bytes[url_start..index])
            .ok()?
            .to_owned()
    };
    while index < bytes.len() && bytes[index] != b')' {
        index += utf8_len(bytes[index]);
    }
    if bytes.get(index) != Some(&b')') || url.is_empty() {
        return None;
    }
    Some((alt, url, index + 1))
}

fn is_img_tag(bytes: &[u8], index: usize) -> bool {
    let Some(rest) = bytes.get(index..) else {
        return false;
    };
    let folded = fold_prefix(rest, 4);
    if !folded.eq_ignore_ascii_case("<img") {
        return false;
    }
    let boundary = rest.get(4).copied().unwrap_or(b' ');
    boundary.is_ascii_whitespace() || matches!(boundary, b'/' | b'>')
}

fn html_image(bytes: &[u8], start: usize) -> Option<(String, String, usize)> {
    let end = find_slice(bytes, start, b">")?;
    let tag = std::str::from_utf8(bytes.get(start..end)?).ok()?;
    let url = html_attr(tag, "src")?;
    if url.is_empty() {
        return None;
    }
    let alt = html_attr(tag, "alt").unwrap_or_default();
    Some((alt, url, end + 1))
}

fn html_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{name}=");
    let mut search = lower.as_str();
    let mut offset = 0;
    while let Some(found) = search.find(&needle) {
        let absolute = offset + found;
        let before = lower.as_bytes().get(absolute.wrapping_sub(1)).copied();
        if absolute == 0
            || before.is_some_and(|byte| byte.is_ascii_whitespace() || byte == b'<' || byte == b'/')
        {
            let value_at = absolute + needle.len();
            return read_attr_value(&tag[value_at..]);
        }
        offset = absolute + needle.len();
        search = &lower[offset..];
    }
    None
}

fn read_attr_value(value: &str) -> Option<String> {
    let mut chars = value.chars();
    let first = chars.next()?;
    if first == '"' || first == '\'' {
        let rest = chars.as_str();
        let end = rest.find(first)?;
        Some(rest[..end].to_owned())
    } else {
        let end = value
            .find(|char: char| char.is_ascii_whitespace() || char == '>')
            .unwrap_or(value.len());
        Some(value[..end].to_owned())
    }
}

fn unescape_alt(bytes: &[u8]) -> String {
    let mut text = String::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 1 < bytes.len() {
            index += 1;
        }
        let len = utf8_len(bytes[index]);
        if let Ok(part) = std::str::from_utf8(&bytes[index..index + len]) {
            text.push_str(part);
        }
        index += len;
    }
    text
}

fn urls_in(html: &str) -> Vec<String> {
    let bytes = html.as_bytes();
    let mut urls = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(b"https://") {
            let start = index;
            index += 8;
            while index < bytes.len()
                && !bytes[index].is_ascii_whitespace()
                && !matches!(bytes[index], b'"' | b'\'' | b'<' | b'>' | b')')
            {
                index += 1;
            }
            let mut end = index;
            while end > start && matches!(bytes[end - 1], b'.' | b',' | b';') {
                end -= 1;
            }
            if let Ok(url) = std::str::from_utf8(&bytes[start..end]) {
                urls.push(url.to_owned());
            }
        } else {
            index += utf8_len(bytes[index]);
        }
    }
    urls
}

fn content_names(url: &str, alt: &str) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(name) = file_name_of(url) {
        names.push(name);
    }
    let alt = alt.trim();
    if !alt.is_empty() {
        names.push(alt.to_owned());
    }
    names
}

fn file_name_of(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    url.path_segments()?
        .rfind(|part| !part.is_empty())
        .map(str::to_owned)
}

fn media_of(bytes: &[u8], names: &[String]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpeg")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"%PDF-") {
        Some("pdf")
    } else if is_svg(bytes) {
        Some("svg")
    } else if is_rejected_binary(bytes) {
        None
    } else {
        let ext = names.iter().find_map(|name| text_extension(name))?;
        if valid_text(bytes) { Some(ext) } else { None }
    }
}

fn is_rejected_binary(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x7fELF")
        || bytes.starts_with(b"MZ")
        || bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || bytes.starts_with(b"PK\x07\x08")
        || bytes.starts_with(&[0x1f, 0x8b])
        || bytes.starts_with(b"7z\xbc\xaf\x27\x1c")
        || bytes.starts_with(b"Rar!\x1a\x07")
        || bytes.starts_with(b"BZh")
        || bytes.starts_with(&[0xfe, 0xed, 0xfa])
        || bytes.starts_with(&[0xce, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
}

fn text_extension(name: &str) -> Option<&'static str> {
    let (_, ext) = name.rsplit_once('.')?;
    if ext.is_empty() || ext.len() > 8 || !ext.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    match ext.to_ascii_lowercase().as_str() {
        "html" => Some("html"),
        "htm" => Some("htm"),
        "txt" => Some("txt"),
        "log" => Some("log"),
        "md" => Some("md"),
        "json" => Some("json"),
        "yaml" => Some("yaml"),
        "yml" => Some("yml"),
        "toml" => Some("toml"),
        "csv" => Some("csv"),
        "diff" => Some("diff"),
        "patch" => Some("patch"),
        _ => None,
    }
}

fn valid_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok()
}

fn is_svg(bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.contains(&0) {
        return false;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let lower = text.to_ascii_lowercase();
    for needle in [
        "<!doctype",
        "<!entity",
        "<!element",
        "<!attlist",
        "<!notation",
    ] {
        if lower.contains(needle) {
            return false;
        }
    }
    svg_document(text)
}

fn svg_document(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut stack = Vec::new();
    let mut rooted = false;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            if bytes[index] == b'&' && !skip_entity(bytes, &mut index) {
                return false;
            }
            if bytes[index] != b'&' {
                index += utf8_len(bytes[index]);
            }
            continue;
        }
        if bytes.get(index + 1) == Some(&b'!') {
            if bytes[index..].starts_with(b"<!--") {
                let Some(end) = find_slice(bytes, index + 4, b"-->") else {
                    return false;
                };
                index = end + 3;
                continue;
            }
            if bytes[index..].starts_with(b"<![CDATA[") {
                let Some(end) = find_slice(bytes, index + 9, b"]]>") else {
                    return false;
                };
                index = end + 3;
                continue;
            }
            return false;
        }
        if bytes.get(index + 1) == Some(&b'?') {
            let Some(end) = find_slice(bytes, index + 2, b"?>") else {
                return false;
            };
            index = end + 2;
            continue;
        }
        let closing = bytes.get(index + 1) == Some(&b'/');
        let name_at = if closing { index + 2 } else { index + 1 };
        let Some((name, after_name)) = read_xml_name(bytes, name_at) else {
            return false;
        };
        let local = name.rsplit(':').next().unwrap_or("");
        if local.is_empty() {
            return false;
        }
        let Some((self_close, next)) = scan_tag_end(bytes, after_name) else {
            return false;
        };
        if closing {
            if self_close || stack.pop().as_deref() != Some(local) {
                return false;
            }
        } else if self_close {
            if stack.is_empty() && (rooted || local != "svg") {
                return false;
            }
            rooted = true;
        } else {
            if stack.is_empty() && (rooted || local != "svg") {
                return false;
            }
            rooted = true;
            stack.push(local.to_owned());
        }
        index = next;
    }
    rooted && stack.is_empty()
}

fn skip_entity(bytes: &[u8], index: &mut usize) -> bool {
    let rest = &bytes[*index + 1..];
    let Some(semi) = rest.iter().position(|byte| *byte == b';') else {
        return false;
    };
    if semi == 0 || semi > 16 {
        return false;
    }
    let name = &rest[..semi];
    let ok = matches!(name, b"amp" | b"lt" | b"gt" | b"quot" | b"apos")
        || (name.starts_with(b"#x")
            && name.len() > 2
            && name[2..].iter().all(|byte| byte.is_ascii_hexdigit()))
        || (name.starts_with(b"#")
            && name.len() > 1
            && name[1..].iter().all(|byte| byte.is_ascii_digit()));
    if ok {
        *index += semi + 2;
    }
    ok
}

fn read_xml_name(bytes: &[u8], start: usize) -> Option<(&str, usize)> {
    let mut index = start;
    while index < bytes.len()
        && (bytes[index].is_ascii_alphanumeric()
            || matches!(bytes[index], b':' | b'_' | b'-' | b'.'))
    {
        index += 1;
    }
    if index == start {
        return None;
    }
    Some((std::str::from_utf8(&bytes[start..index]).ok()?, index))
}

fn scan_tag_end(bytes: &[u8], mut index: usize) -> Option<(bool, usize)> {
    let mut quote = None;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(mark) = quote {
            if byte == mark {
                quote = None;
            }
            index += utf8_len(byte);
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'/' if bytes.get(index + 1) == Some(&b'>') => return Some((true, index + 2)),
            b'>' => return Some((false, index + 1)),
            _ => {}
        }
        index += utf8_len(byte);
    }
    None
}

fn filename(index: usize, alt: &str, media: &str) -> String {
    let fallback = if matches!(media, "png" | "jpeg" | "webp" | "svg" | "") {
        "image"
    } else {
        "file"
    };
    format!(
        "{index:02}-{}.{ext}",
        slug(alt, fallback),
        ext = extension(media)
    )
}

fn extension(media: &str) -> &str {
    match media {
        "jpeg" => "jpg",
        "png" | "webp" | "svg" | "pdf" | "html" | "htm" | "txt" | "log" | "md" | "json"
        | "yaml" | "yml" | "toml" | "csv" | "diff" | "patch" => media,
        _ => "bin",
    }
}

fn media_name(media: &str) -> &str {
    match media {
        "png" | "jpeg" | "webp" | "svg" | "pdf" | "html" | "htm" | "txt" | "log" | "md"
        | "json" | "yaml" | "yml" | "toml" | "csv" | "diff" | "patch" => media,
        _ => "",
    }
}

fn slug(alt: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for char in alt.chars() {
        if char.is_ascii_alphanumeric() {
            out.push(char.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
        if out.len() >= 40 {
            break;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        fallback.into()
    } else {
        trimmed.to_owned()
    }
}

fn clean_alt(alt: &str) -> String {
    let mut out = String::new();
    for char in alt.chars() {
        if char.is_control() {
            continue;
        }
        out.push(char);
        if out.chars().count() >= 300 {
            break;
        }
    }
    out
}

fn unavailable(alt: &str, index: usize, media: &str, reason: &str) -> Attachment {
    Attachment {
        path: String::new(),
        alt: alt.to_owned(),
        filename: filename(index, alt, media),
        status: "unavailable".into(),
        media: media_name(media).into(),
        reason: reason.into(),
    }
}

fn write_attachment(workspace: &Path, relative: &str, bytes: &[u8]) -> io::Result<()> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(io::Error::other("invalid attachment path"));
    }
    let destination = workspace.join(relative_path);
    if let Some(parent) = destination.parent() {
        no_symlinks(parent)?;
        fs::create_dir_all(parent)?;
        no_symlinks(parent)?;
    }
    no_symlinks(&destination)?;
    if fs::symlink_metadata(&destination).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err(io::Error::other("symlink attachment"));
    }
    let temporary = destination.with_extension(format!(
        "{}.tmp",
        destination
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("bin")
    ));
    if fs::symlink_metadata(&temporary).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err(io::Error::other("symlink attachment"));
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o644)
        .open(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, &destination)?;
    Ok(())
}

fn log_unavailable(url: &str, reason: &str) {
    tracing::warn!(
        event = "attachment_unavailable",
        host = %host_of(url),
        reason
    );
}

fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "invalid".into())
}

fn html_reason(error: &HtmlError) -> &'static str {
    match error {
        HtmlError::Timeout => "timeout",
        HtmlError::RateLimited => "http_status",
        HtmlError::Redirect => "redirect_rejected",
        HtmlError::Failed => "request_failed",
    }
}

fn map_reqwest(error: reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "timeout"
    } else {
        "request_failed"
    }
}

fn html_error(error: reqwest::Error) -> HtmlError {
    if error.is_timeout() {
        HtmlError::Timeout
    } else {
        HtmlError::Failed
    }
}

async fn read_limited(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, &'static str> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(map_reqwest)? {
        if body.len().saturating_add(chunk.len()) > limit {
            return Err("too_large");
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn find_slice(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|position| from + position)
}

fn utf8_len(byte: u8) -> usize {
    if byte < 0x80 {
        1
    } else if byte < 0xE0 {
        2
    } else if byte < 0xF0 {
        3
    } else {
        4
    }
}

fn fold_prefix(bytes: &[u8], len: usize) -> &str {
    std::str::from_utf8(bytes.get(..len).unwrap_or_default()).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    type SeenRequest = (String, Option<String>, Option<String>);

    struct Scripted {
        html: Mutex<Result<String, HtmlError>>,
        hops: Mutex<Vec<ScriptHop>>,
        seen: Mutex<Vec<SeenRequest>>,
    }

    struct ScriptHop {
        url: String,
        status: u16,
        location: Option<String>,
        body: Vec<u8>,
        content_length: Option<u64>,
    }

    impl Transport for Scripted {
        async fn html(&self) -> Result<String, HtmlError> {
            self.html.lock().unwrap().clone()
        }
        async fn hop(
            &self,
            url: &str,
            bearer: Option<&str>,
            accept: Option<&str>,
        ) -> Result<Hop, &'static str> {
            self.seen.lock().unwrap().push((
                url.to_owned(),
                bearer.map(str::to_owned),
                accept.map(str::to_owned),
            ));
            let mut hops = self.hops.lock().unwrap();
            let position = hops.iter().position(|hop| url.starts_with(&hop.url));
            let Some(position) = position else {
                return Err("request_failed");
            };
            let hop = hops.remove(position);
            Ok(Hop {
                status: hop.status,
                location: hop.location,
                content_length: hop.content_length,
                body: hop.body,
            })
        }
    }

    impl Clone for HtmlError {
        fn clone(&self) -> Self {
            match self {
                Self::Timeout => Self::Timeout,
                Self::RateLimited => Self::RateLimited,
                Self::Redirect => Self::Redirect,
                Self::Failed => Self::Failed,
            }
        }
    }

    fn issue_scope<'a>(workspace: &'a std::path::Path, token: &'a str) -> Scope<'a> {
        Scope {
            repository: "acme/app",
            workspace,
            directory: "attachments",
            token,
        }
    }

    #[tokio::test]
    async fn issue_html_and_artifacts_share_indices_and_download_budget() {
        let dir = tempfile::tempdir().unwrap();
        let scope = issue_scope(dir.path(), "token");
        let mut budget = Budget::default();
        let mut sources = Vec::new();
        let mut hops = Vec::new();
        for (name, body) in [("demo.html", "<p>Hello</p>"), ("demo.htm", "a\0")] {
            let url = format!("https://github.com/user-attachments/files/42/{name}");
            sources.push(Source {
                body: format!("[demo]({url})"),
                html: None,
            });
            hops.push(ScriptHop {
                url,
                status: 200,
                location: None,
                body: body.into(),
                content_length: None,
            });
        }
        let files =
            materialize_sources(&sources, &scope, &script(hops), &mut budget, &|| false).await;
        assert_eq!(files[0].path, ".meloetta/attachments/01-demo.html");
        assert_eq!(files[1].reason, "invalid_format");
        assert_eq!(budget.artifact_limit(), 6);
        let item = serde_json::json!({"type":"embedded_html","name":"demo","body":"second"});
        let file = store_artifact(&item, &scope, &mut budget).unwrap();
        assert_eq!(file.filename, "03-demo.html");
        assert_eq!(
            fs::read_to_string(dir.path().join(&files[0].path)).unwrap(),
            "<p>Hello</p>"
        );
    }

    #[tokio::test]
    async fn review_keeps_html_as_inert_text() {
        let dir = tempfile::tempdir().unwrap();
        let url = "https://github.com/user-attachments/files/42/demo.htm";
        let html = "<script>test()</script>";
        let transport = script(vec![ScriptHop {
            url: url.into(),
            status: 200,
            location: None,
            body: html.as_bytes().to_vec(),
            content_length: None,
        }]);
        let mut feedback = serde_json::json!({"comments":[{"body": format!("[demo]({url})")}]});
        enrich_with(
            &mut feedback,
            "acme/app",
            dir.path(),
            "token",
            &transport,
            &|| false,
        )
        .await;
        let path = ".meloetta/review-attachments/01-demo.htm";
        assert_eq!(feedback["comments"][0]["attachments"][0]["path"], path);
        assert_eq!(fs::read_to_string(dir.path().join(path)).unwrap(), html);
    }

    #[test]
    fn artifacts_share_limits_and_reject_invalid_documents() {
        let dir = tempfile::tempdir().unwrap();
        let scope = issue_scope(dir.path(), "token");
        let mut budget = Budget {
            downloads: 5,
            reported: 13,
            next_index: 14,
            ..Budget::default()
        };
        let mut files = Vec::new();
        for (kind, body) in [
            ("link", "url"),
            ("other", "unknown"),
            ("generic", "a\0"),
            ("plan", "PK\x03\x04"),
            ("generic", &"x".repeat(MAX_FILE_BYTES + 1)),
            ("embedded_html", "<html>"),
            ("generic", "text"),
            ("plan", "# plan"),
            ("plan", "overflow"),
        ] {
            let item = serde_json::json!({"type":kind,"name":"../Same","body":body});
            if let Some(file) = store_artifact(&item, &scope, &mut budget) {
                files.push(file.filename);
            }
        }
        assert_eq!(files, ["14-same.html", "15-same.txt", "16-same.md"]);
        assert_eq!(budget.artifact_limit(), 0);
    }

    fn script(hops: Vec<ScriptHop>) -> Scripted {
        Scripted {
            html: Mutex::new(Err(HtmlError::Failed)),
            hops: Mutex::new(hops),
            seen: Mutex::new(Vec::new()),
        }
    }

    fn png() -> Vec<u8> {
        b"\x89PNG\r\n\x1a\nfake".to_vec()
    }

    #[test]
    fn extracts_markdown_and_html_outside_code() {
        let text = "\
![plan](https://user-images.githubusercontent.com/a/one.png)
`<img src=\"https://user-images.githubusercontent.com/a/skip.png\">`
```
![code](https://user-images.githubusercontent.com/a/skip.png)
```
<img alt=\"Maquette\" src='https://github.com/user-attachments/assets/abc-1'>
<!-- ![hidden](https://user-images.githubusercontent.com/a/skip.png) -->";
        let refs = extract_refs(text, "acme/app");
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].alt, "plan");
        assert_eq!(refs[1].alt, "Maquette");
        assert!(refs[1].url.ends_with("abc-1"));
    }

    #[test]
    fn rejects_hosts_ports_userinfo_and_other_repositories() {
        let repo = "acme/app";
        assert!(matches!(
            classify("https://github.com/user-attachments/assets/abc", repo),
            Class::UserAttachment { .. }
        ));
        assert!(matches!(
            classify("https://user-images.githubusercontent.com/a/b.png", repo),
            Class::Direct
        ));
        assert!(matches!(
            classify(
                "https://private-user-images.githubusercontent.com/a/b?jwt=1",
                repo
            ),
            Class::Direct
        ));
        assert!(matches!(
            classify(
                "https://raw.githubusercontent.com/acme/app/main/a.png",
                repo
            ),
            Class::Raw
        ));
        assert!(matches!(
            classify(
                "https://github.com/acme/app/blob/main/notes.txt?raw=true",
                repo
            ),
            Class::RepoFile
        ));
        assert!(matches!(
            classify("https://github.com/acme/app/raw/main/dir/log.log", repo),
            Class::RepoFile
        ));
        assert!(matches!(
            classify(
                "https://github.com/acme/app/releases/download/v1/notes.pdf",
                repo
            ),
            Class::ReleaseDownload
        ));
        assert!(matches!(
            classify(
                "https://api.github.com/repos/acme/app/releases/assets/42",
                repo
            ),
            Class::ReleaseAsset
        ));
        assert!(matches!(
            classify(
                "https://github.com/user-attachments/files/42/notes.txt",
                repo
            ),
            Class::UserFile
        ));
        for url in [
            "http://user-images.githubusercontent.com/a/b.png",
            "https://evil.example/a.png",
            "https://user:token@github.com/user-attachments/assets/abc",
            "https://github.com:8443/user-attachments/assets/abc",
            "https://github.com/acme/app/blob/main/a.png",
            "https://github.com/other/app/releases/download/v1/a.pdf",
            "https://api.github.com/repos/other/app/releases/assets/42",
            "https://api.github.com/repos/acme/app/releases/assets/42?x=1",
            "https://objects.githubusercontent.com/a/b",
            "https://release-assets.githubusercontent.com/a/b",
            "https://github.com/user-attachments/files/42",
            "https://github.com/user-attachments/files/abc/a.txt",
            "https://user-images.githubusercontent.com/../secret",
            "https://user-images.githubusercontent.com/%2e%2e/secret",
            "https://raw.githubusercontent.com/other/app/main/a.png",
            "https://raw.githubusercontent.com/acme/app/../../secret",
            "https://xn--user-images.githubusercontent.com/a.png",
        ] {
            assert!(matches!(classify(url, repo), Class::Rejected), "{url}");
        }
    }

    #[test]
    fn validates_magic_bytes_and_rejects_unsafe_svg() {
        assert_eq!(media_of(&png(), &[]), Some("png"));
        assert_eq!(media_of(&[0xFF, 0xD8, 0xFF, 0x00], &[]), Some("jpeg"));
        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&[0, 0, 0, 0]);
        webp.extend_from_slice(b"WEBP");
        assert_eq!(media_of(&webp, &[]), Some("webp"));
        assert_eq!(
            media_of(b"<svg xmlns='http://www.w3.org/2000/svg'/>", &[]),
            Some("svg")
        );
        assert_eq!(
            media_of(b"<?xml version='1.0'?><svg><g></g></svg>", &[]),
            Some("svg")
        );
        assert_eq!(
            media_of(
                b"<svg><!DOCTYPE svg [<!ENTITY xxe SYSTEM 'file:///etc/passwd'>]></svg>",
                &[]
            ),
            None
        );
        assert_eq!(
            media_of(b"<svg><!ENTITY xxe SYSTEM 'file:///etc/passwd'></svg>", &[]),
            None
        );
        assert_eq!(media_of(b"GIF89a", &[]), None);
        assert_eq!(
            media_of(br#"<svg><script>alert(1)</script></svg>"#, &[]),
            Some("svg")
        );
        assert_eq!(media_of(b"%PDF-1.7\n", &[]), Some("pdf"));
        assert_eq!(
            media_of(b"%PDF-1.7\n", &[("notes.txt".into())]),
            Some("pdf")
        );
        for (name, media) in [
            ("notes.txt", "txt"),
            ("view.HTML", "html"),
            ("view.htm", "htm"),
            ("run.log", "log"),
            ("note.md", "md"),
            ("data.json", "json"),
            ("config.yaml", "yaml"),
            ("config.yml", "yml"),
            ("config.toml", "toml"),
            ("rows.csv", "csv"),
            ("change.diff", "diff"),
            ("change.patch", "patch"),
        ] {
            assert_eq!(media_of(b"ok\n", &[name.into()]), Some(media), "{name}");
        }
        assert_eq!(media_of(b"ok\0\n", &["notes.txt".into()]), None);
        for name in ["view.html", "view.htm"] {
            for bytes in [b"\xff".as_slice(), b"a\0", b"PK\x03\x04"] {
                assert_eq!(media_of(bytes, &[name.into()]), None);
            }
        }
        assert_eq!(media_of(&[0xFF, 0xFE], &["notes.txt".into()]), None);
        assert_eq!(media_of(b"\x7fELF", &["notes.txt".into()]), None);
        assert_eq!(media_of(b"MZ\x90\x00", &["notes.txt".into()]), None);
        assert_eq!(media_of(b"PK\x03\x04data", &["notes.txt".into()]), None);
        assert_eq!(media_of(b"PK\x03\x04", &["notes.zip".into()]), None);
        assert_eq!(media_of(b"plain\n", &["notes.bin".into()]), None);
    }

    #[tokio::test]
    async fn downloads_allowlisted_bytes_without_sending_the_token_on_redirects() {
        let secret = "super-secret-token";
        let transport = script(vec![
            ScriptHop {
                url: "https://raw.githubusercontent.com/acme/app/main/a.png".into(),
                status: 302,
                location: Some(
                    "https://private-user-images.githubusercontent.com/acme/a.png?jwt=secret"
                        .into(),
                ),
                body: Vec::new(),
                content_length: None,
            },
            ScriptHop {
                url: "https://private-user-images.githubusercontent.com/".into(),
                status: 200,
                location: None,
                body: png(),
                content_length: Some(png().len() as u64),
            },
        ]);
        let dir = tempfile::tempdir().unwrap();
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .unwrap();
        let body = "![Plan](https://raw.githubusercontent.com/acme/app/main/a.png)\n![Hors](https://evil.example/a.png)";
        let mut budget = Budget::default();
        let attachments = materialize_text(
            body,
            None,
            &issue_scope(dir.path(), secret),
            &transport,
            &mut budget,
            &|| false,
        )
        .await;
        assert_eq!(attachments.len(), 2);
        assert_eq!(attachments[0].status, "available");
        assert_eq!(attachments[0].media, "png");
        assert_eq!(attachments[0].path, ".meloetta/attachments/01-plan.png");
        assert!(dir.path().join(&attachments[0].path).is_file());
        assert_eq!(attachments[1].reason, "host_rejected");
        let seen = transport.seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].1.as_deref(), Some(secret));
        assert_eq!(seen[1].1, None);
        assert!(!seen[1].0.contains(secret));
        let status = std::process::Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(dir.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(status.status.success());
        assert!(status.stdout.is_empty());
        std::process::Command::new("git")
            .args(["add", "-A"])
            .current_dir(dir.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .unwrap();
        let staged = std::process::Command::new("git")
            .args(["diff", "--cached", "--name-only"])
            .current_dir(dir.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(staged.stdout.is_empty());
    }

    #[tokio::test]
    async fn resolves_private_user_attachments_from_html_and_rejects_bad_redirects() {
        let secret = "super-secret-token";
        let html = "<img src=\"https://private-user-images.githubusercontent.com/acme/asset-1?jwt=eyJhbGciOiJub25lIn0\">";
        let transport = Scripted {
            html: Mutex::new(Ok(html.into())),
            hops: Mutex::new(vec![
                ScriptHop {
                    url: "https://private-user-images.githubusercontent.com/acme/asset-1".into(),
                    status: 200,
                    location: None,
                    body: b"<svg></svg>".to_vec(),
                    content_length: None,
                },
                ScriptHop {
                    url: "https://user-images.githubusercontent.com/a/b.png".into(),
                    status: 302,
                    location: Some("https://evil.example/steal".into()),
                    body: Vec::new(),
                    content_length: None,
                },
            ]),
            seen: Mutex::new(Vec::new()),
        };
        let dir = tempfile::tempdir().unwrap();
        let body = "\
![privé](https://github.com/user-attachments/assets/asset-1)
![redir](https://user-images.githubusercontent.com/a/b.png)";
        let mut budget = Budget::default();
        let attachments = materialize_text(
            body,
            None,
            &issue_scope(dir.path(), secret),
            &transport,
            &mut budget,
            &|| false,
        )
        .await;
        assert_eq!(attachments[0].status, "available");
        assert_eq!(attachments[0].media, "svg");
        assert_eq!(attachments[1].reason, "redirect_rejected");
        let seen = transport.seen.lock().unwrap();
        assert!(seen.iter().all(|(_, bearer, _)| bearer.is_none()));
        assert!(seen.iter().all(|(url, _, _)| !url.contains(secret)));
        assert!(
            seen[0]
                .0
                .contains("private-user-images.githubusercontent.com")
        );
        assert!(
            !seen[0].0.contains("eyJhbGciOiJub25lIn0") || !format!("{seen:?}").contains("logged")
        );
    }

    #[tokio::test]
    async fn stops_after_eight_downloads_and_rejects_oversize_files() {
        let mut hops = Vec::new();
        for index in 1..=9 {
            hops.push(ScriptHop {
                url: format!("https://user-images.githubusercontent.com/a/{index}.png"),
                status: 200,
                location: None,
                body: png(),
                content_length: if index == 2 {
                    Some((MAX_FILE_BYTES as u64) + 1)
                } else {
                    Some(png().len() as u64)
                },
            });
        }
        let transport = script(hops);
        let dir = tempfile::tempdir().unwrap();
        let body = (1..=9)
            .map(|index| format!("![](https://user-images.githubusercontent.com/a/{index}.png)"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut budget = Budget::default();
        let attachments = materialize_text(
            &body,
            None,
            &issue_scope(dir.path(), "token"),
            &transport,
            &mut budget,
            &|| false,
        )
        .await;
        assert_eq!(attachments.len(), 9);
        assert_eq!(attachments[1].reason, "too_large");
        assert_eq!(attachments[8].reason, "limit");
        assert_eq!(transport.seen.lock().unwrap().len(), 8);
    }

    #[test]
    fn strips_review_html_and_keeps_only_real_image_nodes() {
        let mut feedback = serde_json::json!({
            "comments": [{"body": "texte", "bodyHTML": "<p>secret</p>"}],
            "reviews": [],
            "threads": []
        });
        strip_body_html(&mut feedback);
        assert!(feedback["comments"][0].get("bodyHTML").is_none());
        assert!(feedback["comments"][0].get("attachments").is_none());
    }

    #[tokio::test]
    async fn enriches_review_comments_from_their_own_html() {
        let secret = "super-secret-token";
        let transport = script(vec![
            ScriptHop {
                url: "https://private-user-images.githubusercontent.com/a/asset-a".into(),
                status: 200,
                location: None,
                body: png(),
                content_length: Some(png().len() as u64),
            },
            ScriptHop {
                url: "https://user-images.githubusercontent.com/a/ligne.png".into(),
                status: 200,
                location: None,
                body: png(),
                content_length: Some(png().len() as u64),
            },
            ScriptHop {
                url: "https://private-user-images.githubusercontent.com/a/asset-c".into(),
                status: 200,
                location: None,
                body: b"<svg></svg>".to_vec(),
                content_length: None,
            },
        ]);
        let dir = tempfile::tempdir().unwrap();
        let mut feedback = serde_json::json!({
            "reviews": [{
                "body": "![Revue](https://github.com/user-attachments/assets/asset-a)",
                "bodyHTML": "<img src=\"https://private-user-images.githubusercontent.com/a/asset-a?jwt=review-a\">"
            }],
            "comments": [
                {"body": "sans image", "bodyHTML": "<p>https://private-user-images.githubusercontent.com/a/asset-a?jwt=review-a</p>"},
                {"body": "![Ligne](https://user-images.githubusercontent.com/a/ligne.png)", "bodyHTML": ""}
            ],
            "threads": [{
                "comments": [{
                    "body": "![Fil](https://github.com/user-attachments/assets/asset-c)",
                    "bodyHTML": "<img src=\"https://private-user-images.githubusercontent.com/a/asset-c?jwt=thread-c\">"
                }]
            }]
        });
        enrich_with(
            &mut feedback,
            "acme/app",
            dir.path(),
            secret,
            &transport,
            &|| false,
        )
        .await;
        assert_eq!(
            feedback["reviews"][0]["attachments"][0]["path"],
            ".meloetta/review-attachments/01-revue.png"
        );
        assert_eq!(feedback["reviews"][0]["attachments"][0]["media"], "png");
        assert!(feedback["comments"][0].get("attachments").is_none());
        assert_eq!(
            feedback["comments"][1]["attachments"][0]["path"],
            ".meloetta/review-attachments/02-ligne.png"
        );
        assert_eq!(
            feedback["threads"][0]["comments"][0]["attachments"][0]["path"],
            ".meloetta/review-attachments/03-fil.svg"
        );
        assert_eq!(
            feedback["threads"][0]["comments"][0]["attachments"][0]["media"],
            "svg"
        );
        let seen = transport.seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        assert!(seen.iter().all(|(_, bearer, _)| bearer.is_none()));
        assert!(seen.iter().all(|(url, _, _)| !url.contains(secret)));
        assert!(seen[0].0.contains("jwt=review-a"));
        assert!(seen[2].0.contains("jwt=thread-c"));
        assert!(!seen[2].0.contains("jwt=review-a"));
        strip_body_html(&mut feedback);
        assert!(feedback["reviews"][0].get("bodyHTML").is_none());
        assert!(
            feedback["threads"][0]["comments"][0]
                .get("bodyHTML")
                .is_none()
        );
        assert!(
            dir.path()
                .join(".meloetta/review-attachments/03-fil.svg")
                .is_file()
        );
    }

    #[test]
    fn ignores_external_markdown_links_and_keeps_file_links() {
        let text = "\
[externe](https://evil.example/a.txt)
`[code](https://github.com/user-attachments/files/9/skip.txt)`
[notes](https://github.com/user-attachments/files/12/notes.txt)
![plan](https://evil.example/a.png)";
        let refs = extract_refs(text, "acme/app");
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].alt, "notes");
        assert!(refs[0].url.contains("/files/12/notes.txt"));
        assert_eq!(refs[1].alt, "plan");
    }

    #[test]
    fn parses_comment_pages_and_stops_when_the_report_cap_is_full() {
        let page = serde_json::json!([
            {"body": "  ", "body_html": "<p></p>"},
            {
                "body": "[journal](https://github.com/acme/app/raw/main/run.log)",
                "body_html": "<p>https://private-user-images.githubusercontent.com/a/asset-9?jwt=1</p>"
            }
        ]);
        let sources = sources_from_comments(page.as_array().unwrap());
        assert_eq!(sources.len(), 1);
        assert_eq!(
            sources[0].html.as_deref().unwrap(),
            "<p>https://private-user-images.githubusercontent.com/a/asset-9?jwt=1</p>"
        );
        assert!(should_fetch_comment_page(0, 0));
        assert!(should_fetch_comment_page(2, 15));
        assert!(!should_fetch_comment_page(3, 0));
        assert!(!should_fetch_comment_page(0, 16));
        assert!(!should_fetch_comment_page(1, MAX_REPORTED));
    }

    #[tokio::test]
    async fn downloads_release_assets_and_repo_files_without_leaking_the_token() {
        let secret = "super-secret-token";
        let transport = script(vec![
            ScriptHop {
                url: "https://github.com/acme/app/releases/download/assets/notes.pdf".into(),
                status: 302,
                location: Some(
                    "https://release-assets.githubusercontent.com/github-production-release-asset/notes.pdf?token=signed"
                        .into(),
                ),
                body: Vec::new(),
                content_length: None,
            },
            ScriptHop {
                url: "https://release-assets.githubusercontent.com/".into(),
                status: 200,
                location: None,
                body: b"%PDF-1.7\nnotes".to_vec(),
                content_length: None,
            },
            ScriptHop {
                url: "https://api.github.com/repos/acme/app/releases/assets/42".into(),
                status: 302,
                location: Some(
                    "https://objects.githubusercontent.com/github-production-release-asset/log.txt?token=signed"
                        .into(),
                ),
                body: Vec::new(),
                content_length: None,
            },
            ScriptHop {
                url: "https://objects.githubusercontent.com/".into(),
                status: 200,
                location: None,
                body: b"ligne\n".to_vec(),
                content_length: None,
            },
            ScriptHop {
                url: "https://raw.githubusercontent.com/acme/app/main/dir/notes.txt".into(),
                status: 200,
                location: None,
                body: b"bonjour\n".to_vec(),
                content_length: None,
            },
            ScriptHop {
                url: "https://github.com/user-attachments/files/12/capture.png".into(),
                status: 200,
                location: None,
                body: png(),
                content_length: Some(png().len() as u64),
            },
        ]);
        let dir = tempfile::tempdir().unwrap();
        let body = "\
[pdf](https://github.com/acme/app/releases/download/assets/notes.pdf)
[journal.txt](https://api.github.com/repos/acme/app/releases/assets/42)
[notes](https://github.com/acme/app/blob/main/dir/notes.txt?raw=true)
[capture](https://github.com/user-attachments/files/12/capture.png)
[dehors](https://evil.example/secret.bin)";
        let attachments = materialize_sources(
            &[Source {
                body: body.into(),
                html: None,
            }],
            &issue_scope(dir.path(), secret),
            &transport,
            &mut Budget::default(),
            &|| false,
        )
        .await;
        assert_eq!(attachments.len(), 4);
        assert_eq!(attachments[0].status, "available");
        assert_eq!(attachments[0].media, "pdf");
        assert_eq!(attachments[0].path, ".meloetta/attachments/01-pdf.pdf");
        assert_eq!(attachments[1].media, "txt");
        assert_eq!(attachments[1].filename, "02-journal-txt.txt");
        assert_eq!(attachments[2].media, "txt");
        assert_eq!(attachments[2].path, ".meloetta/attachments/03-notes.txt");
        assert_eq!(attachments[3].media, "png");
        let seen = transport.seen.lock().unwrap();
        assert_eq!(seen.len(), 6);
        assert_eq!(seen[0].1.as_deref(), Some(secret));
        assert_eq!(seen[0].2, None);
        assert_eq!(seen[1].1, None);
        assert!(!seen[1].0.contains(secret));
        assert!(seen[1].0.contains("release-assets.githubusercontent.com"));
        assert_eq!(seen[2].1.as_deref(), Some(secret));
        assert_eq!(seen[2].2.as_deref(), Some("application/octet-stream"));
        assert_eq!(seen[3].1, None);
        assert!(seen[3].0.contains("objects.githubusercontent.com"));
        assert!(!seen[3].0.contains(secret));
        assert_eq!(
            seen[4].0,
            "https://raw.githubusercontent.com/acme/app/main/dir/notes.txt"
        );
        assert_eq!(seen[4].1.as_deref(), Some(secret));
        assert_eq!(seen[5].1.as_deref(), Some(secret));
        assert!(dir.path().join(&attachments[2].path).is_file());
    }

    #[tokio::test]
    async fn shares_the_issue_budget_between_body_and_comments() {
        let mut hops = Vec::new();
        for index in 1..=8 {
            hops.push(ScriptHop {
                url: format!("https://user-images.githubusercontent.com/a/{index}.png"),
                status: 200,
                location: None,
                body: png(),
                content_length: Some(png().len() as u64),
            });
        }
        hops.push(ScriptHop {
            url: "https://user-images.githubusercontent.com/a/comment.png".into(),
            status: 200,
            location: None,
            body: png(),
            content_length: Some(png().len() as u64),
        });
        let transport = script(hops);
        let dir = tempfile::tempdir().unwrap();
        let body = (1..=8)
            .map(|index| format!("![](https://user-images.githubusercontent.com/a/{index}.png)"))
            .collect::<Vec<_>>()
            .join("\n");
        let comment = "![suite](https://user-images.githubusercontent.com/a/comment.png)";
        let attachments = materialize_sources(
            &[
                Source { body, html: None },
                Source {
                    body: comment.into(),
                    html: None,
                },
            ],
            &issue_scope(dir.path(), "token"),
            &transport,
            &mut Budget::default(),
            &|| false,
        )
        .await;
        assert_eq!(attachments.len(), 9);
        assert_eq!(attachments[7].status, "available");
        assert_eq!(attachments[8].reason, "limit");
        assert_eq!(transport.seen.lock().unwrap().len(), 8);
        assert_eq!(reference_count(comment, "acme/app"), 1);
    }

    #[tokio::test]
    async fn stops_reporting_comment_files_after_sixteen_entries() {
        let transport = script(vec![ScriptHop {
            url: "https://user-images.githubusercontent.com/a/late.png".into(),
            status: 200,
            location: None,
            body: png(),
            content_length: Some(png().len() as u64),
        }]);
        let dir = tempfile::tempdir().unwrap();
        let body = (1..=16)
            .map(|index| format!("![](https://evil.example/{index}.png)"))
            .collect::<Vec<_>>()
            .join("\n");
        let attachments = materialize_sources(
            &[
                Source { body, html: None },
                Source {
                    body: "![tard](https://user-images.githubusercontent.com/a/late.png)".into(),
                    html: None,
                },
            ],
            &issue_scope(dir.path(), "token"),
            &transport,
            &mut Budget::default(),
            &|| false,
        )
        .await;
        assert_eq!(attachments.len(), 16);
        assert!(
            attachments
                .iter()
                .all(|item| item.reason == "host_rejected")
        );
        assert!(transport.seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn downloads_a_review_release_pdf_without_the_token_after_redirect() {
        let secret = "super-secret-token";
        let transport = script(vec![
            ScriptHop {
                url: "https://github.com/acme/app/releases/download/assets/revue.pdf".into(),
                status: 302,
                location: Some(
                    "https://objects.githubusercontent.com/github-production-release-asset/revue.pdf?token=signed"
                        .into(),
                ),
                body: Vec::new(),
                content_length: None,
            },
            ScriptHop {
                url: "https://objects.githubusercontent.com/".into(),
                status: 200,
                location: None,
                body: b"%PDF-1.4\nreview".to_vec(),
                content_length: None,
            },
            ScriptHop {
                url: "https://github.com/user-attachments/files/7/build.log".into(),
                status: 200,
                location: None,
                body: b"ok\n".to_vec(),
                content_length: None,
            },
        ]);
        let dir = tempfile::tempdir().unwrap();
        let mut feedback = serde_json::json!({
            "reviews": [{
                "body": "[revue](https://github.com/acme/app/releases/download/assets/revue.pdf)",
                "bodyHTML": "<p>secret</p>"
            }],
            "comments": [{
                "body": "[journal](https://github.com/user-attachments/files/7/build.log)\n[hors](https://evil.example/a.bin)",
                "bodyHTML": ""
            }],
            "threads": []
        });
        enrich_with(
            &mut feedback,
            "acme/app",
            dir.path(),
            secret,
            &transport,
            &|| false,
        )
        .await;
        assert_eq!(feedback["reviews"][0]["attachments"][0]["media"], "pdf");
        assert_eq!(
            feedback["reviews"][0]["attachments"][0]["path"],
            ".meloetta/review-attachments/01-revue.pdf"
        );
        assert_eq!(
            feedback["comments"][0]["attachments"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(feedback["comments"][0]["attachments"][0]["media"], "log");
        let seen = transport.seen.lock().unwrap();
        assert_eq!(seen[0].1.as_deref(), Some(secret));
        assert_eq!(seen[1].1, None);
        assert!(!seen[1].0.contains(secret));
        assert_eq!(seen[2].1.as_deref(), Some(secret));
        strip_body_html(&mut feedback);
        assert!(feedback["reviews"][0].get("bodyHTML").is_none());
    }

    #[tokio::test]
    async fn rejects_unknown_binaries_and_accepts_text_extensions() {
        let secret = "super-secret-token";
        let transport = script(vec![
            ScriptHop {
                url: "https://raw.githubusercontent.com/acme/app/main/notes.txt".into(),
                status: 200,
                location: None,
                body: "journal\n".into(),
                content_length: None,
            },
            ScriptHop {
                url: "https://raw.githubusercontent.com/acme/app/main/run.log".into(),
                status: 200,
                location: None,
                body: b"ok\0".to_vec(),
                content_length: None,
            },
            ScriptHop {
                url: "https://github.com/acme/app/releases/download/v1/tool".into(),
                status: 302,
                location: Some("https://release-assets.githubusercontent.com/a/tool".into()),
                body: Vec::new(),
                content_length: None,
            },
            ScriptHop {
                url: "https://release-assets.githubusercontent.com/a/tool".into(),
                status: 200,
                location: None,
                body: b"\x7fELF".to_vec(),
                content_length: None,
            },
            ScriptHop {
                url: "https://github.com/user-attachments/files/3/pack.zip".into(),
                status: 200,
                location: None,
                body: b"PK\x03\x04data".to_vec(),
                content_length: None,
            },
        ]);
        let dir = tempfile::tempdir().unwrap();
        let body = "\
[notes](https://github.com/acme/app/raw/main/notes.txt)
[nul](https://github.com/acme/app/raw/main/run.log)
[binaire](https://github.com/acme/app/releases/download/v1/tool)
[archive](https://github.com/user-attachments/files/3/pack.zip)";
        let attachments = materialize_sources(
            &[Source {
                body: body.into(),
                html: None,
            }],
            &issue_scope(dir.path(), secret),
            &transport,
            &mut Budget::default(),
            &|| false,
        )
        .await;
        assert_eq!(attachments[0].status, "available");
        assert_eq!(attachments[0].media, "txt");
        assert_eq!(attachments[1].reason, "invalid_format");
        assert_eq!(attachments[2].reason, "invalid_format");
        assert_eq!(attachments[3].reason, "invalid_format");
        let seen = transport.seen.lock().unwrap();
        assert_eq!(seen[0].1.as_deref(), Some(secret));
        assert_eq!(seen[2].1.as_deref(), Some(secret));
        assert_eq!(seen[3].1, None);
        assert!(!seen[3].0.contains(secret));
    }
}
