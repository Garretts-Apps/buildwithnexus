// Output sink for the agent loop. Human mode renders to the TUI; JSON mode emits
// one structured event per line so the harness can be driven by an orchestrator.
// Process-global mode set once at startup — the call sites just say what happened.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};

use crate::tui;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Human,
    Json,
}

static MODE: OnceLock<Mode> = OnceLock::new();

pub fn set(m: Mode) {
    let _ = MODE.set(m);
}
pub fn mode() -> Mode {
    *MODE.get().unwrap_or(&Mode::Human)
}
pub fn is_json() -> bool {
    mode() == Mode::Json
}

/// Version of the `--json` event schema, sent on every event as
/// `schema_version`. It changes only for a change that can break a reader
/// (docs/VERSIONING.md); new event types and new fields keep it.
pub const JSON_SCHEMA_VERSION: u32 = 1;

fn event_line(mut v: Value) -> String {
    if let Value::Object(m) = &mut v {
        m.insert("schema_version".into(), JSON_SCHEMA_VERSION.into());
    }
    v.to_string()
}

/// Where JSON events go in place of stdout: `bwn acp` turns them into
/// protocol messages. Set once, before the first event.
pub type Sink = Box<dyn Fn(Value) + Send + Sync>;

static SINK: OnceLock<Sink> = OnceLock::new();

pub fn set_sink(sink: Sink) {
    let _ = SINK.set(sink);
}

/// Whether events go to a sink (`bwn acp`) rather than stdout. The sink also
/// gets what `--json` leaves out: streamed text, reasoning, diff bodies and
/// the todo list.
pub fn has_sink() -> bool {
    SINK.get().is_some()
}

fn emit(v: Value) {
    match SINK.get() {
        Some(sink) => sink(v),
        None => {
            let line = event_line(v);
            // A helper running beside others keeps its events for its block.
            if !tui::capture_event(&line) {
                println!("{line}");
            }
        }
    }
}

// Events only a sink gets (`bwn acp`): never part of the --json output.
fn to_sink(v: Value) {
    if let Some(sink) = SINK.get() {
        sink(v);
    }
}

/// A whole event built by the caller (`--json sessions`), with the schema
/// version added like every other.
pub fn event(v: Value) {
    emit(v);
}

pub fn assistant(text: &str) {
    if text.trim().is_empty() {
        return;
    }
    match mode() {
        // The mode-switch tokens are for bwn, not the reader. A program
        // reading the JSON events still gets the reply as the model wrote it.
        Mode::Human => {
            let shown = crate::display_filter::strip_suggest_tokens(text);
            if !shown.trim().is_empty() {
                tui::line(&tui::render_md(&shown));
            }
        }
        Mode::Json => emit(json!({"type": "assistant", "text": text})),
    }
}

// Live token stream (human mode only). Chunks are line-buffered through the
// TUI markdown stream renderer, so committed transcript lines arrive rendered
// (headings, inline styles, bordered code blocks) instead of as raw markdown.
// assistant_end() flushes any partial last line and closes the stream.
fn stream_renderer() -> &'static Mutex<tui::StreamRenderer> {
    static RENDERER: OnceLock<Mutex<tui::StreamRenderer>> = OnceLock::new();
    RENDERER.get_or_init(|| Mutex::new(tui::StreamRenderer::new()))
}

pub fn assistant_delta(chunk: &str) {
    if chunk.is_empty() {
        return;
    }
    if has_sink() {
        to_sink(json!({"type": "assistant_delta", "text": chunk}));
    } else if mode() == Mode::Human {
        if let Ok(mut r) = stream_renderer().lock() {
            r.push(chunk);
        }
    }
}

/// Streamed reasoning, for a sink only (the TUI draws its own).
pub fn thinking_delta(chunk: &str) {
    if !chunk.is_empty() {
        to_sink(json!({"type": "thinking_delta", "text": chunk}));
    }
}

/// The todo list after a todo_write, for a sink only (the TUI draws a
/// checklist).
pub fn todos(items: &Value) {
    to_sink(json!({"type": "todos", "items": items}));
}

pub fn assistant_end() {
    if mode() == Mode::Human {
        if let Ok(mut r) = stream_renderer().lock() {
            r.flush();
        }
        tui::line("");
    }
}

// The inline diff of the write or edit just announced, and whether it was
// shown. It is held until the call's fate is known: an approval prompt, a
// refusal or an error shows it; a change that lands shows its own diff
// instead, so the same lines never print twice.
thread_local! {
    static HELD_PREVIEW: std::cell::RefCell<Option<(String, bool)>> =
        const { std::cell::RefCell::new(None) };
}

// The header line just printed for a call (its sanitized preview), kept
// until something else prints under it, so the approval question does not
// say the same thing again right below it.
thread_local! {
    static LAST_HEADER: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
    // The same header as a line the result can be written onto (its mark
    // and its text), so a read says its size and an edit its counts on the
    // line that announced it instead of on another.
    static HEADER_LINE: std::cell::RefCell<Option<(u32, String)>> =
        const { std::cell::RefCell::new(None) };
}

// Writes `tail` onto the call's header line. False when there is no such
// line to write on (line mode, a pipe, a header already used).
fn amend_header(tail: &str) -> bool {
    HEADER_LINE
        .take()
        .is_some_and(|(id, head)| tui::amend_marked(id, &format!("{head}  {}", tui::dim(tail))))
}

/// Whether the line directly above is the header of the call named `label`;
/// forgets it either way.
pub fn header_is_just_above(label: &str) -> bool {
    LAST_HEADER
        .take()
        .is_some_and(|h| h == *tui::sanitize_terminal(label))
}

/// Shows the held diff of the announced write or edit, once: before its
/// approval question, or above the reason it was refused.
pub fn show_held_preview() {
    HELD_PREVIEW.with_borrow_mut(|held| {
        if let Some((body, shown)) = held.as_mut().filter(|(_, shown)| !*shown) {
            // One tui::line call for the whole body → one repaint.
            tui::line(body);
            *shown = true;
            LAST_HEADER.take();
        }
    });
}

// Whether the held diff was shown, forgetting it.
fn take_held_preview() -> bool {
    HELD_PREVIEW
        .with_borrow_mut(Option::take)
        .is_some_and(|(_, shown)| shown)
}

// What one turn did, for the line that closes it.
#[derive(Default)]
struct TurnWork {
    files: std::collections::BTreeSet<String>,
    reads: usize,
    commands: usize,
    other: usize,
}

