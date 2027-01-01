use axum::body::Body;
use axum::extract::{Path as AxumPath, Request, State};
use axum::middleware::{self, Next};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use farm::economy;
use farm::types::{GameState, RunOutput, Unlock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::Mutex;

mod sandbox;

const RUN_TIMEOUT: Duration = Duration::from_secs(5);
const COMPILE_TIMEOUT: Duration = Duration::from_secs(40);
static NONCE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
struct AppState {
    rlib: PathBuf,
    cache_root: PathBuf,
    web_dist: PathBuf,
    run_lock: std::sync::Arc<Mutex<()>>,
}

#[derive(Deserialize)]
struct RunRequest {
    code: String,
    state: GameState,
}

#[derive(Deserialize)]
struct UnlockRequest {
    state: GameState,
    tech: Unlock,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Diagnostic {
    level: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    message: String,
    line: Option<u32>,
    column: Option<u32>,
    end_line: Option<u32>,
    end_column: Option<u32>,
    rendered: String,
}

// ---------------------------------------------------------------------------
// Embeddable server API (used by the CLI binary and the desktop shell)
// ---------------------------------------------------------------------------

fn workspace_root() -> PathBuf {
    if let Ok(root) = std::env::var("FARM_ROOT") {
        if !root.trim().is_empty() {
            return PathBuf::from(root);
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resolve_rlib() -> PathBuf {
    if let Ok(p) = std::env::var("FARM_RLIB") {
        return PathBuf::from(p);
    }
    let root = workspace_root();
    let release = root.join("target/release/libfarm.rlib");
    if release.exists() {
        return release;
    }
    root.join("target/debug/libfarm.rlib")
}

// ---------------------------------------------------------------------------
// Source transformation: rename the player's top-level `fn main` so our
// wrapper can start the runtime and then call it.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum LexState {
    Normal,
    LineComment,
    BlockComment(usize),
    Str,
    Char,
    RawStr(usize),
}

/// Returns the user source with `fn main` renamed to `__farm_user_entry` and
/// a generated `fn main` appended. Returns an error message when no top-level
/// `fn main` can be found.
fn wrap_user_code(code: &str) -> Result<String, String> {
    let bytes = code.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut state = LexState::Normal;
    let mut brace_depth: i32 = 0;
    let mut main_span: Option<(usize, usize)> = None;
    let mut just_saw_fn = false;

    while i < n {
        let b = bytes[i];
        match state {
            LexState::LineComment => {
                if b == b'\n' {
                    state = LexState::Normal;
                }
                i += 1;
            }
            LexState::BlockComment(depth) => {
                if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
                    state = LexState::BlockComment(depth + 1);
                    i += 2;
                } else if b == b'*' && i + 1 < n && bytes[i + 1] == b'/' {
                    state = if depth <= 1 {
                        LexState::Normal
                    } else {
                        LexState::BlockComment(depth - 1)
                    };
                    i += 2;
                } else {
                    i += 1;
                }
            }
            LexState::Str => {
                if b == b'\\' {
                    i += 2;
                } else if b == b'"' {
                    state = LexState::Normal;
                    i += 1;
                } else {
                    i += 1;
                }
            }
            LexState::Char => {
                if b == b'\\' {
                    i += 2;
                } else if b == b'\'' {
                    state = LexState::Normal;
                    i += 1;
                } else {
                    i += 1;
                }
            }
            LexState::RawStr(hashes) => {
                if b == b'"' {
                    let mut k = i + 1;
                    let mut count = 0;
                    while k < n && bytes[k] == b'#' && count < hashes {
                        count += 1;
                        k += 1;
                    }
                    if count == hashes {
                        state = LexState::Normal;
                        i = k;
                        continue;
                    }
                }
                i += 1;
            }
            LexState::Normal => {
                if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
                    state = LexState::LineComment;
                    i += 2;
                } else if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
                    state = LexState::BlockComment(1);
                    i += 2;
                } else if b == b'r' {
                    // Raw string literal: r"..." or r#"..."#
                    let mut k = i + 1;
                    let mut hashes = 0usize;
                    while k < n && bytes[k] == b'#' {
                        hashes += 1;
                        k += 1;
                    }
                    if k < n && bytes[k] == b'"' && (hashes > 0 || (i + 1 < n && bytes[i + 1] == b'"')) {
                        state = LexState::RawStr(hashes);
                        i = k + 1;
                    } else {
                        i += 1;
                    }
                } else if b == b'"' {
                    state = LexState::Str;
                    i += 1;
                } else if b == b'\'' {
                    // Lifetime or char literal. A char literal closes within a
                    // few bytes ('x' or '\n'); otherwise treat as lifetime.
                    let mut is_char = false;
                    if i + 2 < n {
                        if bytes[i + 1] == b'\\' {
                            if let Some(end) = code[i + 2..].find('\'') {
                                if end <= 8 {
                                    is_char = true;
                                }
                            }
                        } else if bytes[i + 2] == b'\'' {
                            is_char = true;
                        }
                    }
                    if is_char {
                        state = LexState::Char;
                    }
                    i += 1;
                } else if b.is_ascii_alphabetic() || b == b'_' {
                    let start = i;
                    while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                        i += 1;
                    }
                    let ident = &code[start..i];
                    if ident == "fn" {
                        just_saw_fn = true;
                    } else {
                        if just_saw_fn {
                            if ident == "main" && brace_depth == 0 && main_span.is_none() {
                                main_span = Some((start, i));
                            }
                            just_saw_fn = false;
                        }
                    }
                } else {
                    if b == b'{' {
                        brace_depth += 1;
                    } else if b == b'}' {
                        brace_depth -= 1;
                    }
                    if !b.is_ascii_whitespace() && b != b'/' {
                        just_saw_fn = false;
                    }
                    i += 1;
                }
            }
        }
    }

    let Some((start, end)) = main_span else {
        return Err(
            "No top-level `fn main()` was found. Every farm program needs a `fn main() { ... }` entry point."
                .to_string(),
        );
    };
    let mut transformed = String::with_capacity(code.len() + 96);
    transformed.push_str(&code[..start]);
    transformed.push_str("__farm_user_entry");
    transformed.push_str(&code[end..]);
    if !transformed.ends_with('\n') {
        transformed.push('\n');
    }
    transformed.push_str("\nfn main() {\n    farm::run_program(__farm_user_entry);\n}\n");
    Ok(transformed)
}

