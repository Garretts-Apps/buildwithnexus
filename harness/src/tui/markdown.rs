//! Streaming Markdown: the line renderer, code blocks and pipe tables.

use super::*;

// ── streaming markdown / code-block renderer ─────────────────────────────────
// Feeds line-by-line through assistant streaming output. The open line is
// buffered until its newline arrives, then rendered through the markdown
// pipeline before being committed to the transcript; in the alt-screen TUI the
// raw in-progress line is echoed live and swapped for the rendered form on
// commit. Triple-backtick fenced code blocks are rendered with a box border
// (fence markers never shown raw), and each block is automatically copied to
// the clipboard via OSC 52 (supported by iTerm2, kitty, Alacritty, WezTerm,
// macOS Terminal 2.12+, and most modern terminals).
//
// Usage: create one per assistant turn, call push() for each streamed chunk,
// call flush() after streaming ends.

pub(super) enum StreamState {
    Normal,
    InCode {
        lang: String,
        tick: char,
        // json / tool-call fences stay buffered until they can be classified,
        // so a protocol block never flashes onto the transcript.
        hold: bool,
        lines: Vec<String>,
        hi: crate::highlight::State,
        header: bool,
    },
    MaybeJson {
        lines: Vec<String>,
    },
    // A pipe table being collected; rendered as one aligned block when the
    // first non-table line (or the end of the stream) arrives.
    InTable {
        rows: Vec<String>,
    },
}

pub struct StreamRenderer {
    pub(super) pending: String,
    pub(super) state: StreamState,
    pub(super) w: usize, // terminal width cap for box drawing
    // Byte length of the `pending` prefix already echoed raw to the open
    // transcript line (alt-screen only; see echo_partial()).
    pub(super) shown: usize,
    // Committed lines land here instead of the live transcript under test,
    // so chunk-split behaviour is assertable without a terminal.
    #[cfg(test)]
    pub(super) sink: Vec<String>,
    // A transcript of its own in place of the screen's, for the benches and
    // tests: the open line is echoed into it as the alt-screen TUI echoes
    // into the screen, without a terminal or a frame.
    pub(super) local: Option<Box<screen::TranscriptState>>,
    // Wall-clock time of the live preview's last full re-render (see
    // `echo_partial`'s `due` check). `None` means it has never rendered yet.
    live_render_at: Option<std::time::Instant>,
}

impl Default for StreamRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamRenderer {
    pub fn new() -> Self {
        let w = term_size().0 as usize;
        StreamRenderer {
            pending: String::new(),
            state: StreamState::Normal,
            w,
            shown: 0,
            #[cfg(test)]
            sink: Vec::new(),
            local: None,
            live_render_at: None,
        }
    }

    // A renderer that echoes and commits into its own transcript, wrapped at
    // `width`, as the alt-screen TUI does into the screen's.
    pub(super) fn with_local(width: usize) -> Self {
        let mut t = screen::TranscriptState::new();
        t.text.ensure_width(width);
        StreamRenderer {
            w: width,
            local: Some(Box::new(t)),
            ..Self::new()
        }
    }

    // Commit one already-rendered line to the transcript.
    pub(super) fn emit(&mut self, s: &str) {
        #[cfg(test)]
        self.sink.push(s.to_string());
        match self.local.as_mut() {
            Some(t) => t.push_lines(s),
            #[cfg(not(test))]
            None => line(s),
            #[cfg(test)]
            None => {}
        }
    }

    // The open line's rendered form replaces its echo (commit_stream_line).
    fn commit_line(&mut self, rendered: &str) {
        match self.local.as_mut() {
            Some(t) => {
                if !t.commit_stream(rendered) {
                    t.push_lines(rendered);
                }
            }
            None => commit_stream_line(rendered),
        }
    }

    // The open line's echo is taken back (retract_stream_line).
    fn retract_line(&mut self) {
        match self.local.as_mut() {
            Some(t) => t.retract_stream(),
            None => retract_stream_line(),
        }
    }

    pub fn push(&mut self, chunk: &str) {
        self.pending.push_str(&sanitize_terminal(chunk));
        self.drain(false);
    }

    // Call after the stream ends to flush any partial last line.
    pub fn flush(&mut self) {
        self.drain(true);
    }

    pub(super) fn drain(&mut self, end: bool) {
        loop {
            match self.pending.find('\n') {
                Some(nl) => {
                    // Take the line out in place; the rest is not copied.
                    let mut line_text: String = self.pending.drain(..=nl).collect();
                    line_text.pop(); // the '\n'
                                     // Any echoed raw prefix belongs to this line; the next
                                     // line starts un-echoed.
                    let had_partial = std::mem::take(&mut self.shown) > 0;
                    self.process_line(&line_text, had_partial);
                }
                None if end && !self.pending.is_empty() => {
                    let last = std::mem::take(&mut self.pending);
                    let had_partial = std::mem::take(&mut self.shown) > 0;
                    self.process_line(&last, had_partial);
                    break;
                }
                None => break,
            }
        }
        if end {
            self.finish_state();
        } else {
            self.echo_partial();
        }
    }

