// Background workflow system. Workflows run the CLI binary as a subprocess so
// they have their own context and don't write to the foreground TUI's stdout.
// A scheduler thread (start_scheduler) calls tick() every second so due
// workflows start while the user is idle; the REPL also ticks at each prompt
// and drains the completion notices queued by the thread. Up to
// `max_concurrent_workflows` (default 2) run at once, and every run's
// stdout/stderr is written to ~/.buildwithnexus/workflows/<id>.log so
// `/workflows i<id>` can show it after a restart.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq)]
pub enum WorkflowStatus {
    Pending,
    Running,
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum WorkflowKind {
    Once,
    // Repeat with `interval_secs` between the end of one run and start of next.
    Loop { interval_secs: u64 },
    // One-shot, fires when wall clock >= fire_at_ms.
    Scheduled { fire_at_ms: u64 },
}

#[derive(Debug)]
pub struct Workflow {
    pub id: usize,
    pub task: String,
    pub kind: WorkflowKind,
    pub status: WorkflowStatus,
    pub output: Vec<String>,
    pub created_ms: u64,
    pub started_ms: Option<u64>,
    pub finished_ms: Option<u64>,
    pub iteration: u32,
    pub next_fire_ms: Option<u64>, // for Loop: when the next iteration fires
}

struct ActiveProcess {
    id: usize,
    child: Child,
    output_buf: Arc<Mutex<Vec<String>>>,
}

struct Manager {
    workflows: Vec<Workflow>,
    next_id: usize,
    active: Vec<ActiveProcess>,
}

fn manager() -> &'static Mutex<Manager> {
    static M: OnceLock<Mutex<Manager>> = OnceLock::new();
    M.get_or_init(|| {
        Mutex::new(Manager {
            workflows: Vec::new(),
            next_id: 1,
            active: Vec::new(),
        })
    })
}

// ── session context ───────────────────────────────────────────────────────────
// A background run is a child `run --json` process. Left alone it would read
// settings.json and could run under a looser permission or another model than
// the session that scheduled it (a read-only session's workflow editing files
// in auto). The session's live permission, provider and model travel on its
// command line instead.

/// What a background run inherits from the session that scheduled it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionContext {
    pub permission: String,
    pub provider: String,
    pub model: String,
    pub base_url: String,
}

static CONTEXT: Mutex<Option<SessionContext>> = Mutex::new(None);

/// Records the provider, model, endpoint and permission the session started
/// with (after command-line flags).
pub fn set_launch(provider: &str, model: &str, base_url: &str, permission: &str) {
    if let Ok(mut c) = CONTEXT.lock() {
        *c = Some(SessionContext {
            permission: permission.to_string(),
            provider: provider.to_string(),
            model: model.to_string(),
            base_url: base_url.to_string(),
        });
    }
}

/// Keeps the context in step with the session: /permissions and /model
/// change these mid-session. A new endpoint means /model switched provider,
/// and saved it, so the provider is read back from the settings.
pub fn update_live(permission: &str, model: &str, base_url: &str) {
    let Ok(mut c) = CONTEXT.lock() else {
        return;
    };
    let ctx = c.get_or_insert_with(SessionContext::default);
    if ctx.base_url != base_url {
        if let Some(s) = crate::config::load_settings() {
            ctx.provider = s.provider;
        }
        ctx.base_url = base_url.to_string();
    }
    ctx.permission = permission.to_string();
    ctx.model = model.to_string();
}

fn context() -> Option<SessionContext> {
    CONTEXT.lock().ok().and_then(|c| c.clone())
}

/// The child's command line: the session's permission, provider and model,
/// the folders added with --add-dir, then the task after `--` so a task
/// like "--permission auto …" stays text. The child runs in the session's
/// folder and reads the same settings files, where /model saves the
/// endpoint it switches to.
/// The arguments a child run of this session gets for `task`: its
/// permission, model and endpoint, and the session's policy to narrow to.
pub(crate) fn session_child_args(task: &str) -> Vec<String> {
    child_args(context().as_ref(), task)
}

pub(crate) fn child_args(ctx: Option<&SessionContext>, task: &str) -> Vec<String> {
    let mut args = vec!["run".to_string(), "--json".to_string()];
    if let Some(c) = ctx {
        for (flag, value) in [
            ("--permission-mode", &c.permission),
            ("--provider", &c.provider),
            ("--model", &c.model),
            ("--base-url", &c.base_url),
        ] {
            if !value.is_empty() {
                args.push(format!("{flag}={value}"));
            }
        }
    }
    args.extend(crate::workdirs::child_args());
    // Everything else that limits the session (sandbox, network, exposed
    // stores, the hosts the user named, the untrusted mark), as one value
    // the child can only narrow to (roadmap 2.3).
    let perm = ctx
        .and_then(|c| crate::agent::parse_permission(&c.permission).ok())
        .unwrap_or(crate::agent::Permission::ReadOnly);
    let policy =
        crate::policy::Policy::current(perm).child(&crate::policy::ChildRequest::default());
    args.push(format!("--inherit-policy={}", policy.encode()));
    args.push("--".to_string());
    args.push(task.to_string());
    args
}

/// What scheduling a workflow in this session means, when it is not the
/// obvious: a background run has no terminal, so it cannot answer an
/// approval prompt.
pub fn schedule_warning(id: usize) -> Option<String> {
    let perm = context()?.permission;
    let why = match perm.as_str() {
        "auto" | "" => return None,
        "readonly" => "this is a read-only session — the background run can read but not change anything".to_string(),
        "accept-edits" => "background runs cannot ask for approval — commands will be blocked (permission: accept-edits)".to_string(),
        other => format!("background runs cannot ask for approval — edits will be blocked (permission: {other})"),
    };
    Some(format!("  ⚠ workflow #{id}: {why}"))
}