static TURN_WORK: std::sync::Mutex<Option<TurnWork>> = std::sync::Mutex::new(None);

/// Starts counting a turn's work.
pub fn turn_begin() {
    *TURN_WORK.lock().unwrap_or_else(|e| e.into_inner()) = Some(TurnWork::default());
}

fn count_call(name: &str) {
    let mut work = TURN_WORK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(w) = work.as_mut() else {
        return;
    };
    match name {
        "read" | "read_file" | "list" | "list_dir" | "glob" | "find_paths" | "find_files"
        | "grep" | "grep_files" => w.reads += 1,
        "bash" | "run_command" | "python_tool" => w.commands += 1,
        "write" | "write_file" | "edit" | "edit_file" | "multi_edit" | "patch" | "apply_patch"
        | "finish" | "exit_plan" | "ExitPlanMode" => {}
        _ => w.other += 1,
    }
}

/// The turn in a line: `1 file changed · 2 reads · 1 command · 12s · 3.4k
/// tokens`. None for a turn that only talked: the reply is its own summary.
pub fn turn_summary(elapsed: std::time::Duration, tokens: u64) -> Option<String> {
    let w = TURN_WORK.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    turn_line(&w, elapsed, tokens)
}

fn turn_line(w: &TurnWork, elapsed: std::time::Duration, tokens: u64) -> Option<String> {
    let count = |n: usize, one: &str, many: &str| {
        (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }))
    };
    let mut parts: Vec<String> = [
        count(w.files.len(), "file changed", "files changed"),
        count(w.reads, "read", "reads"),
        count(w.commands, "command", "commands"),
        count(w.other, "other call", "other calls"),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        return None;
    }
    let secs = elapsed.as_secs();
    parts.push(if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    });
    if tokens > 0 {
        parts.push(format!(
            "{} tokens",
            crate::provider::short_tokens(tokens as usize)
        ));
    }
    Some(parts.join(" · "))
}

pub fn tool_call(name: &str, preview: &str, input: &Value) {
    count_call(name);
    if has_sink() {
        to_sink(json!({"type": "tool_call", "name": name, "input": input, "title": preview}));
        return;
    }
    if mode() == Mode::Json {
        emit(json!({"type": "tool_call", "name": name, "input": input}));
        return;
    }
    take_held_preview();
    crate::workspace::note_pending(
        name,
        input,
        &std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")),
    );
    // `finish` and `exit_plan` are internal control signals — don't double up with a header line.
    if name == "finish" || name == "exit_plan" || name == "ExitPlanMode" {
        return;
    }
    // The preview quotes model-supplied arguments: neutralize escapes before
    // styling (render_diff_block does the same for the diff body).
    let preview = &*tui::sanitize_terminal(preview);
    // A role-colored header line (icon + what it's about to do).
    let (icon, head) = match name {
        "read" | "read_file" | "list" | "list_dir" | "glob" | "find_paths" | "find_files"
        | "grep" | "grep_files" | "webfetch" | "websearch" | "fetch_url" | "web_search"
        | "headless_browser" | "list_servers" | "read_server_log" | "wait_for_url"
        | "list_python_tools" | "mcp_resources" | "mcp_prompts" => ("RD", tui::accent(preview)),
        "write" | "write_file" | "edit" | "edit_file" | "patch" | "apply_patch" => {
            ("WR", tui::yellow(preview))
        }
        // The .docx path is an OSC 8 file:// link — click opens the document
        // in Word / the OS default app on supporting terminals.
        "create_docx" => (
            "✦",
            match input["path"]
                .as_str()
                .or_else(|| input["filePath"].as_str())
            {
                Some(p) if !p.trim().is_empty() => tui::file_link(p, &tui::yellow(preview)),
                _ => tui::yellow(preview),
            },
        ),
        // The OS sandbox (sandbox.rs) confines this one — say so on the header.
        "bash" | "run_command" if crate::sandbox::would_confine() => (
            "SH",
            format!("{} {}", tui::accent(preview), tui::dim("sandboxed")),
        ),
        "bash" | "run_command" | "python_tool" | "start_server" | "stop_server" => {
            ("SH", tui::accent(preview))
        }
        "open_browser" => ("GO", tui::accent(preview)),
        "task" | "spawn_subagent" => ("GO", tui::accent(preview)),
        "question" => ("ASK", tui::yellow(preview)),
        _ => ("--", tui::dim(preview)),
    };
    let header = format!("  {} {}", tui::accent(icon), head);
    HEADER_LINE.set(tui::line_marked(&header).map(|id| (id, header)));
    LAST_HEADER.set(Some(preview.to_string()));

    // Inline diff for edits/writes — the user sees exactly what will change
    // before approving it, rendered by the same clean renderer as applied
    // diffs (gutter, tinted rows, word-level emphasis). Held, not printed:
    // see HELD_PREVIEW.
    let body = match name {
        "edit" | "edit_file" => Some(render_diff_block(
            input["old"]
                .as_str()
                .or_else(|| input["oldString"].as_str())
                .unwrap_or(""),
            input["new"]
                .as_str()
                .or_else(|| input["newString"].as_str())
                .unwrap_or(""),
        )),
        "write" | "write_file" => Some(render_diff_block(
            "",
            input["content"].as_str().unwrap_or(""),
        )),
        _ => None,
    };
    if let Some(body) = body.filter(|b| !b.is_empty()) {
        HELD_PREVIEW.set(Some((body, false)));
    }
}

const OUTPUT_SHOWN: usize = 12; // a command's last lines, always shown
const OUTPUT_KEPT: usize = 200; // the lines above them kept to unfold

// First `max` lines (head); appends a "+N more" marker when clipped.
fn clip_head(s: &str, max: usize) -> Vec<String> {
    let lines: Vec<&str> = s.lines().collect();
    let mut out: Vec<String> = lines.iter().take(max).map(|l| l.to_string()).collect();
    if lines.len() > max {
        out.push(format!("…(+{} more lines)", lines.len() - max));
    }
    out
}