    // Show the open line. Plain prose is appended, so the wrap cache only
    // walks the new bytes. A line that already contains markdown is replaced
    // in place with its rendered form: one transcript line, not the history.
    // Alt-screen only. A fence opener, a table row, or protocol JSON is held
    // until the newline, because it may never be shown.
    pub(super) fn echo_partial(&mut self) {
        let live = self.local.is_some() || (ALT_SCREEN.load(Ordering::Relaxed) && !capturing());
        if !live || self.pending.is_empty() {
            return;
        }
        // A long line streamed in small chunks would otherwise re-render
        // its whole pending text from scratch (or, in an open fence,
        // re-highlight the whole buffered code) on every chunk: the cost
        // per chunk grows with the line's length so far, O(chunks² ) over
        // the line (bench_stream_md). The paint loop only shows a frame
        // every FRAME_MS anyway (`frame_due`/`request_frame`, this module's
        // parent), so recomputing a live preview faster than that is pure
        // waste; bound it to the same cadence. This only throttles the
        // in-progress preview — the committed line, rendered from scratch
        // in `process_line` on the line's newline, is unaffected and always
        // correct regardless of how often the preview updated meanwhile.
        let due = self
            .live_render_at
            .is_none_or(|t| t.elapsed().as_millis() as u64 >= FRAME_MS);
        match &self.state {
            StreamState::Normal => {
                let head = self.pending.trim_start();
                if head.starts_with('`')
                    || head.starts_with('~')
                    || head.starts_with('{')
                    || head.starts_with('[')
                    || head.starts_with('|')
                {
                    return;
                }
                if !needs_live_md(&self.pending) {
                    if self.pending.len() > self.shown {
                        match self.local.as_mut() {
                            Some(t) => t.stream(&self.pending[self.shown..]),
                            None => write_stream(&self.pending[self.shown..]),
                        }
                        self.shown = self.pending.len();
                    }
                    return;
                }
                if !due {
                    return;
                }
                let rendered = render_md_line_at(&self.pending, self.w);
                self.live_render_at = Some(std::time::Instant::now());
                self.show_rendered(&rendered);
            }
            StreamState::InCode {
                lang,
                hold,
                hi,
                header,
                ..
            } if !hold && *header => {
                if !due {
                    return;
                }
                let mut st = *hi;
                let rows = paint_code_rows(lang, &self.pending, self.w, &mut st);
                if let Some(row) = rows.first() {
                    self.live_render_at = Some(std::time::Instant::now());
                    self.show_rendered(row);
                }
            }
            _ => {}
        }
    }

    fn show_rendered(&mut self, rendered: &str) {
        if let Some(t) = self.local.as_mut() {
            t.show_open(rendered);
        } else if screen::with(|s| s.transcript.show_open(rendered)) {
            request_frame();
        }
        self.shown = self.pending.len().max(1);
    }