// ── concurrency limit ─────────────────────────────────────────────────────────
pub const DEFAULT_MAX_CONCURRENT: usize = 2;
static MAX_CONCURRENT: AtomicUsize = AtomicUsize::new(DEFAULT_MAX_CONCURRENT);

/// Sets how many workflows may run at once (`max_concurrent_workflows`);
/// zero is treated as one so the queue can never stall.
pub fn set_max_concurrent(n: usize) {
    MAX_CONCURRENT.store(n.max(1), Ordering::Relaxed);
}

pub fn max_concurrent() -> usize {
    MAX_CONCURRENT.load(Ordering::Relaxed)
}

// ── completion notices ────────────────────────────────────────────────────────
// The scheduler thread must not draw on the TUI while the user is typing at
// the prompt, so notices it produces are queued and shown at the next prompt.
fn notices() -> &'static Mutex<Vec<String>> {
    static N: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    N.get_or_init(|| Mutex::new(Vec::new()))
}

/// Notices queued by the scheduler thread since the last call.
pub fn take_notices() -> Vec<String> {
    let mut n = notices().lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *n)
}

/// Starts the background scheduler: ticks once a second so due workflows
/// start (and finished ones are collected) while the REPL waits for input.
/// Idempotent — a second call is a no-op.
pub fn start_scheduler() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        thread::spawn(|| loop {
            thread::sleep(Duration::from_secs(1));
            let produced = tick();
            if !produced.is_empty() {
                if let Ok(mut n) = notices().lock() {
                    n.extend(produced);
                }
            }
        });
    });
}

// ── run logs ──────────────────────────────────────────────────────────────────
#[cfg(not(test))]
fn log_dir() -> PathBuf {
    crate::config::home().join("workflows")
}

#[cfg(test)]
fn log_dir() -> PathBuf {
    std::env::temp_dir().join(format!("bwn-workflow-logs-test-{}", std::process::id()))
}

fn log_path(id: usize) -> PathBuf {
    log_dir().join(format!("{id}.log"))
}

// Persist a finished run's captured stdout/stderr. Loop iterations append so
// the history of a repeating workflow survives; the header separates runs.
fn write_log(wf: &Workflow, lines: &[String]) {
    let dir = log_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut body = format!(
        "# workflow #{} iteration {} [{}] {}\n",
        wf.id,
        wf.iteration,
        status_label(&wf.status),
        wf.task
    );
    for l in lines {
        body.push_str(l);
        body.push('\n');
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path(wf.id))
    {
        use std::io::Write;
        let _ = f.write_all(body.as_bytes());
    }
}

// Ids never collide with an earlier session's logs: start numbering past the
// highest `<id>.log` on disk.
fn highest_logged_id() -> usize {
    std::fs::read_dir(log_dir())
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    e.path()
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .and_then(|s| s.parse::<usize>().ok())
                })
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

// ── persistence ───────────────────────────────────────────────────────────────
// Pending /schedule and /loop workflows used to live only in process memory:
// quit, crash, or /resume and they vanished silently. They now persist to
// workflows.json on every mutation and are restored at interactive startup.
//
// Only the interactive REPL enables persistence (restore() flips the flag).
// Workflow runs are subprocesses of this same binary — if they also wrote the
// store file, every child would clobber the parent's queue.
static PERSIST: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize)]
struct PersistedWorkflow {
    task: String,
    kind: WorkflowKind,
    iteration: u32,
    next_fire_ms: Option<u64>,
    // The folder the workflow was scheduled in: a run starts in the folder of
    // the session that holds it, so another project must not pick it up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cwd: Option<String>,
    // The session holding it. Another live session's entries are left alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<u32>,
}

fn here() -> String {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    std::fs::canonicalize(&cwd)
        .unwrap_or(cwd)
        .display()
        .to_string()
}

fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // Signal 0 only asks whether the process exists. EPERM means it does.
        i32::try_from(pid).is_ok_and(|p| {
            p > 0
                && (unsafe { libc::kill(p, 0) } == 0
                    || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
        })
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

// Entries in the store this session must write back untouched: another
// folder's, and another live session's in this folder.
fn foreign(p: &PersistedWorkflow, here: &str) -> bool {
    let me = std::process::id();
    match (&p.cwd, p.owner) {
        (_, Some(o)) if o == me => false,
        (Some(c), _) if c != here => true,
        (_, Some(o)) => alive(o),
        _ => false,
    }
}

fn read_store(path: &std::path::Path) -> Vec<PersistedWorkflow> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

// Held across a read-change-write of the store so two sessions saving at once
// keep each other's entries. A holder that died is waited out, not obeyed.
struct StoreLock(PathBuf);

impl StoreLock {
    fn take(store: &std::path::Path) -> StoreLock {
        let path = store.with_extension("lock");
        for _ in 0..100 {
            if std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .is_ok()
            {
                break;
            }
            let stale = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > Duration::from_secs(5));
            if stale {
                let _ = std::fs::remove_file(&path);
            } else {
                thread::sleep(Duration::from_millis(10));
            }
        }
        StoreLock(path)
    }
}

impl Drop for StoreLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(not(test))]
fn store_path() -> PathBuf {
    crate::config::home().join("workflows.json")
}

#[cfg(test)]
fn store_path() -> PathBuf {
    std::env::temp_dir().join(format!("bwn-workflows-test-{}.json", std::process::id()))
}