// ---------------------------------------------------------------------------
// Diagnostics parsing
// ---------------------------------------------------------------------------

fn parse_rustc_json(raw: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let level = v.get("level").and_then(|x| x.as_str()).unwrap_or("");
        if level != "error" && level != "warning" {
            continue;
        }
        let message = v
            .get("message")
            .and_then(|x| x.as_str())
            .unwrap_or("Unknown compiler diagnostic")
            .to_string();
        let code = v
            .get("code")
            .and_then(|c| c.get("code"))
            .and_then(|x| x.as_str())
            .map(|x| x.to_string());
        let rendered = v
            .get("rendered")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let mut line_no = None;
        let mut col = None;
        let mut end_line = None;
        let mut end_col = None;
        if let Some(spans) = v.get("spans").and_then(|x| x.as_array()) {
            let mut best = None;
            for s in spans {
                let is_primary = s.get("is_primary").and_then(|x| x.as_bool()).unwrap_or(false);
                let file = s.get("file_name").and_then(|x| x.as_str()).unwrap_or("");
                if is_primary && (file.ends_with("main.rs") || file.is_empty()) {
                    best = Some(s);
                    break;
                }
            }
            if best.is_none() {
                best = spans.first();
            }
            if let Some(s) = best {
                line_no = s.get("line_start").and_then(|x| x.as_u64()).map(|x| x as u32);
                col = s.get("column_start").and_then(|x| x.as_u64()).map(|x| x as u32);
                end_line = s.get("line_end").and_then(|x| x.as_u64()).map(|x| x as u32);
                end_col = s.get("column_end").and_then(|x| x.as_u64()).map(|x| x as u32);
            }
        }
        let rendered = if rendered.trim().is_empty() {
            if let (Some(l), Some(c)) = (line_no, col) {
                format!("{}:{}:{}: {}: {}", level, l, c, level, message)
            } else {
                format!("{}: {}", level, message)
            }
        } else {
            rendered
        };
        out.push(Diagnostic {
            level: level.to_string(),
            code,
            message,
            line: line_no,
            column: col,
            end_line,
            end_column: end_col,
            rendered,
        });
    }
    // Errors first, preserving compiler order inside each group.
    out.sort_by_key(|d| if d.level == "error" { 0 } else { 1 });
    out
}