    pub(super) fn process_line(&mut self, text: &str, had_partial: bool) {
        // Pull out the current state so we can unconditionally assign self.state below.
        let state = std::mem::replace(&mut self.state, StreamState::Normal);
        match state {
            StreamState::Normal => {
                if let Some((tick, lang)) = fence_open(text) {
                    // Fence markers are chrome — pull back any echoed raw prefix.
                    if had_partial {
                        self.retract_line();
                    }
                    // json and tool-call fences stay buffered until the close
                    // so a protocol block never lands in the transcript. Every
                    // other fence is drawn as it arrives, including while the
                    // closing marker is still missing.
                    let hold = fence_holds(&lang);
                    if !hold {
                        self.emit(&code_box_header(&lang, self.w));
                    }
                    self.state = StreamState::InCode {
                        lang,
                        tick,
                        hold,
                        lines: Vec::new(),
                        hi: crate::highlight::State::default(),
                        header: !hold,
                    };
                } else if starts_like_top_level_json(text) {
                    if had_partial {
                        self.retract_line();
                    }
                    let lines = vec![text.to_string()];
                    self.state = StreamState::MaybeJson { lines };
                    self.try_flush_maybe_json(false);
                } else if is_table_row(text) {
                    // The raw row was echoed live; it is replaced by the
                    // aligned table once the block is complete.
                    if had_partial {
                        self.retract_line();
                    }
                    self.state = StreamState::InTable {
                        rows: vec![text.to_string()],
                    };
                } else {
                    // Regular text: preserve blank lines; render markdown
                    // formatting. If the raw partial was echoed live, swap it
                    // for the rendered form instead of appending a duplicate.
                    let rendered = render_md_line(text);
                    if had_partial {
                        self.commit_line(&rendered);
                    } else {
                        self.emit(&rendered);
                    }
                    self.state = StreamState::Normal;
                }
            }
            StreamState::InCode {
                lang,
                tick,
                hold,
                mut lines,
                mut hi,
                header,
            } => {
                if fence_close(text, tick) {
                    if had_partial {
                        self.retract_line();
                    }
                    if hold {
                        let code = lines.join("\n");
                        if !is_tool_call_json_block(&lang, &code) {
                            self.render_code_block(&lang, &lines);
                        }
                    } else if header {
                        self.emit(&code_box_footer(self.w));
                    }
                    self.state = StreamState::Normal;
                } else if hold {
                    lines.push(text.to_string());
                    self.state = StreamState::InCode {
                        lang,
                        tick,
                        hold,
                        lines,
                        hi,
                        header,
                    };
                } else {
                    let rows = paint_code_rows(&lang, text, self.w, &mut hi);
                    self.commit_rows(&rows, had_partial);
                    self.state = StreamState::InCode {
                        lang,
                        tick,
                        hold,
                        lines,
                        hi,
                        header,
                    };
                }
            }
            StreamState::MaybeJson { mut lines } => {
                lines.push(text.to_string());
                self.state = StreamState::MaybeJson { lines };
                self.try_flush_maybe_json(false);
            }
            StreamState::InTable { mut rows } => {
                if is_table_row(text) {
                    rows.push(text.to_string());
                    self.state = StreamState::InTable { rows };
                } else {
                    // The line that ends the table was echoed raw as the
                    // open stream line; pull it back so the table lands
                    // first, then render that line normally.
                    if had_partial {
                        self.retract_line();
                    }
                    self.emit(&render_table(&rows, self.w).join("\n"));
                    self.state = StreamState::Normal;
                    self.process_line(text, false);
                }
            }
        }
    }

    pub(super) fn finish_state(&mut self) {
        let state = std::mem::replace(&mut self.state, StreamState::Normal);
        match state {
            StreamState::Normal => {}
            StreamState::InCode {
                lang,
                lines,
                hold,
                header,
                ..
            } => {
                if hold {
                    let code = lines.join("\n");
                    if !is_tool_call_json_block(&lang, &code) {
                        self.render_code_block(&lang, &lines);
                    }
                } else if header {
                    // The rows already streamed stay. Close the border so an
                    // unclosed fence does not run into the next paragraph.
                    self.emit(&code_box_footer(self.w));
                }
            }
            StreamState::MaybeJson { lines } => {
                self.state = StreamState::MaybeJson { lines };
                self.try_flush_maybe_json(true);
            }
            StreamState::InTable { rows } => {
                self.emit(&render_table(&rows, self.w).join("\n"));
            }
        }
    }

    pub(super) fn try_flush_maybe_json(&mut self, force: bool) {
        let state = std::mem::replace(&mut self.state, StreamState::Normal);
        let StreamState::MaybeJson { lines } = state else {
            self.state = state;
            return;
        };
        let joined = lines.join("\n");
        match serde_json::from_str::<serde_json::Value>(joined.trim()) {
            Ok(value) => {
                if !json_value_looks_like_tool_call(&value) {
                    self.render_plain_lines(&lines);
                }
                self.state = StreamState::Normal;
            }
            Err(_) if force || maybe_json_buffer_is_too_large(&lines) => {
                self.render_plain_lines(&lines);
                self.state = StreamState::Normal;
            }
            Err(_) => {
                self.state = StreamState::MaybeJson { lines };
            }
        }
    }

    pub(super) fn render_plain_lines(&mut self, lines: &[String]) {
        for text in lines {
            let rendered = render_md_line(text);
            self.emit(&rendered);
        }
    }

    pub(super) fn render_code_block(&mut self, lang: &str, lines: &[String]) {
        // One emit for the whole block: line() splits on '\n', and a single
        // call means one repaint instead of one per code row.
        self.emit(&paint_fenced(lang, lines, self.w).join("\n"));
    }

    fn commit_rows(&mut self, rows: &[String], had_partial: bool) {
        if rows.is_empty() {
            return;
        }
        if had_partial {
            self.commit_line(&rows[0]);
            if rows.len() > 1 {
                self.emit(&rows[1..].join("\n"));
            }
        } else {
            self.emit(&rows.join("\n"));
        }
    }
}

// A fence opener: ``` or ~~~, up to three spaces of indent, then a language tag.
pub(super) fn fence_open(text: &str) -> Option<(char, String)> {
    let trimmed = text.trim_start();
    if text.len() - trimmed.len() > 3 {
        return None;
    }
    let tick = trimmed.chars().next()?;
    if tick != '`' && tick != '~' {
        return None;
    }
    let n = trimmed.chars().take_while(|c| *c == tick).count();
    if n < 3 {
        return None;
    }
    let info = trimmed[tick.len_utf8() * n..].trim();
    if tick == '`' && info.contains('`') {
        return None;
    }
    Some((tick, info.to_string()))
}

