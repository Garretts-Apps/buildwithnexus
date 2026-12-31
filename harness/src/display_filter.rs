//! Strip internal control tokens from streamed assistant display.

const SUGGEST_TOKENS: &[&str] = &["[SUGGEST:BUILD]", "[SUGGEST:PLAN]"];

fn could_hold_suggest_partial(s: &str) -> bool {
    !s.is_empty() && SUGGEST_TOKENS.iter().any(|tok| tok.starts_with(s))
}

fn hold_suffix_len(s: &str) -> usize {
    s.char_indices()
        .filter_map(|(i, _)| {
            let suffix = &s[i..];
            could_hold_suggest_partial(suffix).then_some(suffix.len())
        })
        .max()
        .unwrap_or(0)
}

/// Streaming filter: removes brainstorm mode-switch tokens from display text
/// while the accumulated reply (elsewhere) still contains them for detection.
#[derive(Default)]
pub(crate) struct SuggestDisplayFilter {
    hold: String,
}

impl SuggestDisplayFilter {
    pub fn drain(&mut self, chunk: &str) -> String {
        self.hold.push_str(chunk);
        let mut out = String::new();
        loop {
            let (idx, len) = SUGGEST_TOKENS
                .iter()
                .filter_map(|tok| self.hold.find(tok).map(|i| (i, tok.len())))
                .min_by_key(|(i, _)| *i)
                .unwrap_or((usize::MAX, 0));
            if idx == usize::MAX {
                break;
            }
            out.push_str(&self.hold[..idx]);
            self.hold.drain(..idx + len);
            trim_suggest_gap(&mut out);
            absorb_leading_gap(&mut self.hold);
        }
        let back = hold_suffix_len(&self.hold);
        if back < self.hold.len() {
            let emit_end = self.hold.len() - back;
            out.push_str(&self.hold[..emit_end]);
            self.hold.drain(..emit_end);
        }
        out
    }

    pub fn finish(&mut self) -> String {
        let mut out = self.drain("");
        for tok in SUGGEST_TOKENS {
            if let Some(i) = self.hold.find(tok) {
                out.push_str(&self.hold[..i]);
                self.hold.drain(..i + tok.len());
                trim_suggest_gap(&mut out);
            }
        }
        out.push_str(&self.hold);
        self.hold.clear();
        trim_suggest_gap(&mut out);
        out
    }
}

fn absorb_leading_gap(hold: &mut String) {
    while hold.starts_with('\n') {
        hold.remove(0);
        while hold.starts_with(' ') || hold.starts_with('\t') {
            hold.remove(0);
        }
    }
}

fn trim_suggest_gap(out: &mut String) {
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
    while out.ends_with('\n') {
        out.pop();
        while out.ends_with(' ') || out.ends_with('\t') {
            out.pop();
        }
    }
}

/// Whole-string removal for non-streaming assistant events.
pub(crate) fn strip_suggest_tokens(s: &str) -> String {
    let mut f = SuggestDisplayFilter::default();
    let mut out = f.drain(s);
    out.push_str(&f.finish());
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggest_filter_drops_build_token_on_its_own_line() {
        let mut f = SuggestDisplayFilter::default();
        let out = f.drain("Sounds ready.\n[SUGGEST:BUILD]\n");
        let rest = f.finish();
        assert_eq!(format!("{out}{rest}"), "Sounds ready.");
    }

    #[test]
    fn suggest_filter_splits_build_token_across_chunks() {
        let mut f = SuggestDisplayFilter::default();
        assert_eq!(f.drain("ok [SUGGEST:"), "ok ");
        assert_eq!(f.drain("BUILD] tail"), " tail");
        assert_eq!(f.finish(), "");
    }

    #[test]
    fn suggest_filter_holds_suffix_at_utf8_char_boundaries() {
        let mut f = SuggestDisplayFilter::default();
        let em = "\u{2014}"; // em dash (3 bytes)
        let chunk = format!("done{em} [SUGGEST:");
        assert_eq!(f.drain(&chunk), format!("done{em} "));
        assert_eq!(f.drain("BUILD]"), "");
        assert_eq!(f.finish(), "");
    }
}