pub fn tool_result(name: &str, content: &str, is_error: bool) {
    if mode() == Mode::Json {
        emit(
            json!({"type": "tool_result", "name": name, "content": content, "is_error": is_error}),
        );
        return;
    }
    if is_error {
        show_held_preview();
        HEADER_LINE.take();
    }
    take_held_preview();
    if (name == "finish" || name == "exit_plan" || name == "ExitPlanMode") && !is_error {
        return;
    }
    // Human mode previously showed nothing here — the user couldn't see command
    // output or errors. Surface results compactly, indented under the call.
    let content = &*tui::sanitize_terminal(content);
    if is_error {
        let rows: Vec<String> = clip_head(content, 12)
            .into_iter()
            .map(|l| tui::red(&format!("    {l}")))
            .collect();
        tui::line(&rows.join("\n"));
        return;
    }
    match name {
        "bash" | "run_command" | "python_tool" => {
            // The last lines are shown; the ones above them fold behind
            // one line that Alt+o opens (up to OUTPUT_KEPT of them), or
            // are counted where the screen cannot fold.
            let lines: Vec<&str> = content.lines().collect();
            let paint = |l: &&str| tui::dim(&format!("    {l}"));
            let cut = lines.len().saturating_sub(OUTPUT_SHOWN);
            let kept = cut.saturating_sub(OUTPUT_KEPT);
            let earlier: Vec<String> = lines[kept..cut].iter().map(paint).collect();
            let fold = tui::foldable();
            let lost = if fold { kept } else { cut };
            if lost > 0 {
                tui::line(&tui::dim(&format!("    …(+{lost} earlier lines)")));
            }
            if fold {
                tui::line_folded(&earlier);
            }
            let mut rows: Vec<String> = Vec::new();
            rows.extend(lines[cut..].iter().map(paint));
            if !rows.is_empty() {
                tui::line(&rows.join("\n"));
            }
        }
        // A picture read or a screenshot: what the model was shown, and
        // whether it could see it.
        "read" | "read_file" | "screenshot_url"
            if name == "screenshot_url"
                || (content.starts_with("image ") && content.lines().count() <= 2) =>
        {
            let rows: Vec<String> = clip_head(content, 3)
                .into_iter()
                .map(|l| tui::dim(&format!("    ↳ {l}")))
                .collect();
            tui::line(&rows.join("\n"));
        }
        "read" | "read_file" | "list" | "list_dir" | "glob" | "find_paths" | "find_files"
        | "grep" | "grep_files" | "list_python_tools" => {
            let n = content.lines().count();
            let size = format!("{n} line{}", plural(n));
            if !amend_header(&format!("· {size}")) {
                tui::line(&tui::dim(&format!("    ↳ {size}")));
            }
        }
        // write_file / edit_file / finish: the call header (+ diff) already said it.
        _ => {}
    }
}

// ── live diff rendering ──────────────────────────────────────────────────────

const DIFF_CTX: usize = 2; // dim context lines kept around each hunk
const DIFF_MAX_LINES: usize = 40; // cap on rendered diff body lines
const NEW_FILE_MAX_LINES: usize = 20; // preview cap for brand-new files
                                      // O(n*m) LCS guard: above this many DP cells (after trimming the common
                                      // prefix/suffix) fall back to whole-file remove/add display.
const LCS_MAX_CELLS: usize = 250_000;

/// Renders a compact colored unified diff of a file mutation into the
/// transcript: a `⏺ edit path (+A -R)` header, removed lines in red / added
/// lines in green, up to two dim context lines around each hunk, capped at 40
/// body lines with a `… (+N more lines)` trailer. Brand-new files (empty
/// `old`) render as a `write` header plus the first 20 lines as additions.
/// In JSON mode emits `{"type":"diff","path":…,"added":N,"removed":M}`
/// instead. Call from the edit/write tool paths right after the change lands.
pub fn diff(path: &str, old: &str, new: &str) {
    if has_sink() {
        to_sink(json!({"type": "diff", "path": path, "old_text": old, "new_text": new}));
        return;
    }
    if mode() == Mode::Json {
        let (_, added, removed) = diff_rows(old, new);
        emit(json!({"type": "diff", "path": path, "added": added, "removed": removed}));
        return;
    }
    let (path, old, new) = (
        &*tui::sanitize_terminal(path),
        &*tui::sanitize_terminal(old),
        &*tui::sanitize_terminal(new),
    );
    if let Some(w) = TURN_WORK.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        w.files.insert(path.to_string());
    }
    let (rows, added, removed) = diff_rows(old, new);
    let (verb, stat) = if old.is_empty() {
        ("write", format!("+{added}"))
    } else {
        ("edit", format!("+{added} -{removed}"))
    };
    // The call's own header takes the counts; where there is none to
    // write on, a line of its own says it. The path is an OSC 8 file://
    // link — click opens the file in the OS default app on supporting
    // terminals.
    if !amend_header(&stat) {
        tui::line(&format!(
            "  {} {}  {}",
            tui::accent("⏺"),
            tui::file_link(path, &tui::bold(&format!("{verb} {path}"))),
            tui::dim(&stat)
        ));
    }
    // Approved after its preview was shown: the counts confirm it.
    if take_held_preview() {
        return;
    }
    let body = paint_diff_rows(&rows);
    if !body.is_empty() {
        // Single batched line() call → one repaint for the whole diff body.
        tui::line(&body);
    }
}

/// Renders a standalone diff body (no header) for inline previews — the
/// edit/write tool announcements share the exact visual language of applied
/// diffs.
pub fn render_diff_block(old: &str, new: &str) -> String {
    let (rows, _, _) = diff_rows(&tui::sanitize_terminal(old), &tui::sanitize_terminal(new));
    paint_diff_rows(&rows)
}

// ── structured diff rows ─────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
enum DiffRowKind {
    Ctx,
    Del,
    Add,
    Gap, // elided stretch or "+N more" trailer
}

#[derive(Debug, Clone, PartialEq)]
struct DiffRow {
    kind: DiffRowKind,
    old_no: Option<usize>,
    new_no: Option<usize>,
    text: String,
    // Byte range of the changed span for word-level emphasis (Del/Add rows
    // that form a replacement pair).
    emph: Option<(usize, usize)>,
}

impl DiffRow {
    fn gap(text: String) -> Self {
        DiffRow {
            kind: DiffRowKind::Gap,
            old_no: None,
            new_no: None,
            text,
            emph: None,
        }
    }
}

