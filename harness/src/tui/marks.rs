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
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    screen::with(|scr| {
        scr.transcript
            .push_kind(s.to_string(), LineKind::Mark(id), true)
    });
    request_frame();
    Some(id)
}

/// Rewrites the marked line, once. False when it is gone.
pub fn amend_marked(id: u32, s: &str) -> bool {
    let done = screen::with(|scr| {
        let text = &mut scr.transcript.text;
        let Some(i) = text.kinds.iter().rposition(|k| *k == LineKind::Mark(id)) else {
            return false;
        };
        text.set_kind(i, s.to_string(), LineKind::Normal);
        scr.transcript.forget_painted();
        true
    });
    if done {
        request_frame();
    }
    done
}

/// Starts a run of lines to take back with `retract_from`.
pub fn fence() -> Option<u32> {
    if !rewritable() {
        return None;
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    HIDDEN.store(true, Ordering::Relaxed);
    screen::with(|scr| {
        scr.transcript
            .push_kind(String::new(), LineKind::Fence(id), false)
    });
    Some(id)
}

/// Takes back every line shown since `fence` returned `id`.
pub fn retract_from(id: Option<u32>) {
    let Some(id) = id else {
        return;
    };
    let done = screen::with(|scr| {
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
    });
    if done {
        request_frame();
    }
}