pub(super) fn fence_close(text: &str, tick: char) -> bool {
    let t = text.trim().trim_end_matches('\r');
    !t.is_empty() && t.chars().all(|c| c == tick) && t.chars().count() >= 3
}

fn fence_holds(lang: &str) -> bool {
    let key = lang
        .trim()
        .split([' ', ':', ','])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        key.as_str(),
        "json" | "jsonc" | "tool_code" | "tools" | "tool_call" | "function"
    )
}

// True when the open line would look different once markdown is applied, so
// the raw tail cannot simply be appended.
fn needs_live_md(s: &str) -> bool {
    let t = s.trim_start();
    if t.starts_with('#')
        || t.starts_with('>')
        || t.starts_with("- ")
        || t.starts_with("* ")
        || t.starts_with("+ ")
        || looks_like_rule(t)
        || ordered_started(t)
    {
        return true;
    }
    s.bytes()
        .any(|b| matches!(b, b'*' | b'_' | b'`' | b'~' | b'[' | b'\\' | b'<'))
}

fn looks_like_rule(t: &str) -> bool {
    let mut marks = t.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next() else {
        return false;
    };
    matches!(first, '-' | '*' | '_')
        && marks.all(|c| c == first)
        && t.chars().filter(|c| *c == first).count() >= 3
}

fn ordered_started(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() && i < 9 && b[i].is_ascii_digit() {
        i += 1;
    }
    i > 0 && i + 1 < b.len() && (b[i] == b'.' || b[i] == b')') && b.get(i + 1) == Some(&b' ')
}

// Break `s` on token boundaries so a fenced line is not cut through an
// identifier or a string. A single token wider than `width` is the only
// split that lands inside a token: the row has nowhere else to put it.
fn wrap_tokens(s: &str, width: usize) -> Vec<String> {
    if s.is_empty() {
        return vec![String::new()];
    }
    if width == 0 || str_width(s) <= width {
        return vec![s.to_string()];
    }
    let mut out = Vec::new();
    let mut line = String::new();
    let mut line_w = 0usize;
    let mut rest = s;
    while !rest.is_empty() {
        let token = next_token(rest);
        let tw = str_width(token);
        let blank = token.chars().all(|c| c.is_whitespace());
        if !blank && line_w > 0 && line_w + tw > width {
            out.push(std::mem::take(&mut line));
            line_w = 0;
        }
        if line_w == 0 && blank {
            rest = &rest[token.len()..];
            continue;
        }
        if tw > width && line_w == 0 {
            let (fit, more) = split_width(token, width);
            // A comment or a string is one token: cut it between words
            // where it has any, not at the last column.
            let at = fit.trim_end().rfind(' ').filter(|_| !more.starts_with(' '));
            match at.filter(|&at| !fit[..at].trim().is_empty()) {
                Some(at) => {
                    out.push(fit[..at].to_string());
                    rest = &rest[at + 1..];
                }
                None => {
                    out.push(fit);
                    rest = more;
                }
            }
            continue;
        }
        line.push_str(token);
        line_w += tw;
        rest = &rest[token.len()..];
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

fn next_token(s: &str) -> &str {
    let Some(c) = s.chars().next() else {
        return s;
    };
    if c.is_whitespace() {
        let n: usize = s
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| c.len_utf8())
            .sum();
        return &s[..n];
    }
    if c == '"' || c == '\'' || c == '`' {
        return string_token(s, c);
    }
    if s.starts_with("//") {
        return s;
    }
    // Looked for only behind a `/*`: searching every token's remainder for
    // `*/` made a long line cost its length squared.
    if s.starts_with("/*") {
        return s.find("*/").map_or(s, |end| &s[..end + 2]);
    }
    if is_token_ident(c) {
        let n: usize = s
            .chars()
            .take_while(|c| is_token_ident(*c))
            .map(|c| c.len_utf8())
            .sum();
        return &s[..n];
    }
    for glue in ["::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||"] {
        if s.starts_with(glue) {
            return &s[..glue.len()];
        }
    }
    &s[..c.len_utf8()]
}

fn is_token_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn string_token(s: &str, q: char) -> &str {
    let mut chars = s.char_indices();
    chars.next();
    let mut escaped = false;
    for (i, c) in chars {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if c == q {
            return &s[..i + c.len_utf8()];
        }
    }
    s
}

fn split_width(s: &str, width: usize) -> (String, &str) {
    let mut w = 0usize;
    for (i, c) in s.char_indices() {
        let cw = str_width(&c.to_string()).max(1);
        if w + cw > width && i > 0 {
            return (s[..i].to_string(), &s[i..]);
        }
        w += cw;
    }
    (s.to_string(), "")
}

fn style_code_piece(lang: &str, part: &str, st: &mut crate::highlight::State) -> String {
    if no_color() {
        return part.to_string();
    }
    let key = lang
        .trim()
        .split([' ', ':', ','])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if key == "diff" || key == "patch" {
        return if part.starts_with("+++") || part.starts_with("---") {
            bold(part)
        } else if part.starts_with('+') {
            green(part)
        } else if part.starts_with('-') {
            red(part)
        } else if part.starts_with("@@") {
            cyan(part)
        } else {
            part.to_string()
        };
    }
    if let Some(l) = crate::highlight::lang_for(lang) {
        return crate::highlight::highlight_line(l, part, st);
    }
    code_bg(part)
}

pub(super) fn paint_code_rows(
    lang: &str,
    line: &str,
    width: usize,
    st: &mut crate::highlight::State,
) -> Vec<String> {
    let inner = code_frame_inner(width);
    let expanded;
    let line = if line.contains('\t') {
        expanded = expand_tabs(line);
        expanded.as_str()
    } else {
        line
    };
    let parts = wrap_tokens(line, inner);
    if parts.is_empty() {
        return vec![code_box_line("", width)];
    }
    // The line is coloured whole and then cut into its rows: lexing each
    // row by itself painted the second row of a comment or a string as code.
    let styled = style_code_piece(lang, line, st);
    if parts.len() == 1 {
        return vec![code_box_line(&styled, width)];
    }
    match split_styled(&styled, &parts) {
        Some(rows) => rows.iter().map(|r| code_box_line(r, width)).collect(),
        None => parts.iter().map(|p| code_box_line(p, width)).collect(),
    }
}

// A tab in code is the spaces up to the next 8-column stop: the frame is
// measured in cells and a raw tab would push its right edge out.
fn expand_tabs(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 8);
    let mut col = 0usize;
    for c in line.chars() {
        if c == '\t' {
            let n = 8 - col % 8;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(c);
            col += char_width(c);
        }
    }
    out
}

