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

#[derive(Debug)]
pub(super) struct ThinkingBlockMeta {
    pub id: u32,
    pub header_line: usize,
    pub body_lines: usize,
}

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

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }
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
    screen::with(|s| {
        let id = if let Some(id) = s.thinking.open {
            id
        } else {
            let id = s.thinking.alloc_id();
            s.thinking.open = Some(id);
            let header = thinking_header(0, false);
            let idx = s.transcript.text.len();
            s.transcript
                .text
                .push_with_kind(header, LineKind::ThinkHeader(id));
            s.thinking.blocks.push(ThinkingBlockMeta {
                id,
                header_line: idx,
                body_lines: 0,
            });
            id
        };
        let row = format!("    {}", render_md_dim_line(content));
        s.transcript
            .text
            .push_with_kind(row, LineKind::ThinkBody(id));
        if let Some(b) = s.thinking.blocks.iter_mut().find(|b| b.id == id) {
            b.body_lines += 1;
            let collapsed = s.thinking.collapsed.contains(&id);
            let header = thinking_header(b.body_lines, collapsed);
            s.transcript
                .text
                .set_kind(b.header_line, header, LineKind::ThinkHeader(id));
        }
    });
    if ALT_SCREEN.load(Ordering::Relaxed) {
        request_frame();
    }
}

pub fn close_thinking_step() {
    screen::with(|s| {
        if let Some(id) = s.thinking.open.take() {
            if let Some(b) = s.thinking.blocks.iter().find(|b| b.id == id) {
                if b.body_lines == 0 {
                    s.transcript.text.remove_with_kind(b.header_line);
                    s.thinking.blocks.retain(|x| x.id != id);
                    s.thinking.collapsed.remove(&id);
                }
            }
        }
    });
}

pub fn toggle_thinking_collapse() -> bool {
    let toggled = screen::with(|s| {
        let Some(block) = s.thinking.blocks.last() else {
            return false;
        };
        let (id, body_lines, header_line) = (block.id, block.body_lines, block.header_line);
        let collapsed = if s.thinking.collapsed.contains(&id) {
            s.thinking.collapsed.remove(&id);
            false
        } else {
            s.thinking.collapsed.insert(id);
            true
        };
        let header = thinking_header(body_lines, collapsed);
        s.transcript
            .text
            .set_kind(header_line, header, LineKind::ThinkHeader(id));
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