fn compact_error(raw: &str) -> String {
    let diagnostics = parse_rustc_json(raw);
    if let Some(d) = diagnostics.iter().find(|d| d.level == "error") {
        if let (Some(l), Some(c)) = (d.line, d.column) {
            return format!("main.rs:{}:{}: {}", l, c, d.message);
        }
        return d.message.clone();
    }
    let trimmed: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).take(8).collect();
    if trimmed.is_empty() {
        "rustc failed without a diagnostic".to_string()
    } else {
        trimmed.join("\n")
    }
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

async fn catalog_handler() -> Json<Value> {
    Json(serde_json::to_value(economy::catalog()).unwrap_or(Value::Null))
}

async fn new_game_handler() -> Json<Value> {
    Json(json!({ "ok": true, "state": economy::new_game(0) }))
}

async fn unlock_handler(State(_st): State<AppState>, Json(req): Json<UnlockRequest>) -> Json<Value> {
    let mut state = req.state;
    if !state.is_valid() {
        return Json(json!({ "ok": false, "error": "The farm state was malformed. Reset the farm and try again." }));
    }
    match economy::purchase(&mut state, req.tech) {
        Ok(cost) => Json(json!({ "ok": true, "state": state, "cost": cost })),
        Err(error) => Json(json!({ "ok": false, "error": error })),
    }
}

const MAX_STREAM: u64 = 1024 * 1024;
const MAX_RESULT: u64 = 64 * 1024 * 1024;

fn diagnostic(message: String) -> Vec<Diagnostic> {
    vec![Diagnostic {
        level: "error".into(), code: None, line: None, column: None,
        end_line: None, end_column: None, rendered: format!("error: {message}"), message,
    }]
}

// An interrupted or failed job must never leave executable artifacts in a shared
// cache. Each run owns a private directory and removes it when the future drops.
struct JobDir(PathBuf);
impl JobDir {
    fn create(root: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(root)?;
        let root = root.canonicalize()?;
        for _ in 0..16 {
            let nonce = NONCE.fetch_add(1, Ordering::Relaxed);
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
            let path = root.join(format!("job-{}-{stamp}-{nonce}", std::process::id()));
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "could not allocate private job directory"))
    }
}
impl Drop for JobDir {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

async fn read_limited<R: AsyncRead + Unpin>(reader: R, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    reader.take(limit + 1).read_to_end(&mut data).await?;
    if data.len() as u64 > limit {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "output exceeded its size limit"));
    }
    Ok(data)
}

async fn bounded_output(mut child: tokio::process::Child) -> std::io::Result<std::process::Output> {
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let (status, stdout, stderr) = tokio::try_join!(
        child.wait(), read_limited(stdout, MAX_STREAM), read_limited(stderr, MAX_STREAM)
    )?;
    Ok(std::process::Output { status, stdout, stderr })
}

async fn compile_user_code(
    st: &AppState,
    build_dir: &Path,
    transformed: &str,
) -> Result<PathBuf, Vec<Diagnostic>> {
    let bin = build_dir.join("farm_program");
    let src = build_dir.join("main.rs");
    if let Err(e) = tokio::fs::write(&src, transformed).await {
        return Err(vec![Diagnostic {
            level: "error".into(),
            code: None,
            message: format!("Could not write source file: {e}"),
            line: None,
            column: None,
            end_line: None,
            end_column: None,
            rendered: format!("error: could not write source file: {e}"),
        }]);
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o700);
    }
    options.open(&bin).map_err(|e| diagnostic(format!("Could not prepare executable: {e}")))?;
    let mut cmd = sandbox::compile(&st.rlib, build_dir).map_err(diagnostic)?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Err(vec![Diagnostic {
                level: "error".into(),
            code: None,
                message: format!("Could not start rustc: {e}"),
                line: None,
                column: None,
                end_line: None,
                end_column: None,
                rendered: format!("error: could not start rustc: {e}"),
            }]);
        }
    };
    let output = match tokio::time::timeout(COMPILE_TIMEOUT, bounded_output(child)).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => {
            return Err(vec![Diagnostic {
                level: "error".into(),
            code: None,
                message: format!("rustc failed to run: {e}"),
                line: None,
                column: None,
                end_line: None,
                end_column: None,
                rendered: format!("error: rustc failed to run: {e}"),
            }]);
        }
        Err(_) => {
            return Err(vec![Diagnostic {
                level: "error".into(),
            code: None,
                message: "Compilation timed out after 40 seconds.".into(),
                line: None,
                column: None,
                end_line: None,
                end_column: None,
                rendered: "error: compilation timed out after 40 seconds".into(),
            }]);
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stderr}\n{stdout}");
    if output.status.success() && std::fs::symlink_metadata(&bin).is_ok_and(|m| m.file_type().is_file() && m.len() > 0) {
        return Ok(bin);
    }
    let mut diagnostics = parse_rustc_json(&combined);
    let src_str = src.display().to_string();
    for d in diagnostics.iter_mut() {
        d.rendered = d.rendered.replace(&src_str, "main.rs").replace("/main.rs", "main.rs");
        d.message = d.message.replace(&src_str, "main.rs").replace("/main.rs", "main.rs");
    }
    if diagnostics.iter().any(|d| d.level == "error") {
        Err(diagnostics)
    } else {
        Err(vec![Diagnostic {
            level: "error".into(),
            code: None,
            message: compact_error(&combined),
            line: None,
            column: None,
            end_line: None,
            end_column: None,
            rendered: compact_error(&combined),
        }])
    }
}