// Cut `styled` (a coloured line) into the rows `parts` (its plain text,
// wrapped, with the blanks at each cut dropped). Each row is closed with a
// reset and the next one starts with the colours still in force. None when
// the two do not line up, which the caller answers with plain rows.
fn split_styled(styled: &str, parts: &[String]) -> Option<Vec<String>> {
    let mut rows = Vec::with_capacity(parts.len());
    let mut active = String::new();
    let mut it = styled.chars().peekable();
    for part in parts {
        let mut row = active.clone();
        let mut want = part.chars().peekable();
        while let Some(&w) = want.peek() {
            let c = it.next()?;
            if c == '\x1b' {
                let start = row.len();
                row.push(c);
                eat_escape(&mut it, Some(&mut row));
                let seq = &row[start..];
                if seq.ends_with('m') && seq.starts_with("\x1b[") {
                    if seq == "\x1b[0m" || seq == "\x1b[m" {
                        active.clear();
                    } else if seq == "\x1b[39m" {
                        // Default foreground: the colours before it are over.
                        active = active
                            .split_inclusive('m')
                            .filter(|s| !s.starts_with("\x1b[3") && !s.starts_with("\x1b[9"))
                            .collect();
                    } else {
                        active.push_str(seq);
                    }
                }
            } else if c == w {
                row.push(c);
                want.next();
            } else if !c.is_whitespace() {
                return None;
            }
        }
        if !active.is_empty() {
            row.push_str("\x1b[0m");
        }
        rows.push(row);
    }
    Some(rows)
}

pub(super) fn paint_fenced(lang: &str, lines: &[String], width: usize) -> Vec<String> {
    let mut rows = Vec::with_capacity(lines.len() + 2);
    rows.push(code_box_header(lang, width));
    let mut st = crate::highlight::State::default();
    for line in lines {
        rows.extend(paint_code_rows(lang, line, width, &mut st));
    }
    rows.push(code_box_footer(width));
    rows
}

// ── markdown pipe tables ─────────────────────────────────────────────────────
// `| a | b |` rows are collected and drawn as one aligned block: bold header,
// a `─┼─` rule where the `|---|` separator was, dim column bars, and cell
// alignment from `:--` / `:-:` / `--:`. Columns shrink (widest first, cut
// with `…`) rather than wrap when the table is wider than the terminal, so
// every row stays exactly one terminal row.

pub(super) fn is_table_row(l: &str) -> bool {
    let t = l.trim();
    t.len() > 1 && t.starts_with('|') && t[1..].contains('|')
}

pub(super) fn split_table_cells(l: &str) -> Vec<String> {
    let t = l.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    let mut in_code = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cur.push('|');
                chars.next();
            }
            '`' => {
                in_code = !in_code;
                cur.push(c);
            }
            '|' if !in_code => cells.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Align {
    Left,
    Center,
    Right,
}

