//! Lines the transcript can change after they are shown: a call's header
//! gains its result, and an answered prompt's legend goes away. Found by a
//! kind on the line, never by index (lines leave the front at the cap).
//! Only the full-screen view can do either; elsewhere lines stay as printed.

use super::thinking_block::LineKind;
use super::*;
use std::sync::atomic::AtomicU32;

static NEXT: AtomicU32 = AtomicU32::new(1);
// Set by the first fence: until then no line is hidden by this module, and
// a frame need not look.
static HIDDEN: AtomicBool = AtomicBool::new(false);

pub(super) fn any_hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

fn rewritable() -> bool {
    ALT_SCREEN.load(Ordering::Relaxed) && !capturing()
}

/// Shows `s` as a line that `amend_marked` can rewrite. None where it
/// cannot be: the line is shown as any other.
pub fn line_marked(s: &str) -> Option<u32> {
    if !rewritable() || s.contains('\n') {
        line(s);
        return None;
    }
    let id = screen::with(|scr| mark_in(scr, s));
    request_frame();
    Some(id)
}

/// Rewrites the marked line, once. False when it is gone.
pub fn amend_marked(id: u32, s: &str) -> bool {
    let done = screen::with(|scr| amend_in(scr, id, s));
    if done {
        request_frame();
    }
    done
}

/// Starts a run of lines to take back with `retract_from`.
pub fn fence() -> Option<u32> {
    rewritable().then(|| screen::with(fence_in))
}

/// Takes back every line shown since `fence` returned `id`.
pub fn retract_from(id: Option<u32>) {
    if id.is_some_and(|id| screen::with(|scr| retract_in(scr, id))) {
        request_frame();
    }
}

pub(super) fn mark_in(scr: &mut screen::Screen, s: &str) -> u32 {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    scr.transcript
        .push_kind(s.to_string(), LineKind::Mark(id), true);
    id
}

pub(super) fn amend_in(scr: &mut screen::Screen, id: u32, s: &str) -> bool {
    let text = &mut scr.transcript.text;
    let Some(i) = text.kinds.iter().rposition(|k| *k == LineKind::Mark(id)) else {
        return false;
    };
    text.set_kind(i, s.to_string(), LineKind::Normal);
    scr.transcript.forget_painted();
    true
}

pub(super) fn fence_in(scr: &mut screen::Screen) -> u32 {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    HIDDEN.store(true, Ordering::Relaxed);
    scr.transcript
        .push_kind(String::new(), LineKind::Fence(id), false);
    id
}

pub(super) fn retract_in(scr: &mut screen::Screen, id: u32) -> bool {
    let kinds = &mut scr.transcript.text.kinds;
    let Some(i) = kinds.iter().rposition(|k| *k == LineKind::Fence(id)) else {
        return false;
    };
    for k in kinds.iter_mut().skip(i) {
        *k = LineKind::Gone;
    }
    scr.transcript.invalidate_stream_line();
    scr.transcript.forget_painted();
    true
}

// ── folded command output ───────────────────────────────────────────────────

fn out_head(n: usize, open: bool) -> String {
    let glyph = if open { "▾" } else { "▸" };
    let lines = if n == 1 { "line" } else { "lines" };
    let key = if open { "" } else { " · Alt+o" };
    dim(&format!("    {glyph} {n} earlier {lines}{key}"))
}

/// Shows `earlier` as one line that Alt+o opens, for the part of a
/// command's output above its last lines. False where it cannot fold: the
/// caller says how many lines it left out instead.
/// Whether this screen can fold lines and open them again.
pub fn foldable() -> bool {
    rewritable()
}

pub fn line_folded(earlier: &[String]) -> bool {
    if !rewritable() || earlier.is_empty() {
        return false;
    }
    screen::with(|scr| fold_in(scr, earlier));
    request_frame();
    true
}

pub(super) fn fold_in(scr: &mut screen::Screen, earlier: &[String]) -> u32 {
    let id = scr.thinking.alloc_id();
    let open = scr.thinking.out_open;
    if !open {
        scr.thinking.collapsed.insert(id);
    }
    scr.thinking.out_blocks.push((id, earlier.len()));
    scr.transcript
        .push_kind(out_head(earlier.len(), open), LineKind::OutHead(id), true);
    for l in earlier {
        scr.transcript
            .push_kind(l.clone(), LineKind::OutBody(id), open);
    }
    id
}

/// Alt+o: open every folded run of command output, or fold them again.
pub fn toggle_output_fold() -> bool {
    let toggled = screen::with(toggle_out_in);
    if toggled {
        render_output();
    }
    toggled
}

pub(super) fn toggle_out_in(scr: &mut screen::Screen) -> bool {
    let text = &scr.transcript.text;
    let alive = |id: u32| text.kinds.iter().any(|k| *k == LineKind::OutHead(id));
    let blocks: Vec<(u32, usize)> = scr
        .thinking
        .out_blocks
        .iter()
        .copied()
        .filter(|(id, _)| alive(*id))
        .collect();
    scr.thinking.out_blocks = blocks.clone();
    if blocks.is_empty() {
        return false;
    }
    let open = !scr.thinking.out_open;
    scr.thinking.out_open = open;
    for (id, n) in blocks {
        if open {
            scr.thinking.collapsed.remove(&id);
        } else {
            scr.thinking.collapsed.insert(id);
        }
        let text = &mut scr.transcript.text;
        if let Some(i) = text.kinds.iter().rposition(|k| *k == LineKind::OutHead(id)) {
            text.set_kind(i, out_head(n, open), LineKind::OutHead(id));
        }
    }
    scr.transcript.forget_painted();
    true
}