/// Replaces our cache directory prefix in compiler/runtime output. The path
/// can legitimately contain spaces (workspace folder names), so we substitute
/// the exact cache root instead of guessing where a path token begins.
/// Every stripped line is prefixed with `stderr` so nothing is silently lost.
fn sanitize_stderr(stderr: &str, cache_root: &Path) -> String {
    let root = cache_root.to_string_lossy();
    let root: &str = root.trim_end_matches('/');
    if root.is_empty() {
        return stderr.to_string();
    }
    stderr
        .lines()
        .map(|line| match line.find(root) {
            Some(idx) => format!("{}…{}", &line[..idx], &line[idx + root.len()..]),
            None => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Shortens a panic path for the headline message: keeps "thread … panicked at"
/// and the trailing part of the location after the cache directory.
fn short_panic_location(panic_line: &str, cache_root: &Path) -> String {
    let root = cache_root.to_string_lossy();
    let root: &str = root.trim_end_matches('/');
    let shortened = if !root.is_empty() {
        panic_line
            .find(root)
            .map(|idx| format!("…{}", &panic_line[idx + root.len()..]))
    } else {
        None
    };
    let raw = shortened.unwrap_or_else(|| {
        panic_line
            .rsplit(' ')
            .next()
            .unwrap_or("")
            .to_string()
    });
    raw.trim_end_matches(':').to_string()
}

async fn run_handler(State(st): State<AppState>, Json(req): Json<RunRequest>) -> Json<Value> {
    run_request(&st, req).await
}

/// Direct runner for the native desktop client. No listening socket or browser.
#[derive(Clone)]
pub struct LocalRunner { state: AppState }
impl LocalRunner {
    pub fn new(options: ServerOptions) -> Self {
        Self { state: AppState {
            rlib: options.rlib, cache_root: options.cache_root, web_dist: options.web_dist,
            run_lock: std::sync::Arc::new(Mutex::new(())),
        } }
    }
    pub async fn run(&self, code: String, state: GameState) -> Value {
        run_request(&self.state, RunRequest { code, state }).await.0
    }
}

async fn run_request(st: &AppState, req: RunRequest) -> Json<Value> {
    if req.code.len() > 200_000 {
        return Json(json!({ "ok": false, "phase": "compile", "message": "Source file is too large (200 KB limit).", "diagnostics": [], "raw": "" }));
    }
    let state = req.state;
    if !state.is_valid() {
        return Json(json!({ "ok": false, "phase": "runtime", "message": "The farm state was malformed. Reset the farm and try again." }));
    }
    if !st.rlib.exists() {
        return Json(json!({
            "ok": false, "phase": "compile",
            "message": "Runtime library is missing. Run `cargo build --release -p farm` first.",
            "diagnostics": [], "raw": ""
        }));
    }
    let transformed = match wrap_user_code(&req.code) {
        Ok(t) => t,
        Err(msg) => {
            let diagnostic = Diagnostic {
                level: "error".into(),
            code: None,
                message: msg.clone(),
                line: None,
                column: None,
                end_line: None,
                end_column: None,
                rendered: format!("error: {msg}"),
            };
            return Json(json!({ "ok": false, "phase": "compile", "message": "Compilation failed", "diagnostics": [diagnostic], "raw": msg }));
        }
    };
    // Reject overlapping requests instead of queueing unbounded compiler work.
    let Ok(_guard) = st.run_lock.try_lock() else {
        return Json(json!({"ok": false, "phase": "runtime", "message": "A shift is already running."}));
    };
    let job = match JobDir::create(&st.cache_root) {
        Ok(job) => job,
        Err(e) => return Json(json!({"ok": false, "phase": "compile", "message": format!("Could not create private job: {e}")})),
    };
    let build_dir = job.0.join("build");
    let tmp_dir = job.0.join("run");
    if let Err(e) = std::fs::create_dir(&build_dir).and_then(|_| std::fs::create_dir(&tmp_dir)) {
        return Json(json!({"ok": false, "phase": "compile", "message": format!("Could not create job directories: {e}")}));
    }
    let start_compile = std::time::Instant::now();
    let binary = {
        match compile_user_code(st, &build_dir, &transformed).await {
            Ok(bin) => bin,
            Err(diagnostics) => {
                let raw = diagnostics.iter().map(|d| d.rendered.clone()).collect::<Vec<_>>().join("\n");
                return Json(json!({
                    "ok": false, "phase": "compile",
                    "message": "Compilation failed",
                    "diagnostics": diagnostics,
                    "raw": raw,
                    "compile_ms": start_compile.elapsed().as_millis() as u64,
                }));
            }
        }
    };
    let compile_ms = start_compile.elapsed().as_millis() as u64;

    let state_path = tmp_dir.join("state.json");
    let result_path = tmp_dir.join("result.json");
    let state_json = match serde_json::to_string(&state) {
        Ok(s) => s,
        Err(e) => return Json(json!({ "ok": false, "phase": "runtime", "message": format!("Could not serialize farm state: {e}") })),
    };
    if let Err(e) = tokio::fs::write(&state_path, state_json).await {
        return Json(json!({ "ok": false, "phase": "runtime", "message": format!("Could not write state file: {e}") }));
    }
    if let Err(e) = tokio::fs::File::create(&result_path).await {
        return Json(json!({"ok": false, "phase": "runtime", "message": format!("Could not create result file: {e}")}));
    }
    let mut cmd = match sandbox::run(&binary, &tmp_dir) {
        Ok(cmd) => cmd,
        Err(e) => return Json(json!({"ok": false, "phase": "runtime", "message": e})),
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            cleanup(&state_path, &result_path).await;
            return Json(json!({ "ok": false, "phase": "runtime", "message": format!("Could not start compiled program: {e}") }));
        }
    };
    let start_run = std::time::Instant::now();
    let output = match tokio::time::timeout(RUN_TIMEOUT, bounded_output(child)).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => {
            cleanup(&state_path, &result_path).await;
            return Json(json!({ "ok": false, "phase": "runtime", "message": format!("Program failed: {e}") }));
        }
        Err(_) => {
            cleanup(&state_path, &result_path).await;
            return Json(json!({
                "ok": false, "phase": "runtime",
                "message": "Your program timed out: it never yielded back to the farm. Infinite loops need to call a farm action or sensor (and `loop {}` alone never ends).",
                "stderr": ""
            }));
        }
    };
    let run_ms = start_run.elapsed().as_millis() as u64;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let cache_root = st.cache_root.clone();
    let stderr = sanitize_stderr(&String::from_utf8_lossy(&output.stderr), &cache_root);
    if !output.status.success() || !result_path.exists() {
        cleanup(&state_path, &result_path).await;
        let mut message = "Your program stopped with a runtime error.".to_string();
        let mut err_lines = stderr.lines();
        if let Some(panic_line) = err_lines.find(|l| l.contains("panicked at")) {
            let location = short_panic_location(panic_line, &cache_root);
            let detail = err_lines.next().unwrap_or("").trim();
            let where_ = if location.is_empty() { String::new() } else { format!(" at {location}") };
            if detail.is_empty() {
                message = format!("Your program panicked{where_}.");
            } else {
                message = format!("Your program panicked{where_}: {detail}");
            }
        }
        return Json(json!({
            "ok": false, "phase": "runtime",
            "message": message,
            "stdout": stdout,
            "stderr": stderr,
            "exit_code": output.status.code(),
            "run_ms": run_ms,
            "compile_ms": compile_ms,
        }));
    }
    // Never follow a symlink produced by player code into the host filesystem.
    let result_bytes = async {
        let meta = tokio::fs::symlink_metadata(&result_path).await?;
        if !meta.file_type().is_file() || meta.len() > MAX_RESULT {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid result file"));
        }
        read_limited(tokio::fs::File::open(&result_path).await?, MAX_RESULT).await
    }.await;
    cleanup(&state_path, &result_path).await;
    let result_bytes = match result_bytes {
        Ok(bytes) => bytes,
        Err(e) => return Json(json!({"ok": false, "phase": "runtime", "message": format!("Invalid runtime result: {e}")})),
    };
    match serde_json::from_slice::<RunOutput>(&result_bytes) {
        Ok(result) if valid_run(&result, &state) => Json(json!({
            "ok": true,
            "result": result,
            "stdout": stdout,
            "stderr": stderr,
            "compile_ms": compile_ms,
            "run_ms": run_ms,
        })),
        Ok(_) => Json(json!({"ok": false, "phase": "runtime", "message": "Runtime returned a malformed farm state."})),
        Err(e) => {
            Json(json!({ "ok": false, "phase": "runtime", "message": format!("Runtime returned an unreadable result: {e}"), "stderr": stderr }))
        }
    }
}

fn valid_run(result: &RunOutput, start: &GameState) -> bool {
    let meta = &result.meta;
    result.state.is_valid()
        && meta.time_start.is_finite() && meta.time_end.is_finite()
        && (meta.time_start - start.time).abs() < 0.001
        && meta.time_end >= meta.time_start
        && meta.time_end <= meta.time_start + farm::types::SHIFT_SECONDS + 0.001
        && (result.state.time - meta.time_end).abs() < 0.001
        && result.events.len() <= farm::types::MAX_EVENTS + 2048
        && result.trace.len() <= farm::types::MAX_TRACE + 512
        && result.events.iter().all(|e| e.t.is_finite()
            && e.t >= meta.time_start - 0.001 && e.t <= meta.time_end + 0.001
            && e.x < 32 && e.y < 32
            && e.snapshot.as_ref().map_or(true, GameState::is_valid)
            && e.patches.iter().all(|p| p.i < 1024)
            && e.unlock.as_ref().map_or(true, |u| u.level <= economy::max_level(u.tech)))
}

// Reject DNS rebinding: the legacy server must never accept an arbitrary
// externally controlled Host header, even when it resolves to loopback.
async fn local_host(req: Request, next: Next) -> Response {
    let allowed = req.headers().get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<axum::http::uri::Authority>().ok())
        .is_some_and(|a| matches!(a.host(), "127.0.0.1" | "localhost" | "[::1]"));
    if !allowed { return StatusCode::FORBIDDEN.into_response(); }
    next.run(req).await
}