// Structured diff rows plus total added/removed counts. Kept pure so hunk
// grouping, numbering, caps, and word-level emphasis are unit-testable.
fn diff_rows(old: &str, new: &str) -> (Vec<DiffRow>, usize, usize) {
    if old.is_empty() {
        // Brand-new file: the head as additions, no LCS needed.
        let lines: Vec<&str> = new.lines().collect();
        let mut rows: Vec<DiffRow> = lines
            .iter()
            .take(NEW_FILE_MAX_LINES)
            .enumerate()
            .map(|(i, l)| DiffRow {
                kind: DiffRowKind::Add,
                old_no: None,
                new_no: Some(i + 1),
                text: l.to_string(),
                emph: None,
            })
            .collect();
        if lines.len() > NEW_FILE_MAX_LINES {
            rows.push(DiffRow::gap(format!(
                "+{} more lines",
                lines.len() - NEW_FILE_MAX_LINES
            )));
        }
        return (rows, lines.len(), 0);
    }
    let o: Vec<&str> = old.lines().collect();
    let n: Vec<&str> = new.lines().collect();
    let ops = diff_ops(&o, &n);
    let added = ops.iter().filter(|(k, _)| *k == '+').count();
    let removed = ops.iter().filter(|(k, _)| *k == '-').count();
    (hunk_rows(&ops), added, removed)
}

// Group ops into hunks (changed lines + DIFF_CTX context each side, elided
// stretches as Gap rows, capped at DIFF_MAX_LINES), tracking line numbers on
// both sides and marking word-level emphasis on replacement pairs.
fn hunk_rows(ops: &[(char, &str)]) -> Vec<DiffRow> {
    let mut show = vec![false; ops.len()];
    for (i, (kind, _)) in ops.iter().enumerate() {
        if *kind != '=' {
            let from = i.saturating_sub(DIFF_CTX);
            let to = (i + DIFF_CTX + 1).min(ops.len());
            show[from..to].fill(true);
        }
    }
    let mut rows = Vec::new();
    let (mut old_no, mut new_no) = (0usize, 0usize);
    let mut last_shown: Option<usize> = None;
    for (i, (kind, text)) in ops.iter().enumerate() {
        // Numbers advance whether or not the row is shown.
        match kind {
            '-' => old_no += 1,
            '+' => new_no += 1,
            _ => {
                old_no += 1;
                new_no += 1;
            }
        }
        if !show[i] {
            continue;
        }
        if last_shown.is_some_and(|prev| i > prev + 1) {
            rows.push(DiffRow::gap("⋯".to_string()));
        }
        let (kind, o, n) = match kind {
            '-' => (DiffRowKind::Del, Some(old_no), None),
            '+' => (DiffRowKind::Add, None, Some(new_no)),
            _ => (DiffRowKind::Ctx, Some(old_no), Some(new_no)),
        };
        rows.push(DiffRow {
            kind,
            old_no: o,
            new_no: n,
            text: text.to_string(),
            emph: None,
        });
        last_shown = Some(i);
    }
    mark_replacement_emphasis(&mut rows);
    if rows.len() > DIFF_MAX_LINES {
        let extra = rows.len() - DIFF_MAX_LINES;
        rows.truncate(DIFF_MAX_LINES);
        rows.push(DiffRow::gap(format!("+{extra} more lines")));
    }
    rows
}

// Word-level emphasis: pair the i-th Del with the i-th Add of each adjacent
// Del-run/Add-run block (a replacement) and mark the changed byte span when
// the lines share enough prefix+suffix to make the highlight meaningful.
fn mark_replacement_emphasis(rows: &mut [DiffRow]) {
    let mut i = 0;
    while i < rows.len() {
        if rows[i].kind != DiffRowKind::Del {
            i += 1;
            continue;
        }
        let del_start = i;
        while i < rows.len() && rows[i].kind == DiffRowKind::Del {
            i += 1;
        }
        let add_start = i;
        while i < rows.len() && rows[i].kind == DiffRowKind::Add {
            i += 1;
        }
        let pairs = (add_start - del_start).min(i - add_start);
        for k in 0..pairs {
            let (d, a) = (del_start + k, add_start + k);
            if let Some((de, ae)) = char_emphasis(&rows[d].text, &rows[a].text) {
                rows[d].emph = Some(de);
                rows[a].emph = Some(ae);
            }
        }
    }
}

// Changed byte span between two similar lines: trim the common prefix and
// suffix (char-boundary safe) and return the differing middles. None when
// the lines share too little for a span highlight to help (< 30% common).
fn char_emphasis(old: &str, new: &str) -> Option<((usize, usize), (usize, usize))> {
    let prefix: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let suffix: usize = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let shorter = old.len().min(new.len());
    if shorter == 0 || (prefix + suffix) * 10 < shorter * 3 {
        return None;
    }
    let o_end = (old.len() - suffix).max(prefix);
    let n_end = (new.len() - suffix).max(prefix);
    Some(((prefix, o_end), (prefix, n_end)))
}

// ── painting ─────────────────────────────────────────────────────────────────