// Atomic write (temp + rename), same discipline as session saves. An empty
// queue removes the file so stale state can't outlive its workflows.
fn save_pending_locked(m: &Manager) {
    if !PERSIST.load(Ordering::Relaxed) {
        return;
    }
    let here = here();
    let path = store_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _lock = StoreLock::take(&path);
    let mut pending: Vec<PersistedWorkflow> = read_store(&path)
        .into_iter()
        .filter(|p| foreign(p, &here))
        .collect();
    pending.extend(
        m.workflows
            .iter()
            // Running counts as pending: the subprocess dies with this process,
            // so after a restart the run should fire again.
            .filter(|w| matches!(w.status, WorkflowStatus::Pending | WorkflowStatus::Running))
            .map(|w| PersistedWorkflow {
                task: w.task.clone(),
                kind: w.kind.clone(),
                iteration: w.iteration,
                next_fire_ms: w.next_fire_ms,
                cwd: Some(here.clone()),
                owner: Some(std::process::id()),
            }),
    );
    if pending.is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    if let Ok(body) = serde_json::to_string_pretty(&pending) {
        let _ = crate::config::atomic_write(&path, body.as_bytes(), crate::config::Perm::Default);
    }
}

/// Loads workflows saved by a previous session and enables persistence for
/// this one. Called once from the interactive REPL; returns how many pending
/// workflows were restored so the UI can say so out loud.
pub fn restore() -> usize {
    if PERSIST.swap(true, Ordering::Relaxed) {
        return 0; // already restored in this process
    }
    let mut m = manager().lock().unwrap_or_else(|e| e.into_inner());
    m.next_id = m.next_id.max(highest_logged_id() + 1);
    // This folder's entries whose session is gone; entries saved before the
    // folder was recorded have no folder to match and are taken as before.
    let here = here();
    let list = read_store(&store_path());
    let mut restored = 0;
    for p in list.into_iter().filter(|p| !foreign(p, &here)) {
        let id = m.next_id;
        m.next_id += 1;
        m.workflows.push(Workflow {
            id,
            task: p.task,
            kind: p.kind,
            status: WorkflowStatus::Pending,
            output: Vec::new(),
            created_ms: now_ms(),
            started_ms: None,
            finished_ms: None,
            iteration: p.iteration,
            next_fire_ms: p.next_fire_ms,
        });
        restored += 1;
    }
    save_pending_locked(&m);
    restored
}

/// The pending workflows, one line each (what a restore notice is about).
pub fn pending_tasks() -> Vec<String> {
    let m = manager().lock().unwrap_or_else(|e| e.into_inner());
    m.workflows
        .iter()
        .filter(|w| matches!(w.status, WorkflowStatus::Pending))
        .map(|w| format!("{:?} {}", w.kind, w.task))
        .collect()
}

// Human-readable label for a workflow kind.
pub fn kind_label(kind: &WorkflowKind) -> String {
    match kind {
        WorkflowKind::Once => "once".to_string(),
        WorkflowKind::Loop { interval_secs } => format!("loop {}s", interval_secs),
        WorkflowKind::Scheduled { fire_at_ms } => {
            let now = now_ms();
            if *fire_at_ms <= now {
                "scheduled (due)".to_string()
            } else {
                let secs = (*fire_at_ms - now) / 1000;
                format!("in {}s", secs)
            }
        }
    }
}

pub fn status_label(s: &WorkflowStatus) -> &'static str {
    match s {
        WorkflowStatus::Pending => "pending",
        WorkflowStatus::Running => "running",
        WorkflowStatus::Done => "done",
        WorkflowStatus::Failed(_) => "failed",
        WorkflowStatus::Cancelled => "cancelled",
    }
}

/// Add a workflow to the queue. Returns its ID.
pub fn enqueue(task: &str, kind: WorkflowKind) -> usize {
    let mut m = manager().lock().unwrap_or_else(|e| e.into_inner());
    let id = m.next_id;
    m.next_id += 1;
    let initial_status = match &kind {
        WorkflowKind::Scheduled { fire_at_ms } if *fire_at_ms > now_ms() => WorkflowStatus::Pending,
        WorkflowKind::Loop { .. } => WorkflowStatus::Pending,
        _ => WorkflowStatus::Pending,
    };
    m.workflows.push(Workflow {
        id,
        task: task.to_string(),
        kind,
        status: initial_status,
        output: Vec::new(),
        created_ms: now_ms(),
        started_ms: None,
        finished_ms: None,
        iteration: 0,
        next_fire_ms: None,
    });
    save_pending_locked(&m);
    drop(m);
    // Shown at the next prompt, right after the "scheduled" line. (Tests
    // share the notice queue, so they check schedule_warning directly.)
    #[cfg(not(test))]
    if let Some(w) = schedule_warning(id) {
        if let Ok(mut n) = notices().lock() {
            n.push(w);
        }
    }
    id
}

/// Cancel a workflow by ID. Kills the subprocess if running.
pub fn cancel(id: usize) -> bool {
    let mut m = manager().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(pos) = m.active.iter().position(|a| a.id == id) {
        let mut a = m.active.remove(pos);
        let _ = a.child.kill();
        drop(a.child);
    }
    if let Some(wf) = m.workflows.iter_mut().find(|w| w.id == id) {
        if matches!(wf.status, WorkflowStatus::Pending | WorkflowStatus::Running) {
            wf.status = WorkflowStatus::Cancelled;
            wf.finished_ms = Some(now_ms());
            save_pending_locked(&m);
            return true;
        }
    }
    false
}

/// Returns a summary snapshot (task, kind, status, id) for the /workflows panel.
pub struct WorkflowSnapshot {
    pub id: usize,
    pub task: String,
    pub kind_str: String,
    pub status_str: String,
    pub iteration: u32,
    pub elapsed_secs: Option<u64>,
    pub output_lines: usize,
    /// Why a failed run failed, in one sentence.
    pub reason: Option<String>,
}

pub fn snapshots() -> Vec<WorkflowSnapshot> {
    let m = manager().lock().unwrap_or_else(|e| e.into_inner());
    let now = now_ms();
    m.workflows
        .iter()
        .map(|w| {
            let elapsed_secs = w.started_ms.map(|s| (now - s) / 1000);
            WorkflowSnapshot {
                id: w.id,
                task: w.task.chars().take(60).collect(),
                kind_str: kind_label(&w.kind),
                status_str: status_label(&w.status).to_string(),
                iteration: w.iteration,
                elapsed_secs,
                output_lines: w.output.len(),
                reason: match &w.status {
                    WorkflowStatus::Failed(why) => Some(why.clone()),
                    _ => None,
                },
            }
        })
        .collect()
}