async fn cleanup(a: &Path, b: &Path) {
    let _ = tokio::fs::remove_file(a).await;
    let _ = tokio::fs::remove_file(b).await;
}

// ---------------------------------------------------------------------------
// Static file serving for the built frontend
// ---------------------------------------------------------------------------

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" => "text/plain; charset=utf-8",
        "map" => "application/json",
        _ => "application/octet-stream",
    }
}

async fn index_handler(State(st): State<AppState>) -> Response {
    serve_static(&st.web_dist, "").await
}

async fn static_handler(State(st): State<AppState>, AxumPath(path): AxumPath<String>) -> Response {
    serve_static(&st.web_dist, &path).await
}

async fn serve_static(dist: &Path, path: &str) -> Response {
    if !dist.exists() {
        return (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            Body::from("Frontend build not found. Run `npm run build` inside web/ or use the Vite dev server."),
        )
            .into_response();
    }
    let clean = path.trim_start_matches('/');
    if clean.contains("..") || clean.contains('\\') || clean.contains(':') {
        return (StatusCode::BAD_REQUEST, Body::from("bad path")).into_response();
    }
    let mut file = dist.join(clean);
    if clean.is_empty() || !file.exists() || file.is_dir() {
        let index = dist.join("index.html");
        if !index.exists() {
            return (StatusCode::NOT_FOUND, Body::from("index.html missing")).into_response();
        }
        file = index;
    }
    let Ok(root) = tokio::fs::canonicalize(dist).await else { return StatusCode::NOT_FOUND.into_response(); };
    let Ok(file) = tokio::fs::canonicalize(file).await else { return StatusCode::NOT_FOUND.into_response(); };
    if !file.starts_with(root) { return StatusCode::FORBIDDEN.into_response(); }
    match tokio::fs::read(&file).await {
        Ok(bytes) => {
            let ct = content_type(&file);
            let cache = if file.ends_with("index.html") {
                "no-cache"
            } else {
                "public, max-age=31536000, immutable"
            };
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, ct)
                .header(header::CACHE_CONTROL, cache)
                .body(Body::from(bytes))
                .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, Body::from("error")).into_response())
        }
        Err(_) => (StatusCode::NOT_FOUND, Body::from("not found")).into_response(),
    }
}

