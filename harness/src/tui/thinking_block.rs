//! One dimmed reasoning block per model step — separate from reply text.

use super::*;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum LineKind {
    #[default]
    Normal,
    ThinkHeader(u32),
    ThinkBody(u32),
    /// A line that may be rewritten later (`marks::amend_marked`).
    Mark(u32),
    /// The invisible start of a run of lines that goes away when answered.
    Fence(u32),
    /// Taken back: an answered prompt's legend and echo.
    Gone,
    /// The one line a folded run of command output shows, and its lines.
    OutHead(u32),
    OutBody(u32),
}

// A block is found by its id on the transcript's lines, never by a line
// index: lines leave the front at the line cap and a stream line can be
// retracted, so an index kept here would come to name some other line.
#[derive(Debug)]
pub(super) struct ThinkingBlockMeta {
    pub id: u32,
    pub body_lines: usize,
}

// Only the newest block can be toggled, so older entries are dropped.
const KEPT_BLOCKS: usize = 64;

pub(super) struct ThinkingState {
    pub collapsed: HashSet<u32>,
    pub blocks: Vec<ThinkingBlockMeta>,
    open: Option<u32>,
    next_id: u32,
    // Alt+t: finished blocks stay open instead of folding to one line.
    show_all: bool,
    // Folded command output: each run's id and line count, and whether
    // Alt+o has them open.
    pub out_blocks: Vec<(u32, usize)>,
    pub out_open: bool,
}

impl ThinkingState {
    pub(super) fn new() -> Self {
        Self {
            collapsed: HashSet::new(),
            blocks: Vec::new(),
            open: None,
            next_id: 0,
            show_all: false,
            out_blocks: Vec::new(),
            out_open: false,
        }
    }

    /// The transcript was emptied: no block has lines any more. Ids go on
    /// counting, so nothing can match a block from before.
    pub(super) fn reset(&mut self) {
        self.collapsed.clear();
        self.blocks.clear();
        self.open = None;
        self.out_blocks.clear();
    }

    pub(super) fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }
}

fn header_index(text: &Transcript, id: u32) -> Option<usize> {
    text.kinds
        .iter()
        .rposition(|k| *k == LineKind::ThinkHeader(id))
}

pub(super) fn strip_work_label(s: &str) -> &str {
    s.strip_prefix(crate::provider::WORK_LINE_PREFIX)
        .unwrap_or(s)
}

fn thinking_header(body_lines: usize, collapsed: bool) -> String {
    let glyph = if collapsed { "▸" } else { "▾" };
    if collapsed {
        return dim(&format!(
            "  {glyph} thought, {body_lines} line{}",
            if body_lines == 1 { "" } else { "s" }
        ));
    }
    let tail = if body_lines == 0 {
        String::new()
    } else {
        format!(" {glyph}")
    };
    format!("  {} {}", accent("☷"), dim(&format!("thinking{tail}")))
}

pub fn push_thinking_line(content: &str) {
    let content = strip_work_label(content.trim_end());
    if content.is_empty() {
        return;
    }
    // Blocks live in the full-screen transcript. A captured run and line
    // mode (--plain, a pipe) print each line as it comes, as before.
    if capturing() || !ALT_SCREEN.load(Ordering::Relaxed) {
        write_stream(&format!("  {} {}\n", dim("☷"), render_md_dim_line(content)));
        return;
    }
    push_thinking_block_line(content);
    request_frame();
}

pub(super) fn push_thinking_block_line(content: &str) {
    screen::with(|s| {
        let id = match s.thinking.open {
            Some(id) => id,
            None => {
                let id = s.thinking.alloc_id();
                s.thinking.open = Some(id);
                // The "· thinking" line a request announces itself with
                // becomes the block's header: one line says it, not two.
                let text = &mut s.transcript.text;
                let announced = text.len().checked_sub(1).filter(|&i| {
                    text.kinds[i] == LineKind::Normal
                        && strip_ansi(&text.lines[i]).trim() == "· thinking"
                });
                match announced {
                    Some(i) => {
                        text.set_kind(i, thinking_header(0, false), LineKind::ThinkHeader(id))
                    }
                    None => s.transcript.push_kind(
                        thinking_header(0, false),
                        LineKind::ThinkHeader(id),
                        true,
                    ),
                }
                s.thinking
                    .blocks
                    .push(ThinkingBlockMeta { id, body_lines: 0 });
                if s.thinking.blocks.len() > KEPT_BLOCKS {
                    s.thinking.blocks.remove(0);
                }
                id
            }
        };
        let collapsed = s.thinking.collapsed.contains(&id);
        let row = format!("    {}", render_md_dim_line(content));
        s.transcript
            .push_kind(row, LineKind::ThinkBody(id), !collapsed);
        if let Some(b) = s.thinking.blocks.iter_mut().find(|b| b.id == id) {
            b.body_lines += 1;
            let header = thinking_header(b.body_lines, collapsed);
            if let Some(i) = header_index(&s.transcript.text, id) {
                s.transcript
                    .text
                    .set_kind(i, header, LineKind::ThinkHeader(id));
            }
        }
    });
}

fn set_header(s: &mut screen::Screen, id: u32) {
    let Some(b) = s.thinking.blocks.iter().find(|b| b.id == id) else {
        return;
    };
    let header = thinking_header(b.body_lines, s.thinking.collapsed.contains(&id));
    if let Some(i) = header_index(&s.transcript.text, id) {
        s.transcript
            .text
            .set_kind(i, header, LineKind::ThinkHeader(id));
    }
}

/// The step's reasoning is over: the block folds to its header, so the
/// transcript keeps the answer and the work in view. Alt+t opens them.
pub fn close_thinking_step() {
    let folded = screen::with(|s| {
        let Some(id) = s.thinking.open.take() else {
            return false;
        };
        if s.thinking.show_all {
            return false;
        }
        s.thinking.collapsed.insert(id);
        set_header(s, id);
        s.transcript.forget_painted();
        true
    });
    if folded && ALT_SCREEN.load(Ordering::Relaxed) {
        request_frame();
    }
}

/// Alt+t: open every thinking block, or fold them all again.
pub fn toggle_thinking_collapse() -> bool {
    let toggled = screen::with(|s| {
        s.thinking
            .blocks
            .retain(|b| header_index(&s.transcript.text, b.id).is_some());
        if s.thinking.blocks.is_empty() {
            return false;
        }
        s.thinking.show_all = !s.thinking.show_all;
        let ids: Vec<u32> = s.thinking.blocks.iter().map(|b| b.id).collect();
        for id in ids {
            if s.thinking.show_all {
                s.thinking.collapsed.remove(&id);
            } else if s.thinking.open != Some(id) {
                s.thinking.collapsed.insert(id);
            }
            set_header(s, id);
        }
        true
    });
    if toggled {
        screen::with(|s| s.transcript.forget_painted());
        render_output();
    }
    toggled
}

pub(super) fn line_visible(kind: LineKind, collapsed: &HashSet<u32>) -> bool {
    match kind {
        LineKind::ThinkBody(id) | LineKind::OutBody(id) => !collapsed.contains(&id),
        LineKind::Fence(_) | LineKind::Gone => false,
        _ => true,
    }
}