/// Returns the buffered output for a workflow (for inspect panel), falling
/// back to its on-disk log so runs from a previous session stay inspectable.
pub fn output(id: usize) -> Vec<String> {
    let in_memory = {
        let m = manager().lock().unwrap_or_else(|e| e.into_inner());
        m.workflows
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.output.clone())
            .unwrap_or_default()
    };
    if !in_memory.is_empty() {
        return in_memory;
    }
    std::fs::read_to_string(log_path(id))
        .map(|t| t.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// Clear completed/cancelled workflows older than the last N kept.
pub fn prune(keep: usize) {
    let mut m = manager().lock().unwrap_or_else(|e| e.into_inner());
    let done: Vec<usize> = m
        .workflows
        .iter()
        .enumerate()
        .filter(|(_, w)| {
            matches!(
                w.status,
                WorkflowStatus::Done | WorkflowStatus::Failed(_) | WorkflowStatus::Cancelled
            )
        })
        .map(|(i, _)| i)
        .collect();
    if done.len() > keep {
        let to_remove = &done[..done.len() - keep];
        // Remove in reverse order so indices stay valid.
        for &i in to_remove.iter().rev() {
            m.workflows.remove(i);
        }
    }
}

// A pending workflow whose schedule has come due.
fn is_due(w: &Workflow, now: u64) -> bool {
    if !matches!(w.status, WorkflowStatus::Pending) {
        return false;
    }
    match &w.kind {
        WorkflowKind::Scheduled { fire_at_ms } => *fire_at_ms <= now,
        WorkflowKind::Loop { .. } => w.next_fire_ms.map(|f| f <= now).unwrap_or(true),
        WorkflowKind::Once => true,
    }
}

// Which workflows to start now: the due ones, oldest first, bounded by the
// free concurrency slots.
fn startable(workflows: &[Workflow], running: usize, limit: usize, now: u64) -> Vec<usize> {
    let slots = limit.saturating_sub(running);
    workflows
        .iter()
        .enumerate()
        .filter(|(_, w)| is_due(w, now))
        .map(|(i, _)| i)
        .take(slots)
        .collect()
}

// Records a finished subprocess on its workflow: output, status, the next
// loop iteration, and the on-disk log. Returns the notice to show.
fn complete(wf: &mut Workflow, lines: Vec<String>, exit_ok: bool, now: u64) -> String {
    let failure = failure_reason(&lines, exit_ok);
    let ok = failure.is_none();
    wf.output.extend(lines);
    wf.finished_ms = Some(now);
    let id = wf.id;
    let label: String = wf.task.chars().take(40).collect();
    wf.status = match &failure {
        None => WorkflowStatus::Done,
        Some(why) => WorkflowStatus::Failed(why.clone()),
    };
    // Log the run before a loop reschedule clears the buffer.
    let run_lines = std::mem::take(&mut wf.output);
    write_log(wf, &run_lines);
    wf.output = run_lines;
    if ok {
        // For Loop kind: schedule next iteration.
        if let WorkflowKind::Loop { interval_secs } = wf.kind.clone() {
            wf.status = WorkflowStatus::Pending;
            wf.next_fire_ms = Some(now + interval_secs * 1000);
            wf.started_ms = None;
            wf.finished_ms = None;
            wf.output.clear();
        }
        format!("  ✓ workflow #{id} done: {label}")
    } else {
        let why = failure.unwrap_or_default();
        if why.starts_with("blocked") {
            format!("  ✗ workflow #{id} {why} ({label})")
        } else {
            format!("  ✗ workflow #{id} failed: {why} ({label})")
        }
    }
}

// Why a finished run did not succeed, in one sentence, from its --json
// events: a refused change, the run's own outcome, or its error.
fn failure_reason(lines: &[String], exit_ok: bool) -> Option<String> {
    let events: Vec<serde_json::Value> = lines
        .iter()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let field = |ty: &str, key: &str| -> Vec<String> {
        events
            .iter()
            .filter(|e| e["type"] == ty)
            .filter_map(|e| e[key].as_str().map(str::to_string))
            .collect()
    };
    let denials = field("tool_denied", "reason");
    if denials.iter().any(|d| d.contains("read-only")) {
        return Some("blocked: read-only session".into());
    }
    if denials
        .iter()
        .any(|d| d.contains("no interactive terminal"))
    {
        return Some(
            "blocked: background runs cannot ask for approval — /permissions auto, or run it in the session"
                .into(),
        );
    }
    if let Some(d) = denials.iter().find(|d| d.starts_with("denied by")) {
        return Some(format!("blocked: {d}"));
    }
    let outcome = field("result", "outcome").pop();
    // "failed" alone says nothing: the run's own last words say why.
    if let Some(o) = outcome
        .as_deref()
        .filter(|o| *o != "success" && *o != "failed")
    {
        return Some(o.replace('_', " "));
    }
    if exit_ok && outcome.as_deref() != Some("failed") {
        return None;
    }
    let error = field("error", "message").pop().or_else(|| {
        lines
            .iter()
            .rev()
            .filter_map(|l| l.strip_prefix("[stderr] "))
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(str::to_string)
    });
    Some(
        error
            .map(|e| crate::trace::preview(&e, 160))
            .unwrap_or_else(|| "the run exited with an error".into()),
    )
}

/// One readable line for a captured output line: the run's --json events
/// become what they mean (a call, a refusal, the summary); stderr and other
/// text stay as they are; bookkeeping events and advice about terminal
/// flags are dropped.
pub fn readable(line: &str) -> Option<String> {
    let Ok(e) = serde_json::from_str::<serde_json::Value>(line) else {
        // The run's own advice to pass --permission-mode does not apply to a
        // workflow: the refusal line above it says what to do instead.
        if line.starts_with("[stderr]") && line.contains("--permission-mode") {
            return None;
        }
        return Some(line.to_string());
    };
    let s = |k: &str| e[k].as_str().unwrap_or("").trim().to_string();
    let first = |t: String| t.lines().next().unwrap_or("").to_string();
    match e["type"].as_str().unwrap_or("") {
        "assistant" => Some(s("text")).filter(|t| !t.is_empty()),
        "tool_call" => {
            let name = s("name");
            Some(format!("→ {}", crate::tools::preview(&name, &e["input"])))
        }
        "tool_result" if e["is_error"] == true => Some(format!("  ✗ {}", first(s("content")))),
        "tool_result" => Some(format!("  {}", first(s("content")))).filter(|l| l.trim() != ""),
        "tool_denied" => Some(format!("✗ {}", s("reason"))),
        "finish" => Some(format!("✓ {}", s("summary"))),
        "error" => Some(format!("error: {}", s("message"))),
        "notice" => Some(s("message")).filter(|t| !t.is_empty()),
        "result" => Some(format!(
            "result: {} (exit {})",
            s("outcome").replace('_', " "),
            e["exit_code"]
        )),
        _ => None,
    }
}

/// Called by the scheduler thread every second and by the REPL at each
/// prompt. Collects finished subprocesses and starts every due workflow that
/// fits under the concurrency limit. Returns one notice per completion.
pub fn tick() -> Vec<String> {
    let mut m = manager().lock().unwrap_or_else(|e| e.into_inner());
    let now = now_ms();
    let mut notifications = Vec::new();

    // Collect every active subprocess that has finished.
    let mut i = 0;
    while i < m.active.len() {
        let finished = m.active[i].child.try_wait().ok().and_then(|s| s);
        let Some(exit) = finished else {
            i += 1;
            continue;
        };
        let a = m.active.remove(i);
        let buf_lines = a
            .output_buf
            .lock()
            .ok()
            .map(|b| b.clone())
            .unwrap_or_default();
        let ok = exit.success();
        drop(a.child);
        if let Some(wf) = m.workflows.iter_mut().find(|w| w.id == a.id) {
            notifications.push(complete(wf, buf_lines, ok, now));
        }
    }

    // Start due workflows while there is a free slot.
    let mut started_or_failed = false;
    // A background run has no one to answer the access check, so none
    // starts before this session's check is answered (the first message
    // or /loop and /schedule themselves ask it).
    let to_start = if cfg!(test) || crate::posture::answered() {
        startable(&m.workflows, m.active.len(), max_concurrent(), now)
    } else {
        Vec::new()
    };
    for idx in to_start {
        let Ok(bin) = std::env::current_exe() else {
            break;
        };
        let task = m.workflows[idx].task.clone();
        let id = m.workflows[idx].id;
        let ctx = context();
        let buf: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let buf2 = buf.clone();
        let child_res = Command::new(&bin)
            .args(child_args(ctx.as_ref(), &task))
            .env("BWN_ACCEPT_POSTURE", "1")
            // The task is an argument: a headless run reads a pipe on stdin
            // as more input, and the session's own terminal is not its own.
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        if let Ok(mut child) = child_res {
            // Drain stdout line-by-line in a reader thread.
            if let Some(stdout) = child.stdout.take() {
                let b = buf2.clone();
                thread::spawn(move || {
                    let reader = BufReader::new(stdout);
                    for l in reader.lines().map_while(Result::ok) {
                        if let Ok(mut bv) = b.lock() {
                            bv.push(l);
                        }
                    }
                });
            }
            // Drain stderr too so the child doesn't block.
            if let Some(stderr) = child.stderr.take() {
                let b = buf.clone();
                thread::spawn(move || {
                    let reader = BufReader::new(stderr);
                    for l in reader.lines().map_while(Result::ok) {
                        if let Ok(mut bv) = b.lock() {
                            bv.push(format!("[stderr] {l}"));
                        }
                    }
                });
            }
            m.workflows[idx].status = WorkflowStatus::Running;
            m.workflows[idx].started_ms = Some(now);
            m.workflows[idx].iteration += 1;
            m.active.push(ActiveProcess {
                id,
                child,
                output_buf: buf.clone(),
            });
        } else {
            m.workflows[idx].status = WorkflowStatus::Failed("failed to spawn".to_string());
        }
        started_or_failed = true;
    }

    // Completions, loop reschedules, starts (iteration bump), and spawn
    // failures all change persisted state — keep the store in sync.
    if !notifications.is_empty() || started_or_failed {
        save_pending_locked(&m);
    }

    notifications
}

/// How many workflows are currently pending or running.
pub fn active_count() -> usize {
    let m = manager().lock().unwrap_or_else(|e| e.into_inner());
    m.workflows
        .iter()
        .filter(|w| matches!(w.status, WorkflowStatus::Pending | WorkflowStatus::Running))
        .count()
}

/// Parse a delay string like "5s", "2m", "1h" → milliseconds from now.
/// Returns None if unparseable.
pub fn parse_delay(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Some(n) = s.strip_suffix('s') {
        n.trim().parse::<u64>().ok().map(|v| now_ms() + v * 1000)
    } else if let Some(n) = s.strip_suffix('m') {
        n.trim()
            .parse::<u64>()
            .ok()
            .map(|v| now_ms() + v * 60 * 1000)
    } else if let Some(n) = s.strip_suffix('h') {
        n.trim()
            .parse::<u64>()
            .ok()
            .map(|v| now_ms() + v * 3600 * 1000)
    } else {
        // bare number interpreted as seconds
        s.parse::<u64>().ok().map(|v| now_ms() + v * 1000)
    }
}

/// Parse an interval string like "30s", "5m" → seconds.
pub fn parse_interval_secs(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Some(n) = s.strip_suffix('s') {
        n.trim().parse::<u64>().ok()
    } else if let Some(n) = s.strip_suffix('m') {
        n.trim().parse::<u64>().ok().map(|v| v * 60)
    } else if let Some(n) = s.strip_suffix('h') {
        n.trim().parse::<u64>().ok().map(|v| v * 3600)
    } else {
        s.parse::<u64>().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // One combined test: the manager, the PERSIST flag, and the store file
    // are process-global, so splitting these steps into parallel tests would
    // race. Order inside is the lifecycle: save on enqueue → save on cancel →
    // restore from a prior session's file.
    #[test]
    fn pending_workflows_persist_and_restore_across_sessions() {
        let path = store_path();
        let _ = std::fs::remove_file(&path);

        // Simulate the previous session's leftovers: one future /schedule and
        // one /loop, written in the on-disk format.
        let old = |task: &str, kind, iteration, next_fire_ms| PersistedWorkflow {
            task: task.into(),
            kind,
            iteration,
            next_fire_ms,
            cwd: None,
            owner: None,
        };
        let later = || WorkflowKind::Scheduled {
            fire_at_ms: now_ms() + 3_600_000,
        };
        let mut prior = vec![
            old("nightly summary", later(), 0, None),
            old(
                "poll ci",
                WorkflowKind::Loop { interval_secs: 300 },
                7,
                Some(now_ms() + 250_000),
            ),
        ];
        // One scheduled in another project, and one held by another session
        // that is still running in this folder: neither is this session's.
        let mut elsewhere = old("deploy the other project", later(), 0, None);
        elsewhere.cwd = Some("/some/other/project".into());
        prior.push(elsewhere);
        #[cfg(unix)]
        {
            let mut theirs = old("another window's job", later(), 0, None);
            theirs.cwd = Some(here());
            theirs.owner = Some(unsafe { libc::getppid() } as u32);
            prior.push(theirs);
        }
        let kept = prior.len() - 2;
        std::fs::write(&path, serde_json::to_string(&prior).unwrap()).unwrap();

        // Interactive startup restores this folder's two and enables persistence.
        let restored = restore();
        assert_eq!(restored, 2);
        let snaps = snapshots();
        assert!(snaps.iter().any(|s| s.task == "nightly summary"));
        assert!(snaps
            .iter()
            .any(|s| s.task == "poll ci" && s.iteration == 7));
        assert!(snaps.iter().all(|s| s.task != "deploy the other project"));
        assert!(snaps.iter().all(|s| s.task != "another window's job"));
        assert_eq!(active_count(), 2);

        // A second restore in the same process is a no-op, not a duplicate.
        assert_eq!(restore(), 0);
        assert_eq!(active_count(), 2);

        // New enqueues are saved immediately, beside the entries that are not
        // this session's…
        let id = enqueue("new one", later());
        let on_disk = read_store(&path);
        assert_eq!(on_disk.len(), 3 + kept);
        assert!(on_disk
            .iter()
            .any(|p| p.task == "new one" && p.cwd == Some(here())));

        // …and cancels drop them from the store.
        assert!(cancel(id));
        let on_disk = read_store(&path);
        assert_eq!(on_disk.len(), 2 + kept);
        assert!(on_disk.iter().all(|p| p.task != "new one"));

        // Cancelling everything leaves only what belongs to others.
        for s in snapshots() {
            let _ = cancel(s.id);
        }
        let on_disk = read_store(&path);
        assert_eq!(on_disk.len(), kept);
        assert!(on_disk.iter().any(|p| p.task == "deploy the other project"));
        let _ = std::fs::remove_file(&path);
    }

    fn wf(
        id: usize,
        kind: WorkflowKind,
        status: WorkflowStatus,
        next_fire_ms: Option<u64>,
    ) -> Workflow {
        Workflow {
            id,
            task: format!("task {id}"),
            kind,
            status,
            output: Vec::new(),
            created_ms: 0,
            started_ms: None,
            finished_ms: None,
            iteration: 0,
            next_fire_ms,
        }
    }

    #[test]
    fn is_due_respects_kind_status_and_clock() {
        let now = 10_000;
        assert!(is_due(
            &wf(1, WorkflowKind::Once, WorkflowStatus::Pending, None),
            now
        ));
        assert!(!is_due(
            &wf(1, WorkflowKind::Once, WorkflowStatus::Running, None),
            now
        ));
        assert!(!is_due(
            &wf(1, WorkflowKind::Once, WorkflowStatus::Done, None),
            now
        ));
        let sched = |at| {
            wf(
                2,
                WorkflowKind::Scheduled { fire_at_ms: at },
                WorkflowStatus::Pending,
                None,
            )
        };
        assert!(is_due(&sched(now), now));
        assert!(is_due(&sched(now - 1), now));
        assert!(!is_due(&sched(now + 1), now));
        let lp = |next| {
            wf(
                3,
                WorkflowKind::Loop { interval_secs: 5 },
                WorkflowStatus::Pending,
                next,
            )
        };
        assert!(is_due(&lp(None), now), "first loop iteration fires at once");
        assert!(is_due(&lp(Some(now)), now));
        assert!(!is_due(&lp(Some(now + 500)), now));
    }

    #[test]
    fn startable_honours_concurrency_limit_oldest_first() {
        let now = 10_000;
        let list = vec![
            wf(1, WorkflowKind::Once, WorkflowStatus::Done, None),
            wf(2, WorkflowKind::Once, WorkflowStatus::Pending, None),
            wf(
                3,
                WorkflowKind::Scheduled {
                    fire_at_ms: now + 9_000,
                },
                WorkflowStatus::Pending,
                None,
            ),
            wf(4, WorkflowKind::Once, WorkflowStatus::Pending, None),
            wf(5, WorkflowKind::Once, WorkflowStatus::Pending, None),
        ];
        // Default limit of 2, nothing running: the two oldest due ones.
        assert_eq!(startable(&list, 0, DEFAULT_MAX_CONCURRENT, now), vec![1, 3]);
        // One slot taken: only one more starts.
        assert_eq!(startable(&list, 1, 2, now), vec![1]);
        // Saturated: nothing starts, even though work is due.
        assert!(startable(&list, 2, 2, now).is_empty());
        assert!(startable(&list, 5, 2, now).is_empty(), "never underflows");
        // A larger limit drains the whole due set in order.
        assert_eq!(startable(&list, 0, 8, now), vec![1, 3, 4]);
    }

    #[test]
    fn set_max_concurrent_never_stalls_the_queue() {
        set_max_concurrent(0);
        assert_eq!(max_concurrent(), 1);
        set_max_concurrent(3);
        assert_eq!(max_concurrent(), 3);
        set_max_concurrent(DEFAULT_MAX_CONCURRENT);
    }

    #[test]
    fn complete_writes_log_reschedules_loops_and_reads_back() {
        let _ = std::fs::remove_dir_all(log_dir());
        let now = 50_000;

        // A one-shot failure: status, notice, and the log on disk.
        let mut once = wf(901, WorkflowKind::Once, WorkflowStatus::Running, None);
        once.iteration = 1;
        let note = complete(
            &mut once,
            vec!["hello".into(), "[stderr] boom".into()],
            false,
            now,
        );
        assert!(note.contains('✗') && note.contains("#901"));
        assert!(matches!(once.status, WorkflowStatus::Failed(_)));
        let log = std::fs::read_to_string(log_path(901)).unwrap();
        assert!(log.starts_with("# workflow #901 iteration 1 [failed] task 901\n"));
        assert!(log.contains("hello\n[stderr] boom\n"));

        // A loop success reschedules and appends its next run to the same log.
        let mut lp = wf(
            902,
            WorkflowKind::Loop { interval_secs: 30 },
            WorkflowStatus::Running,
            None,
        );
        lp.iteration = 1;
        let note = complete(&mut lp, vec!["run one".into()], true, now);
        assert!(note.contains('✓'));
        assert!(matches!(lp.status, WorkflowStatus::Pending));
        assert_eq!(lp.next_fire_ms, Some(now + 30_000));
        assert!(
            lp.output.is_empty(),
            "loop buffer resets between iterations"
        );
        lp.iteration = 2;
        complete(&mut lp, vec!["run two".into()], true, now + 40_000);
        let log = std::fs::read_to_string(log_path(902)).unwrap();
        assert!(log.contains("iteration 1 [done]") && log.contains("run one"));
        assert!(log.contains("iteration 2 [done]") && log.contains("run two"));

        // A run whose change was refused says so, though it exited 0.
        let mut ro = wf(900, WorkflowKind::Once, WorkflowStatus::Running, None);
        let denied = serde_json::json!({"type": "tool_denied",
            "reason": "read-only mode: mutation skipped"});
        let note = complete(&mut ro, vec![denied.to_string()], true, now);
        assert_eq!(
            note,
            "  ✗ workflow #900 blocked: read-only session (task 900)"
        );

        // output() falls back to the log when nothing is in memory (restart).
        let lines = output(901);
        assert!(lines.iter().any(|l| l == "hello"));
        assert!(lines.iter().any(|l| l == "[stderr] boom"));
        assert!(output(999_999).is_empty());

        // Fresh ids start past the highest logged id.
        assert_eq!(highest_logged_id(), 902);
        let _ = std::fs::remove_dir_all(log_dir());
        assert_eq!(highest_logged_id(), 0);
    }

    // child_args without the policy value (tested on its own).
    fn without_policy(args: Vec<String>) -> Vec<String> {
        args.into_iter()
            .filter(|a| !a.starts_with("--inherit-policy="))
            .collect()
    }

    #[test]
    fn background_runs_carry_the_session_permission_and_model() {
        let ctx = SessionContext {
            permission: "readonly".into(),
            provider: "custom".into(),
            model: "mock-coder".into(),
            base_url: "http://127.0.0.1:9/v1".into(),
        };
        let args = child_args(Some(&ctx), "--permission auto: create notes.txt");
        // The session's policy rides along as one value (roadmap 2.3).
        let inherited: Vec<&String> = args
            .iter()
            .filter(|a| a.starts_with("--inherit-policy="))
            .collect();
        assert_eq!(inherited.len(), 1, "{args:?}");
        let policy =
            crate::policy::Policy::decode(inherited[0].trim_start_matches("--inherit-policy="))
                .unwrap();
        assert_eq!(policy.permission, crate::agent::Permission::ReadOnly);
        let args: Vec<&String> = args
            .iter()
            .filter(|a| !a.starts_with("--inherit-policy="))
            .collect();
        assert_eq!(
            args,
            [
                "run",
                "--json",
                "--permission-mode=readonly",
                "--provider=custom",
                "--model=mock-coder",
                "--base-url=http://127.0.0.1:9/v1",
                "--",
                "--permission auto: create notes.txt"
            ]
        );
        // Before a session exists (tests, headless) nothing is added.
        assert_eq!(
            without_policy(child_args(None, "t")),
            ["run", "--json", "--", "t"]
        );
    }

    #[test]
    fn background_runs_work_in_the_added_folders_too() {
        let base = std::env::temp_dir().join(format!("bwn-wf-dirs-{}", std::process::id()));
        let (cwd, other) = (base.join("cwd"), base.join("other"));
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        crate::workdirs::clear();
        crate::workdirs::add(&other.display().to_string(), &cwd).unwrap();
        let other = other.canonicalize().unwrap();
        assert_eq!(
            without_policy(child_args(None, "t")),
            [
                "run".to_string(),
                "--json".into(),
                format!("--add-dir={}", other.display()),
                "--".into(),
                "t".into()
            ]
        );
        crate::workdirs::clear();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_failed_run_says_why_in_one_sentence() {
        let ev = |v: serde_json::Value| v.to_string();
        let readonly = vec![
            ev(json!({"type": "tool_denied", "reason": "read-only mode: mutation skipped"})),
            ev(json!({"type": "result", "outcome": "success", "exit_code": 0})),
        ];
        assert_eq!(
            failure_reason(&readonly, true).as_deref(),
            Some("blocked: read-only session")
        );
        let ask = vec![
            ev(
                json!({"type": "tool_denied", "reason": "blocked (no interactive terminal to confirm: edit a)"}),
            ),
            ev(json!({"type": "result", "outcome": "approval_blocked", "exit_code": 3})),
        ];
        assert!(failure_reason(&ask, false)
            .unwrap()
            .starts_with("blocked: background runs cannot ask for approval"));
        let crashed = vec![
            ev(json!({"type": "error", "message": "HTTP 401: bad key"})),
            "[stderr] HTTP 401: bad key".to_string(),
        ];
        assert_eq!(
            failure_reason(&crashed, false).as_deref(),
            Some("HTTP 401: bad key")
        );
        let ok = vec![ev(
            json!({"type": "result", "outcome": "success", "exit_code": 0}),
        )];
        assert_eq!(failure_reason(&ok, true), None);
        // "failed" alone is no reason: the run's last words are.
        let stopped = vec![
            r#"{"type":"result","outcome":"failed","exit_code":1}"#.to_string(),
            "[stderr] stopped at the posture check: no one to accept it".to_string(),
        ];
        assert_eq!(
            failure_reason(&stopped, false).as_deref(),
            Some("stopped at the posture check: no one to accept it")
        );
        let done = vec![r#"{"type":"result","outcome":"success","exit_code":0}"#.to_string()];
        assert_eq!(failure_reason(&done, true), None);
    }

    #[test]
    fn inspect_shows_what_the_events_mean() {
        let ev = |v: serde_json::Value| v.to_string();
        assert_eq!(
            readable(&ev(json!({"type": "tool_call", "name": "write_file",
                "input": {"path": "notes.txt", "content": "x"}}))),
            Some(format!(
                "→ {}",
                crate::tools::preview("write_file", &json!({"path": "notes.txt", "content": "x"}))
            ))
        );
        assert_eq!(
            readable(&ev(
                json!({"type": "tool_denied", "reason": "read-only mode: mutation skipped"})
            ))
            .as_deref(),
            Some("✗ read-only mode: mutation skipped")
        );
        assert_eq!(
            readable(&ev(
                json!({"type": "result", "outcome": "approval_blocked", "exit_code": 3})
            ))
            .as_deref(),
            Some("result: approval blocked (exit 3)")
        );
        assert_eq!(readable(&ev(json!({"type": "usage", "tokens": 3}))), None);
        assert_eq!(readable("[stderr] boom").as_deref(), Some("[stderr] boom"));
        // Flags for a terminal run are no help in a background one.
        assert_eq!(
            readable("[stderr]   Pass --permission-mode auto to allow them"),
            None
        );
    }

    #[test]
    fn scheduling_warns_when_the_run_cannot_be_approved() {
        set_launch("custom", "m", "http://x/v1", "ask");
        assert!(schedule_warning(4)
            .unwrap()
            .contains("background runs cannot ask for approval — edits will be blocked"));
        update_live("readonly", "m", "http://x/v1");
        assert!(schedule_warning(4).unwrap().contains("read-only session"));
        update_live("auto", "m", "http://x/v1");
        assert_eq!(schedule_warning(4), None);
    }

    #[test]
    fn take_notices_drains_the_queue() {
        notices()
            .lock()
            .unwrap()
            .push("  ✓ workflow #7 done: x".into());
        let got = take_notices();
        assert_eq!(got.len(), 1);
        assert!(take_notices().is_empty());
    }

    #[test]
    fn parse_delay_seconds() {
        let now = now_ms();
        let result = parse_delay("30s").unwrap();
        assert!(result >= now + 29_000 && result <= now + 31_000);
    }

    #[test]
    fn parse_delay_minutes() {
        let now = now_ms();
        let result = parse_delay("2m").unwrap();
        assert!(result >= now + 119_000 && result <= now + 121_000);
    }

    #[test]
    fn parse_delay_hours() {
        let now = now_ms();
        let result = parse_delay("1h").unwrap();
        assert!(result >= now + 3_599_000 && result <= now + 3_601_000);
    }

    #[test]
    fn parse_delay_bare_number_is_seconds() {
        let now = now_ms();
        let result = parse_delay("60").unwrap();
        assert!(result >= now + 59_000 && result <= now + 61_000);
    }

    #[test]
    fn parse_delay_invalid_returns_none() {
        assert!(parse_delay("abc").is_none());
        assert!(parse_delay("").is_none());
    }

    #[test]
    fn parse_interval_secs_works() {
        assert_eq!(parse_interval_secs("30s"), Some(30));
        assert_eq!(parse_interval_secs("5m"), Some(300));
        assert_eq!(parse_interval_secs("1h"), Some(3600));
        assert_eq!(parse_interval_secs("45"), Some(45));
        assert_eq!(parse_interval_secs("bad"), None);
    }

    #[test]
    fn kind_label_once() {
        assert_eq!(kind_label(&WorkflowKind::Once), "once");
    }

    #[test]
    fn kind_label_loop() {
        assert_eq!(
            kind_label(&WorkflowKind::Loop { interval_secs: 60 }),
            "loop 60s"
        );
    }
}