/// Configuration for an embedded farm server. `port = 0` asks the OS for a
/// free localhost port.
#[derive(Clone, Debug)]
pub struct ServerOptions {
    pub port: u16,
    pub rlib: PathBuf,
    pub cache_root: PathBuf,
    pub web_dist: PathBuf,
    pub quiet: bool,
}

impl ServerOptions {
    /// Reads `PORT`, `FARM_RLIB`, `FARM_CACHE_DIR`, `FARM_WEB_DIST` and
    /// `FARM_ROOT` from the environment, falling back to the repository layout.
    pub fn from_env(port: Option<u16>) -> Self {
        let root = workspace_root();
        let rlib = resolve_rlib();
        let cache_root = std::env::var("FARM_CACHE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| root.join(".farm-cache"));
        let web_dist = std::env::var("FARM_WEB_DIST")
            .map(PathBuf::from)
            .unwrap_or_else(|_| root.join("web/dist"));
        let port = port
            .or_else(|| std::env::var("PORT").ok().and_then(|p| p.parse::<u16>().ok()))
            .unwrap_or(8787);
        Self {
            port,
            rlib,
            cache_root,
            web_dist,
            quiet: false,
        }
    }
}

/// A running embedded Axum server on a background thread.
pub struct RunningServer {
    port: u16,
    handle: std::thread::JoinHandle<()>,
}

impl RunningServer {
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Blocks the caller until the server thread stops.
    pub fn join(self) {
        let _ = self.handle.join();
    }
}

/// Starts the farm HTTP server on `127.0.0.1` in a background thread. Returns
/// once the listener is bound, so the returned port is immediately usable.
pub fn start(options: ServerOptions) -> Result<RunningServer, String> {
    let (tx, rx) = std::sync::mpsc::channel::<Result<u16, String>>();
    let opts = options.clone();
    let handle = std::thread::Builder::new()
        .name("farm-http".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(Err(format!("could not start tokio runtime: {e}")));
                    return;
                }
            };
            rt.block_on(async move {
                let addr = std::net::SocketAddr::from(([127, 0, 0, 1], opts.port));
                let listener = match tokio::net::TcpListener::bind(addr).await {
                    Ok(l) => l,
                    Err(e) => {
                        let _ = tx.send(Err(format!("Could not bind {addr}: {e}")));
                        return;
                    }
                };
                let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(opts.port);
                if !opts.quiet {
                    println!("The Farmer Was Rewritten server");
                    println!("  runtime rlib : {}", opts.rlib.display());
                    println!("  web dist     : {}", opts.web_dist.display());
                    println!("  listening    : http://127.0.0.1:{actual_port}");
                }
                let _ = tx.send(Ok(actual_port));
                let state = AppState {
                    rlib: opts.rlib.clone(),
                    cache_root: opts.cache_root.clone(),
                    web_dist: opts.web_dist.clone(),
                    run_lock: std::sync::Arc::new(Mutex::new(())),
                };
                let app = Router::new()
                    .route("/api/catalog", get(catalog_handler))
                    .route("/api/new-game", get(new_game_handler))
                    .route("/api/unlock", post(unlock_handler))
                    .route("/api/run", post(run_handler))
                    .route("/api/health", get(|| async { Json(json!({ "ok": true })) }))
                    .route("/", get(index_handler))
                    .route("/{*path}", get(static_handler))
                    .with_state(state)
                    .layer(middleware::from_fn(local_host));
                if let Err(e) = axum::serve(listener, app).await {
                    eprintln!("server error: {e}");
                }
            });
        })
        .map_err(|e| format!("could not start server thread: {e}"))?;
    let port = match rx.recv() {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => return Err(e),
        Err(_) => return Err("server thread stopped before binding".to_string()),
    };
    Ok(RunningServer { port, handle })
}