// `|---|:--:|--:|` → per-column alignment, or None when this isn't a separator.
pub(super) fn table_separator(cells: &[String]) -> Option<Vec<Align>> {
    if cells.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(cells.len());
    for c in cells {
        let c = c.trim();
        let body = c.trim_start_matches(':').trim_end_matches(':');
        if body.is_empty() || !body.chars().all(|ch| ch == '-') {
            return None;
        }
        out.push(match (c.starts_with(':'), c.ends_with(':')) {
            (true, true) => Align::Center,
            (false, true) => Align::Right,
            _ => Align::Left,
        });
    }
    Some(out)
}

// Cut `styled` down to `target` columns. The ellipsis sits on the cut side, so
// a right-aligned column keeps its tail and a left-aligned column keeps its
// head. Header and body use the same rule.
fn fit_cell(styled: &str, target: usize, align: Align) -> String {
    let width = str_width(&strip_ansi(styled));
    if width <= target || target == 0 {
        return styled.to_string();
    }
    let room = target.saturating_sub(1);
    if room == 0 {
        return "…".to_string();
    }
    match align {
        Align::Right => format!("…{}", clip_ansi_tail(styled, room)),
        Align::Center if target >= 5 => {
            let keep = target - 2;
            let skip = width.saturating_sub(keep) / 2;
            let head = clip_ansi_line(styled, skip + keep);
            let mid = clip_ansi_tail(&head, keep);
            format!("…{mid}…")
        }
        Align::Left | Align::Center => format!("{}…", clip_ansi_line(styled, room)),
    }
}

pub(super) fn render_table(rows: &[String], w: usize) -> Vec<String> {
    let parsed: Vec<Vec<String>> = rows.iter().map(|r| split_table_cells(r)).collect();
    let mut aligns: Option<Vec<Align>> = None;
    let mut sep_at: Option<usize> = None;
    for (i, cells) in parsed.iter().enumerate() {
        if i <= 1 {
            if let Some(a) = table_separator(cells) {
                aligns = Some(a);
                sep_at = Some(i);
                break;
            }
        }
    }
    let ncols = parsed.iter().map(|c| c.len()).max().unwrap_or(0);
    if ncols == 0 {
        return rows.iter().map(|r| render_md_line(r)).collect();
    }
    // Format cells once; measure their visible width.
    let fmt: Vec<Vec<(String, usize)>> = parsed
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != sep_at)
        .map(|(_, cells)| {
            (0..ncols)
                .map(|j| {
                    let raw = cells.get(j).map(String::as_str).unwrap_or("");
                    let styled = format_inline_md(raw);
                    let width = str_width(&strip_ansi(&styled));
                    (styled, width)
                })
                .collect()
        })
        .collect();
    let mut widths: Vec<usize> = (0..ncols)
        .map(|j| fmt.iter().map(|r| r[j].1).max().unwrap_or(0).max(1))
        .collect();
    // Fit: indent 2 + "│ " … " │ " separators (3 per gap) must stay ≤ w.
    let chrome = 2 + 3 * ncols.saturating_sub(1);
    let avail = w.saturating_sub(chrome).max(ncols * 3);
    while widths.iter().sum::<usize>() > avail {
        let (idx, _) = widths
            .iter()
            .enumerate()
            .max_by_key(|(_, wd)| **wd)
            .unwrap_or((0, &0));
        if widths[idx] <= 3 {
            break;
        }
        widths[idx] -= 1;
    }
    let has_header = sep_at.is_some();
    let aligns = aligns.unwrap_or_else(|| vec![Align::Left; ncols]);
    let bar = dim("│");
    let mut out = Vec::with_capacity(fmt.len() + 1);
    for (ri, row) in fmt.iter().enumerate() {
        let mut line = String::from("  ");
        for (j, (styled, _)) in row.iter().enumerate() {
            let target = widths[j];
            let align = aligns.get(j).copied().unwrap_or(Align::Left);
            let cell = fit_cell(styled, target, align);
            let cw = str_width(&strip_ansi(&cell)).min(target);
            let cell = if has_header && ri == 0 {
                bold(&cell)
            } else {
                cell
            };
            let pad = target - cw;
            let (l, r) = match align {
                Align::Left => (0, pad),
                Align::Right => (pad, 0),
                Align::Center => (pad / 2, pad - pad / 2),
            };
            if j > 0 {
                line.push(' ');
                line.push_str(&bar);
                line.push(' ');
            }
            line.push_str(&" ".repeat(l));
            line.push_str(&cell);
            line.push_str(&" ".repeat(r));
        }
        out.push(line);
        if has_header && ri == 0 {
            let mut rule = String::from("  ");
            for (j, wd) in widths.iter().enumerate() {
                if j > 0 {
                    rule.push_str("─┼─");
                }
                rule.push_str(&"─".repeat(*wd));
            }
            out.push(dim(&rule));
        }
    }
    out
}

// Room for the code itself inside `  │ … │`.
fn code_frame_inner(w: usize) -> usize {
    w.saturating_sub(6).max(1)
}