// Cuts one row's text into pieces of at most `max_cols` columns, between
// words where it can. The pieces joined give the text back unchanged.
fn wrap_diff_text(text: &str, max_cols: usize) -> Vec<String> {
    if max_cols == 0 || text.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0usize;
    for word in text.split_inclusive(char::is_whitespace) {
        let w = tui::str_width(word);
        if cur_w + w > max_cols && !cur.is_empty() {
            lines.push(cur);
            cur = String::new();
            cur_w = 0;
        }
        if w > max_cols && cur.is_empty() {
            let mut i = 0;
            while i < word.len() {
                let mut end = (i + max_cols).min(word.len());
                while end > i && !word.is_char_boundary(end) {
                    end -= 1;
                }
                if end == i {
                    end = word[i..]
                        .chars()
                        .next()
                        .map(|c| i + c.len_utf8())
                        .unwrap_or(word.len());
                }
                lines.push(word[i..end].to_string());
                i = end;
            }
            continue;
        }
        cur.push_str(word);
        cur_w += w;
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

// Paint structured rows into the final block: dual line-number gutter,
// background-tinted add/del rows padded to the terminal edge, word-level
// emphasis spans, dim context, centered gap markers. A row wider than the
// terminal continues on rows of its own under an empty gutter.
fn paint_diff_rows_with_width(rows: &[DiffRow], width: usize) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let max_no = rows
        .iter()
        .flat_map(|r| [r.old_no.unwrap_or(0), r.new_no.unwrap_or(0)])
        .max()
        .unwrap_or(0);
    let w = max_no.max(1).to_string().len();
    // "  {old:>w} {new:>w} │ " before content.
    let blank_no = " ".repeat(w);
    let cont_gutter = format!(
        "  {} {} {}",
        tui::dim(&blank_no),
        tui::dim(&blank_no),
        tui::dim("│ ")
    );

    let fmt_no = |n: Option<usize>| match n {
        Some(n) => format!("{n:>w$}"),
        None => " ".repeat(w),
    };
    let mut out = Vec::new();
    for r in rows {
        match r.kind {
            DiffRowKind::Gap => {
                out.push(tui::dim(&format!("  {:>pad$}", r.text, pad = w * 2 + 2)));
            }
            DiffRowKind::Ctx => {
                let prefix = format!(
                    "  {} {} {}",
                    tui::dim(&fmt_no(r.old_no)),
                    tui::dim(&fmt_no(r.new_no)),
                    tui::dim("│   "),
                );
                let inner_cols = width.saturating_sub(tui::str_width(&tui::strip_ansi(&prefix)));
                for (i, seg) in wrap_diff_text(&r.text, inner_cols).into_iter().enumerate() {
                    if i == 0 {
                        out.push(format!("{prefix}{}", tui::dim(&seg)));
                    } else {
                        out.push(format!("{cont_gutter}  {}", tui::dim(&seg)));
                    }
                }
            }
            DiffRowKind::Del | DiffRowKind::Add => {
                let is_del = r.kind == DiffRowKind::Del;
                let sign = if is_del { "- " } else { "+ " };
                let span: fn(&str) -> String = if is_del {
                    tui::diff_del_span
                } else {
                    tui::diff_add_span
                };
                let emph_span: fn(&str) -> String = if is_del {
                    tui::diff_del_emph_span
                } else {
                    tui::diff_add_emph_span
                };
                let head = format!(
                    "  {} {} {}",
                    tui::dim(&fmt_no(r.old_no)),
                    tui::dim(&fmt_no(r.new_no)),
                    tui::dim("│ "),
                );
                let head_cols = tui::str_width(&tui::strip_ansi(&head));
                // Two columns less than the room after the gutter, so a
                // continuation row can sit two columns in.
                let inner_cols = width.saturating_sub(head_cols + 2).max(8);
                let whole = format!("{sign}{}", r.text);
                let emph = match r.emph {
                    Some((s, e)) if s < e && e <= r.text.len() => {
                        Some((s + sign.len(), e + sign.len()))
                    }
                    _ => None,
                };
                let mut at = 0usize; // byte offset of this piece in `whole`
                for (i, part) in wrap_diff_text(&whole, inner_cols).into_iter().enumerate() {
                    let part_at = at;
                    at += part.len();
                    // A continuation row drops the spaces it was cut at.
                    let shown = if i == 0 {
                        part.as_str()
                    } else {
                        part.trim_start()
                    };
                    let shown_at = part_at + (part.len() - shown.len());
                    let indent = if i == 0 { 0 } else { 2 };
                    let pad = " "
                        .repeat(width.saturating_sub(head_cols + indent + tui::str_width(shown)));
                    // The part of the emphasis span that falls in this piece.
                    let local = emph.and_then(|(s, e)| {
                        let s = s.max(shown_at).min(shown_at + shown.len()) - shown_at;
                        let e = e.max(shown_at).min(shown_at + shown.len()) - shown_at;
                        (s < e && shown.is_char_boundary(s) && shown.is_char_boundary(e))
                            .then_some((s, e))
                    });
                    let body = match local {
                        Some((s, e)) => format!(
                            "{}{}{}",
                            span(&shown[..s]),
                            emph_span(&shown[s..e]),
                            span(&format!("{}{pad}", &shown[e..]))
                        ),
                        None => span(&format!("{shown}{pad}")),
                    };
                    if i == 0 {
                        out.push(format!("{head}{body}"));
                    } else {
                        out.push(format!("{cont_gutter}  {body}"));
                    }
                }
            }
        }
    }
    out.join("\n")
}

fn paint_diff_rows(rows: &[DiffRow]) -> String {
    paint_diff_rows_with_width(rows, tui::term_width())
}

// Line-level diff ops: ('=', l) kept, ('-', l) removed, ('+', l) added. The
// common prefix/suffix are trimmed first so the O(n*m) LCS table only covers
// the changed middle; oversized middles fall back to remove-all/add-all.
fn diff_ops<'a>(o: &[&'a str], n: &[&'a str]) -> Vec<(char, &'a str)> {
    let mut head = 0;
    while head < o.len() && head < n.len() && o[head] == n[head] {
        head += 1;
    }
    let mut tail = 0;
    while tail < o.len() - head
        && tail < n.len() - head
        && o[o.len() - 1 - tail] == n[n.len() - 1 - tail]
    {
        tail += 1;
    }
    let (om, nm) = (&o[head..o.len() - tail], &n[head..n.len() - tail]);
    let mut ops: Vec<(char, &str)> = o[..head].iter().map(|l| ('=', *l)).collect();
    if om.len().saturating_mul(nm.len()) > LCS_MAX_CELLS {
        ops.extend(om.iter().map(|l| ('-', *l)));
        ops.extend(nm.iter().map(|l| ('+', *l)));
    } else {
        ops.extend(lcs_ops(om, nm));
    }
    ops.extend(o[o.len() - tail..].iter().map(|l| ('=', *l)));
    ops
}

