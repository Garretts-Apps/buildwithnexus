//! One dimmed reasoning block per model step — separate from reply text.

use super::*;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum LineKind {
    #[default]
    Normal,
    ThinkHeader(u32),
    ThinkBody(u32),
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
}

impl ThinkingState {
    pub(super) fn new() -> Self {
        Self {
            collapsed: HashSet::new(),
            blocks: Vec::new(),
            open: None,
            next_id: 0,
        }
    }

    /// The transcript was emptied: no block has lines any more. Ids go on
    /// counting, so nothing can match a block from before.
    pub(super) fn reset(&mut self) {
        self.collapsed.clear();
        self.blocks.clear();
        self.open = None;
    }

    fn alloc_id(&mut self) -> u32 {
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
    let tail = if body_lines == 0 {
        String::new()
    } else if collapsed {
        format!(
            "  {glyph} {body_lines} line{}",
            if body_lines == 1 { "" } else { "s" }
        )
    } else {
        format!("  {glyph}")
    };
    format!("  {} thinking{tail}", accent("☷"))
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
                s.transcript
                    .push_kind(thinking_header(0, false), LineKind::ThinkHeader(id), true);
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

pub fn close_thinking_step() {
    screen::with(|s| s.thinking.open = None);
}

pub fn toggle_thinking_collapse() -> bool {
    let toggled = screen::with(|s| {
        // The newest block whose header is still in the transcript.
        while let Some(b) = s.thinking.blocks.last() {
            if header_index(&s.transcript.text, b.id).is_some() {
                break;
            }
            let id = b.id;
            s.thinking.blocks.pop();
            s.thinking.collapsed.remove(&id);
        }
        let Some(block) = s.thinking.blocks.last() else {
            return false;
        };
        let (id, body_lines) = (block.id, block.body_lines);
        let Some(i) = header_index(&s.transcript.text, id) else {
            return false;
        };
        let collapsed = if s.thinking.collapsed.remove(&id) {
            false
        } else {
            s.thinking.collapsed.insert(id);
            true
        };
        let header = thinking_header(body_lines, collapsed);
        s.transcript
            .text
            .set_kind(i, header, LineKind::ThinkHeader(id));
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
        LineKind::ThinkBody(id) => !collapsed.contains(&id),
        _ => true,
    }
}