// A closed frame exactly `w` columns wide: left rule, fill, right corner.
// `left_plain` is what the eye sees; `left_styled` is that text with colour.
fn frame_rule(left_plain: &str, left_styled: &str, right: &str, w: usize) -> String {
    let dashes = w.saturating_sub(str_width(left_plain) + str_width(right));
    format!("{left_styled}{}{}", dim(&"─".repeat(dashes)), dim(right))
}

// Bordered code-block chrome, shared by the streaming renderer and render_md().
// Both corners are on the row, so an 80-column terminal still shows the right
// one. The language name is the mark colour; the rule stays quiet.
pub(super) fn code_box_header(lang: &str, w: usize) -> String {
    let w = w.max(4);
    let mut label = lang.trim().to_string();
    loop {
        let left_plain = if label.is_empty() {
            "  ╭".to_string()
        } else {
            format!("  ╭─ {label} ")
        };
        if str_width(&left_plain) < w || label.is_empty() {
            let left_styled = if label.is_empty() {
                dim("  ╭")
            } else {
                format!("{}{}{}", dim("  ╭─ "), accent(&label), dim(" "))
            };
            return frame_rule(&left_plain, &left_styled, "╮", w);
        }
        label.pop();
    }
}

pub(super) fn code_box_footer(w: usize) -> String {
    let w = w.max(4);
    frame_rule("  ╰", &dim("  ╰"), "╯", w)
}

pub(super) fn code_box_line(text: &str, w: usize) -> String {
    let w = w.max(4);
    let inner = code_frame_inner(w);
    let shown = if str_width(&strip_ansi(text)) > inner {
        clip_ansi_line(text, inner)
    } else {
        text.to_string()
    };
    let pad = inner.saturating_sub(str_width(&strip_ansi(&shown)));
    format!("  {} {shown}{} {}", dim("│"), " ".repeat(pad), dim("│"))
}

// A row of a code box drawn for another width, drawn again for `w`: the
// rules are made the new length and a code row is wrapped inside the new
// frame. Without this a narrower window wrapped the old frame as if it were
// text and left its corners and bars on rows of their own. None for a line
// that is not part of a code box (or already fits `w` exactly).
pub(super) fn reframe_code_row(line: &str, w: usize) -> Option<Vec<String>> {
    let plain = strip_ansi(line);
    if !plain.starts_with("  ") || str_width(&plain) == w.max(4) {
        return None;
    }
    let body = &plain[2..];
    if body.starts_with('╭') && body.ends_with('╮') {
        let label = body
            .strip_prefix("╭─ ")
            .and_then(|r| r.split(' ').next())
            .unwrap_or("");
        return Some(vec![code_box_header(label, w)]);
    }
    if body.starts_with('╰')
        && body.ends_with('╯')
        && body.chars().skip(1).all(|c| c == '─' || c == '╯')
    {
        return Some(vec![code_box_footer(w)]);
    }
    if !(body.starts_with("│ ") && body.ends_with(" │") && body.matches('│').count() == 2) {
        return None;
    }
    let first = line.find('│')? + '│'.len_utf8();
    let last = line.rfind('│')?;
    // Between the bars: the colour's end, a space, the code and its padding,
    // a space, the next bar's colour.
    let mut inner = &line[first..last];
    while let Some(rest) = leading_sgr(inner) {
        inner = rest;
    }
    inner = inner.strip_prefix(' ')?;
    if let Some(at) = inner.rfind("\x1b[") {
        if inner[at..].ends_with('m') && !inner[at + 2..inner.len() - 1].contains('\x1b') {
            let seq = &inner[at + 2..inner.len() - 1];
            if seq.chars().all(|c| c.is_ascii_digit() || c == ';') {
                inner = &inner[..at];
            }
        }
    }
    let code = inner.trim_end_matches(' ');
    let rows = wrap_ansi_line(code, code_frame_inner(w.max(4)));
    Some(rows.iter().map(|r| code_box_line(r, w)).collect())
}

fn leading_sgr(s: &str) -> Option<&str> {
    let rest = s.strip_prefix("\x1b[")?;
    let end = rest.find('m')?;
    rest[..end]
        .chars()
        .all(|c| c.is_ascii_digit() || c == ';')
        .then(|| &rest[end + 1..])
}

pub(super) fn starts_like_top_level_json(text: &str) -> bool {
    let trimmed = text.trim_start();
    trimmed.starts_with('{') || trimmed.starts_with('[')
}

// Keep the JSON lookahead short: holding many lines makes streaming look
// frozen and then dump all at once. Past ~5 lines / 2KB, give up and flush
// the buffered text as plain output.
pub(super) fn maybe_json_buffer_is_too_large(lines: &[String]) -> bool {
    lines.len() > 5 || lines.iter().map(|line| line.len()).sum::<usize>() > 2 * 1024
}