// Classic LCS length table + backtrack over the (already trimmed) middle.
// Ties prefer deletion, so a replacement renders as "- old" then "+ new".
fn lcs_ops<'a>(o: &[&'a str], n: &[&'a str]) -> Vec<(char, &'a str)> {
    let cols = n.len() + 1;
    let mut table = vec![0u32; (o.len() + 1) * cols];
    for i in (0..o.len()).rev() {
        for j in (0..n.len()).rev() {
            table[i * cols + j] = if o[i] == n[j] {
                table[(i + 1) * cols + j + 1] + 1
            } else {
                table[(i + 1) * cols + j].max(table[i * cols + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut ops = Vec::new();
    while i < o.len() && j < n.len() {
        if o[i] == n[j] {
            ops.push(('=', o[i]));
            i += 1;
            j += 1;
        } else if table[(i + 1) * cols + j] >= table[i * cols + j + 1] {
            ops.push(('-', o[i]));
            i += 1;
        } else {
            ops.push(('+', n[j]));
            j += 1;
        }
    }
    ops.extend(o[i..].iter().map(|l| ('-', *l)));
    ops.extend(n[j..].iter().map(|l| ('+', *l)));
    ops
}

pub fn tool_denied(reason: &str) {
    match mode() {
        Mode::Human => {
            show_held_preview();
            take_held_preview();
            tui::line(&tui::red(&format!(
                "  ✗ {}",
                tui::sanitize_terminal(reason)
            )))
        }
        Mode::Json => emit(json!({"type": "tool_denied", "reason": reason})),
    }
}

// Where an isolated helper's work went: a line on screen, and a
// `subagent_result` event naming the branch to merge.
pub fn subagent_result(task: &str, branch: Option<&str>, commits: usize, screen: &str) {
    match mode() {
        Mode::Human => tui::line(&tui::yellow(&format!(
            "  ↳ {}",
            tui::sanitize_terminal(screen)
        ))),
        Mode::Json => emit(json!({
            "type": "subagent_result",
            "task": task,
            "branch": branch,
            "commits": commits,
            "merge": branch.map(|b| format!("git merge {b}")),
            "message": screen,
        })),
    }
}

// One issue a review found (JSON mode; human mode already shows the
// review's own text).
pub fn finding(severity: &str, path: Option<&str>, line: Option<u64>, message: &str) {
    if mode() == Mode::Json {
        emit(json!({
            "type": "finding",
            "severity": severity,
            "path": path,
            "line": line,
            "message": message,
        }));
    }
}

pub fn finish(summary: &str) {
    match mode() {
        Mode::Human => {
            tui::line("");
            tui::line(&tui::green(&format!("  ✓ {}", tui::bold("done"))));
            tui::line(&tui::render_md(summary));
        }
        Mode::Json => emit(json!({"type": "finish", "summary": summary})),
    }
}

// A produced plan (headless `plan`): the steps as a structured event so an
// orchestrator can see what will run before execution starts. Human mode
// already renders the numbered plan.
pub fn plan(steps: &[String]) {
    crate::debug_panel::set_plan(steps);
    if mode() == Mode::Json {
        emit(json!({"type": "plan", "steps": steps}));
    }
}

// End-of-turn verifier result (JSON mode only; human mode renders the
// violations inline).
pub fn verify(status: &str, report: &Value) {
    if mode() == Mode::Json {
        emit(json!({"type": "verify", "status": status, "report": report}));
    }
}

/// A tool call the gate or a hook refused during a BUILD turn: the headless
/// outcome and the result event are built from these.
#[derive(Clone, Debug, PartialEq)]
pub struct Denial {
    pub tool: String,
    /// The call as the transcript shows it (`write notes.txt`).
    pub summary: String,
    pub reason: String,
    pub mutating: bool,
}

static DENIALS: Mutex<Vec<Denial>> = Mutex::new(Vec::new());
// The result event lists at most this many; `denied` still counts all.
const MAX_LISTED_DENIALS: usize = 20;

/// Records a refusal next to its `tool_denied` trace event.
pub fn note_denial(tool: &str, summary: &str, reason: &str, mutating: bool) {
    if let Ok(mut d) = DENIALS.lock() {
        d.push(Denial {
            tool: tool.to_string(),
            summary: summary.to_string(),
            reason: reason.to_string(),
            mutating,
        });
    }
}

pub fn denials() -> Vec<Denial> {
    DENIALS.lock().map(|d| d.clone()).unwrap_or_default()
}

/// Forgets the refusals so far: `bwn acp` runs many turns in one process.
pub fn clear_denials() {
    if let Ok(mut d) = DENIALS.lock() {
        d.clear();
    }
}

// How many refusals there were when the current turn started.
static TURN_DENIALS_FROM: AtomicUsize = AtomicUsize::new(0);

/// Starts counting this turn's refusals (`refused_this_turn`).
pub fn mark_turn_denials() {
    let n = DENIALS.lock().map(|d| d.len()).unwrap_or(0);
    TURN_DENIALS_FROM.store(n, Ordering::Relaxed);
}

/// Under the turn's answer in the terminal: the calls refused during it, so
/// a summary that claims the work cannot pass for the whole story.
pub fn refused_this_turn() {
    if mode() != Mode::Human {
        return;
    }
    let from = TURN_DENIALS_FROM.load(Ordering::Relaxed);
    let d: Vec<Denial> = denials().into_iter().skip(from).collect();
    if let Some(line) = denials_line(&d) {
        tui::line(&tui::yellow(&format!(
            "  ⚠ {} — not done this turn",
            tui::sanitize_terminal(&line)
        )));
    }
}

/// One line for the end of a headless run: `changes were denied: write
/// notes.txt (policy: …)`.
pub fn denials_line(d: &[Denial]) -> Option<String> {
    let first = d.first()?;
    let what = if d.iter().any(|x| x.mutating) {
        "changes were denied"
    } else {
        "tool calls were denied"
    };
    let more = match d.len() {
        1 => String::new(),
        n => format!(" and {} more", n - 1),
    };
    Some(format!(
        "{what}: {} ({}){more}",
        first.summary, first.reason
    ))
}

// The last event of a headless --json run: how it ended, the exit code the
// process is about to return, the session it saved to, what it used and
// every refused call.
pub fn result(outcome: &str, exit_code: i32) {
    if mode() == Mode::Json {
        emit(result_event(
            outcome,
            exit_code,
            crate::session::current(),
            &crate::usage::snapshot(),
            &denials(),
        ));
    }
}

fn result_event(
    outcome: &str,
    exit_code: i32,
    session_id: Option<String>,
    usage: &crate::usage::Snapshot,
    denials: &[Denial],
) -> Value {
    let listed: Vec<Value> = denials
        .iter()
        .take(MAX_LISTED_DENIALS)
        .map(|d| json!({"tool": d.tool, "summary": d.summary, "reason": d.reason}))
        .collect();
    let mut ev = json!({
        "type": "result",
        "outcome": outcome,
        "exit_code": exit_code,
        "session_id": session_id,
        "turns": usage.requests,
        "tokens_in": usage.totals.prompt_tokens(),
        "tokens_out": usage.totals.output,
        // Estimated from the price table; requests to a model with no price
        // are counted in unpriced_requests, never guessed.
        "cost_usd": (usage.cost_usd * 1e6).round() / 1e6,
        "denied": denials.len(),
        "denials": listed,
    });
    if usage.unpriced_requests > 0 {
        ev["unpriced_requests"] = usage.unpriced_requests.into();
    }
    ev
}

pub fn error(msg: &str) {
    match mode() {
        Mode::Human => tui::line(&tui::red(&format!("  ✗ {}", tui::sanitize_terminal(msg)))),
        Mode::Json => emit(json!({"type": "error", "message": msg})),
    }
}

// Warnings: things the user should notice (truncation, fallbacks, retries).
pub fn notice(msg: &str) {
    match mode() {
        Mode::Human => tui::line(&tui::yellow(&tui::sanitize_terminal(msg))),
        Mode::Json => emit(json!({"type": "notice", "message": msg})),
    }
}

// Informational chrome (progress, sub-steps): dim, so it never competes with
// warnings for attention.
pub fn info(msg: &str) {
    match mode() {
        Mode::Human => tui::line(&tui::dim(&tui::sanitize_terminal(msg))),
        // A sink can tell chrome from warnings; --json keeps one type.
        Mode::Json if has_sink() => to_sink(json!({"type": "info", "message": msg})),
        Mode::Json => emit(json!({"type": "notice", "message": msg})),
    }
}

/// "s" unless `n` is one: `format!("{n} file{}", plural(n))`.
pub(crate) fn plural<N: PartialEq + From<u8>>(n: N) -> &'static str {
    if n == N::from(1) {
        ""
    } else {
        "s"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_json_event_carries_the_schema_version() {
        for ev in [
            json!({"type": "assistant", "text": "hi"}),
            json!({"type": "finish", "summary": "done"}),
        ] {
            let line: Value = serde_json::from_str(&event_line(ev.clone())).unwrap();
            assert_eq!(line["schema_version"], JSON_SCHEMA_VERSION);
            assert_eq!(line["type"], ev["type"]);
        }
        assert_eq!(JSON_SCHEMA_VERSION, 1);
    }

    #[test]
    fn result_event_carries_session_usage_and_denials() {
        let mut usage = crate::usage::Snapshot {
            requests: 3,
            cost_usd: 0.012_345_678,
            ..Default::default()
        };
        usage.totals.input = 900;
        usage.totals.cache_read = 100;
        usage.totals.output = 42;
        let d = Denial {
            tool: "write_file".into(),
            summary: "write notes.txt".into(),
            reason: "policy: no writes in CI".into(),
            mutating: true,
        };
        let ev = result_event(
            "approval_blocked",
            3,
            Some("0001".into()),
            &usage,
            std::slice::from_ref(&d),
        );
        assert_eq!(ev["session_id"], "0001");
        assert_eq!(ev["turns"], 3);
        assert_eq!(ev["tokens_in"], 1000);
        assert_eq!(ev["tokens_out"], 42);
        assert_eq!(ev["cost_usd"], 0.012346);
        assert_eq!(ev["denied"], 1);
        assert_eq!(ev["denials"][0]["summary"], "write notes.txt");
        assert!(ev.get("unpriced_requests").is_none());
        assert_eq!(
            denials_line(&[d.clone(), d]).unwrap(),
            "changes were denied: write notes.txt (policy: no writes in CI) and 1 more"
        );
        assert_eq!(denials_line(&[]), None);
    }

    #[test]
    fn diff_preview_neutralizes_model_escapes() {
        let body = render_diff_block("x = 1\n", "x = \x1b]52;c;AA\x07\x1b[2J\n");
        assert!(!body.contains("\x1b]52") && !body.contains("\x1b[2J") && !body.contains('\x07'));
        assert!(body.contains("␛]52;c;AA␛[2J"), "{body:?}");
    }

    #[test]
    fn test_clip_head_short_and_exact() {
        assert_eq!(clip_head("", 5), Vec::<String>::new());
        assert_eq!(clip_head("one\ntwo", 5), vec!["one", "two"]);
        assert_eq!(clip_head("a\nb\nc", 3), vec!["a", "b", "c"]);
    }

    #[test]
    fn test_clip_head_truncation() {
        let input = "1\n2\n3\n4\n5\n6\n7";
        let clipped = clip_head(input, 3);
        assert_eq!(clipped.len(), 4);
        assert_eq!(clipped[0], "1");
        assert_eq!(clipped[1], "2");
        assert_eq!(clipped[2], "3");
        assert_eq!(clipped[3], "…(+4 more lines)");
    }

    fn texts(rows: &[DiffRow], kind: DiffRowKind) -> Vec<String> {
        rows.iter()
            .filter(|r| r.kind == kind)
            .map(|r| r.text.clone())
            .collect()
    }

    #[test]
    fn a_turn_that_did_work_closes_with_one_line_and_talk_with_none() {
        use std::time::Duration;
        let mut w = TurnWork::default();
        assert_eq!(turn_line(&w, Duration::from_secs(3), 500), None);
        w.files.insert("a.rs".into());
        w.reads = 2;
        w.commands = 1;
        assert_eq!(
            turn_line(&w, Duration::from_secs(72), 3_400).as_deref(),
            Some("1 file changed · 2 reads · 1 command · 1m 12s · 3.4k tokens")
        );
        w.files.insert("b.rs".into());
        w.reads = 0;
        w.commands = 0;
        assert_eq!(
            turn_line(&w, Duration::from_secs(4), 0).as_deref(),
            Some("2 files changed · 4s")
        );
    }

    #[test]
    fn diff_rows_small_edit_numbers_and_counts() {
        let old = "a\nb\nc\nd\ne\nf\ng";
        let new = "a\nb\nc\nX\ne\nf\ng";
        let (rows, added, removed) = diff_rows(old, new);
        assert_eq!((added, removed), (1, 1));
        let del: Vec<&DiffRow> = rows.iter().filter(|r| r.kind == DiffRowKind::Del).collect();
        let add: Vec<&DiffRow> = rows.iter().filter(|r| r.kind == DiffRowKind::Add).collect();
        assert_eq!(del[0].text, "d");
        assert_eq!(del[0].old_no, Some(4));
        assert_eq!(del[0].new_no, None);
        assert_eq!(add[0].text, "X");
        assert_eq!(add[0].new_no, Some(4));
        // Two context lines each side; far lines are elided.
        let ctx = texts(&rows, DiffRowKind::Ctx);
        assert!(ctx.contains(&"b".to_string()) && ctx.contains(&"e".to_string()));
        assert!(!ctx.contains(&"a".to_string()) && !ctx.contains(&"g".to_string()));
        // Context rows carry both line numbers.
        let b = rows.iter().find(|r| r.text == "b").unwrap();
        assert_eq!((b.old_no, b.new_no), (Some(2), Some(2)));
    }

    #[test]
    fn diff_rows_separates_distant_hunks_with_gap() {
        let old: String = (0..20).map(|i| format!("line{i}\n")).collect();
        let new = old
            .replace("line3\n", "changed3\n")
            .replace("line15\n", "changed15\n");
        let (rows, added, removed) = diff_rows(&old, &new);
        assert_eq!((added, removed), (2, 2));
        assert!(rows.iter().any(|r| r.kind == DiffRowKind::Gap), "{rows:?}");
        assert!(texts(&rows, DiffRowKind::Del).contains(&"line3".to_string()));
        assert!(texts(&rows, DiffRowKind::Add).contains(&"changed15".to_string()));
    }

    #[test]
    fn diff_rows_new_file_previews_head_with_numbers() {
        let content: String = (0..30).map(|i| format!("line{i}\n")).collect();
        let (rows, added, removed) = diff_rows("", &content);
        assert_eq!((added, removed), (30, 0));
        assert_eq!(rows.len(), NEW_FILE_MAX_LINES + 1);
        assert_eq!(rows[0].text, "line0");
        assert_eq!(rows[0].new_no, Some(1));
        assert!(rows.last().unwrap().text.contains("more lines"));
    }

    #[test]
    fn diff_rows_caps_total_rows() {
        let old: String = (0..200).map(|i| format!("old{i}\n")).collect();
        let new: String = (0..200).map(|i| format!("new{i}\n")).collect();
        let (rows, added, removed) = diff_rows(&old, &new);
        assert_eq!((added, removed), (200, 200));
        assert_eq!(rows.len(), DIFF_MAX_LINES + 1);
        assert!(rows.last().unwrap().text.contains("more lines"));
    }

    #[test]
    fn diff_rows_identical_is_empty() {
        let (rows, added, removed) = diff_rows("a\nb", "a\nb");
        assert!(rows.is_empty(), "{rows:?}");
        assert_eq!((added, removed), (0, 0));
    }

    #[test]
    fn replacement_pairs_get_word_level_emphasis() {
        let (rows, _, _) = diff_rows("let x = 1;\n", "let x = 42;\n");
        let del = rows.iter().find(|r| r.kind == DiffRowKind::Del).unwrap();
        let add = rows.iter().find(|r| r.kind == DiffRowKind::Add).unwrap();
        // The changed span covers just the value, not the whole line.
        let (ds, de) = del.emph.expect("del emphasis");
        let (as_, ae) = add.emph.expect("add emphasis");
        assert_eq!(&del.text[ds..de], "1");
        assert_eq!(&add.text[as_..ae], "42");
        // Completely different lines get no span highlight.
        let (rows, _, _) = diff_rows("aaaa\n", "zzzzzz\n");
        assert!(rows
            .iter()
            .filter(|r| r.kind != DiffRowKind::Gap)
            .all(|r| r.emph.is_none()));
    }

    #[test]
    fn char_emphasis_is_char_boundary_safe() {
        // Multibyte chars at the edit boundary must not split UTF-8.
        let e = char_emphasis("héllo wörld", "héllo wörms");
        if let Some(((s, ee), _)) = e {
            assert!("héllo wörld".is_char_boundary(s));
            assert!("héllo wörld".is_char_boundary(ee));
        }
        assert!(char_emphasis("", "").is_none());
    }

    #[test]
    fn paint_diff_rows_wraps_at_narrow_width_without_losing_gutter() {
        let old = "let wind_speed_unit = \"km/h\";\n";
        let new = "let wind_label = \"kmh\";\nlet wind_speed_unit = \"km/h\";\n";
        let (rows, _, _) = diff_rows(old, new);
        let painted = paint_diff_rows_with_width(&rows, 59);
        let plain = tui::strip_ansi(&painted);
        assert!(plain.contains("wind_speed_unit"), "{plain}");
        for line in plain.lines() {
            assert!(
                line.is_empty() || tui::str_width(line) <= 59,
                "too wide: {line:?}"
            );
            if line.contains("wind_") && line.contains('│') {
                assert!(line.starts_with("  "), "gutter lost: {line:?}");
            }
        }
        let cont = plain
            .lines()
            .filter(|l| l.contains('│') && l.contains("wind_"))
            .collect::<Vec<_>>();
        assert!(cont.len() >= 2, "{plain}");
    }

    // A wrapped changed row keeps its tint to the terminal edge on every
    // row, and the emphasis on the changed span wherever the wrap put it.
    #[test]
    fn paint_diff_rows_keeps_tint_and_emphasis_on_wrapped_rows() {
        let old = "let greeting = \"hello there, how are you today, old friend\";\n";
        let new = "let greeting = \"hello there, how are you today, new friend\";\n";
        let (rows, _, _) = diff_rows(old, new);
        let painted = paint_diff_rows_with_width(&rows, 40);
        let plain = tui::strip_ansi(&painted);
        for line in plain.lines() {
            assert_eq!(tui::str_width(line), 40, "not to the edge: {line:?}");
        }
        assert!(
            painted.contains(&tui::diff_del_emph_span("old")),
            "{painted:?}"
        );
        assert!(
            painted.contains(&tui::diff_add_emph_span("new")),
            "{painted:?}"
        );
        let joined: String = plain
            .lines()
            .filter_map(|l| l.split_once('│').map(|(_, t)| t.trim().to_string()))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            joined.contains("old friend") && joined.contains("new friend"),
            "{plain}"
        );
    }

    #[test]
    fn paint_diff_rows_shows_gutter_signs_and_padding() {
        let (rows, _, _) = diff_rows("a\nb\nc", "a\nX\nc");
        let painted = paint_diff_rows(&rows);
        let plain = crate::tui::strip_ansi(&painted);
        assert!(plain.contains("- b"), "{plain}");
        assert!(plain.contains("+ X"), "{plain}");
        assert!(plain.contains('│'), "{plain}");
        assert!(plain.contains('1') && plain.contains('3'), "{plain}");
        assert_eq!(paint_diff_rows(&[]), "");
    }

    #[test]
    fn diff_ops_falls_back_for_huge_inputs() {
        // 600×600 disjoint lines exceed LCS_MAX_CELLS → remove-all/add-all.
        let o: Vec<String> = (0..600).map(|i| format!("old{i}")).collect();
        let n: Vec<String> = (0..600).map(|i| format!("new{i}")).collect();
        let or: Vec<&str> = o.iter().map(String::as_str).collect();
        let nr: Vec<&str> = n.iter().map(String::as_str).collect();
        let ops = diff_ops(&or, &nr);
        assert_eq!(ops.iter().filter(|(k, _)| *k == '-').count(), 600);
        assert_eq!(ops.iter().filter(|(k, _)| *k == '+').count(), 600);
    }

    #[test]
    fn lcs_ops_emits_delete_before_insert_on_replace() {
        let ops = lcs_ops(&["old"], &["new"]);
        assert_eq!(ops, vec![('-', "old"), ('+', "new")]);
    }
}