pub(super) fn is_tool_call_json_block(lang: &str, code: &str) -> bool {
    let lang = lang.trim().to_ascii_lowercase();
    if matches!(
        lang.as_str(),
        "tool_code" | "tools" | "tool_call" | "function"
    ) {
        return true;
    }
    if !lang.is_empty() && lang != "json" {
        return false;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(code.trim()) else {
        return false;
    };
    json_value_looks_like_tool_call(&value)
}

pub(super) fn json_value_looks_like_tool_call(value: &serde_json::Value) -> bool {
    if let Some(items) = value.as_array() {
        return !items.is_empty() && items.iter().all(json_value_looks_like_tool_call);
    }
    let Some(obj) = value.as_object() else {
        return false;
    };
    if obj
        .get("tool_calls")
        .and_then(|v| v.as_array())
        .is_some_and(|items| items.iter().any(json_value_looks_like_tool_call))
    {
        return true;
    }
    let has_name = obj.get("name").and_then(|v| v.as_str()).is_some()
        || obj.get("tool_name").and_then(|v| v.as_str()).is_some();
    let has_args = obj.get("arguments").is_some()
        || obj.get("input").is_some()
        || obj
            .keys()
            .any(|k| k != "name" && k != "tool_name" && k != "type" && k != "id");
    let openai_function = obj
        .get("function")
        .and_then(|v| v.as_object())
        .is_some_and(|f| f.get("name").and_then(|v| v.as_str()).is_some());
    (has_name && has_args) || openai_function
}

// True only for terminals known to drop OSC 52: plain `xterm` (allowWindowOps
// is off by default) and VTE-based ones (GNOME Terminal & co.) that don't
// announce themselves via TERM_PROGRAM. Anything else — including an
// unadorned xterm-256color, which tmux/ssh/most emulators present — is
// "unsure" and keeps the copy confirmation. On WSL and macOS the copy also
// goes through clip.exe / pbcopy, so it works regardless of the terminal.
pub(super) fn osc52_known_unsupported_for(
    term: &str,
    term_program: Option<&str>,
    vte: bool,
) -> bool {
    if term_program.is_some_and(|p| !p.is_empty()) {
        return false;
    }
    if crate::tools::is_wsl() || cfg!(target_os = "macos") {
        return false;
    }
    vte || term == "xterm" || term == "linux"
}

pub(super) fn osc52_known_unsupported() -> bool {
    let term = std::env::var("TERM").unwrap_or_default();
    let term_program = std::env::var("TERM_PROGRAM").ok();
    let vte = std::env::var_os("VTE_VERSION").is_some();
    osc52_known_unsupported_for(&term, term_program.as_deref(), vte)
}

// Copy text to the terminal clipboard via the OSC 52 escape sequence.
// Works in raw/interactive mode only; a no-op in cooked/piped sessions.
pub(super) fn osc52_copy(text: &str) {
    if !is_raw() {
        return;
    }
    let encoded = b64_encode(text.as_bytes());
    print!("\x1b]52;c;{encoded}\x07");
    let _ = io::stdout().flush();
    // Native Windows and WSL both have clip.exe; the terminal may not honor
    // OSC 52, so mirror the text into the system clipboard as well.
    if cfg!(windows) || crate::tools::is_wsl() {
        let _ = pipe_to_clipboard_helper("clip.exe", text);
    }
    #[cfg(target_os = "macos")]
    {
        let _ = pipe_to_clipboard_helper("pbcopy", text);
    }
}

// Hand `text` to a clipboard program on its stdin. A detached thread writes
// it, closes the pipe and waits for the program, so the TUI never blocks on
// a slow helper and each copy does not leave a zombie process behind. The
// handle yields the helper's exit status (tests join it; callers drop it).
pub(super) fn pipe_to_clipboard_helper(
    program: &str,
    text: &str,
) -> Option<std::thread::JoinHandle<Option<std::process::ExitStatus>>> {
    let mut child = std::process::Command::new(program)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let bytes = text.as_bytes().to_vec();
    Some(std::thread::spawn(move || {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(&bytes);
        } // dropped here: the helper sees EOF and can exit
        child.wait().ok()
    }))
}

pub(super) fn b64_encode(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for ch in data.chunks(3) {
        let b0 = ch[0] as usize;
        let b1 = if ch.len() > 1 { ch[1] as usize } else { 0 };
        let b2 = if ch.len() > 2 { ch[2] as usize } else { 0 };
        out.push(A[b0 >> 2] as char);
        out.push(A[((b0 & 3) << 4) | (b1 >> 4)] as char);
        out.push(if ch.len() > 1 {
            A[((b1 & 0xf) << 2) | (b2 >> 6)] as char
        } else {
            '='
        });
        out.push(if ch.len() > 2 {
            A[b2 & 0x3f] as char
        } else {
            '='
        });
    }
    out
}
