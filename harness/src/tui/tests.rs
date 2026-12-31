use super::*;

#[test]
fn at_completion_offers_files_from_added_folders_by_full_path() {
    let base = std::env::temp_dir().join(format!("bwn-at-added-{}", std::process::id()));
    let (cwd, other) = (base.join("cwd"), base.join("other"));
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::create_dir_all(other.join("src")).unwrap();
    std::fs::write(other.join("src/zebra_widget.rs"), "").unwrap();
    crate::workdirs::clear();
    assert!(path_candidates("zebra_w", &cwd).is_empty());
    crate::workdirs::add(&other.display().to_string(), &cwd).unwrap();
    let want = other
        .canonicalize()
        .unwrap()
        .join("src/zebra_widget.rs")
        .display()
        .to_string();
    assert!(path_candidates("zebra_w", &cwd).contains(&want));
    crate::workdirs::clear();
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn at_completion_skips_what_gitignore_and_the_file_tools_skip() {
    let cwd = std::env::temp_dir().join(format!("bwn-at-ignore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cwd);
    for f in [
        "gen/out.py",
        "src/app.py",
        "src/debug.log",
        "node_modules/x.js",
    ] {
        std::fs::create_dir_all(cwd.join(f).parent().unwrap()).unwrap();
        std::fs::write(cwd.join(f), "").unwrap();
    }
    std::fs::create_dir_all(cwd.join(".git")).unwrap();
    std::fs::write(cwd.join("id_rsa"), "").unwrap();
    std::fs::write(cwd.join(".gitignore"), "gen/\n*.log\n").unwrap();
    // The folder and the files inside it are hidden, by name or by path.
    assert!(path_candidates("ge", &cwd).is_empty());
    assert!(path_candidates("gen/", &cwd).is_empty());
    assert!(path_candidates("node_m", &cwd).is_empty());
    assert!(path_candidates("id_r", &cwd).is_empty());
    assert_eq!(path_candidates("src/", &cwd), vec!["src/app.py"]);
    let _ = std::fs::remove_dir_all(&cwd);
}

#[test]
fn the_footer_counts_added_folders() {
    assert_eq!(dirs_badge(0), "");
    assert_eq!(strip_ansi(&dirs_badge(1)), " · +1 dir");
    assert_eq!(strip_ansi(&dirs_badge(3)), " · +3 dirs");
}

#[test]
fn a_capturing_thread_keeps_its_lines_and_others_are_untouched() {
    capture_start();
    line("one\ntwo");
    write_stream("thinking ›");
    write_stream(" a\npart");
    commit_stream_line("rendered part");
    write_stream("chrome");
    retract_stream_line();
    assert!(capture_event("{\"type\":\"notice\"}"));
    // A prompt from the helper goes to the screen, not into the block.
    assert!(uncaptured(|| !capturing()));
    assert!(capturing());
    // Another thread is never captured.
    assert!(!std::thread::spawn(capturing).join().unwrap());
    assert_eq!(
        capture_take(),
        [
            "one",
            "two",
            "thinking › a",
            "rendered part",
            "{\"type\":\"notice\"}"
        ]
    );
    assert!(!capturing());
    assert!(capture_take().is_empty());
}

#[test]
fn cube_quantizes_to_nearest_step() {
    assert_eq!(cube(0), 0);
    assert_eq!(cube(255), 5);
    assert_eq!(cube(135), 2);
    assert_eq!(cube(94), 1);
}

#[test]
fn word_motion_boundaries() {
    let b: Vec<char> = "foo  bar baz".chars().collect();
    assert_eq!(prev_word(&b, b.len()), 9);
    assert_eq!(prev_word(&b, 9), 5);
    assert_eq!(prev_word(&b, 0), 0);
    assert_eq!(next_word(&b, 0), 3);
    assert_eq!(next_word(&b, 3), 8);
    assert_eq!(next_word(&b, b.len()), b.len());
}

#[test]
fn viewport_keeps_cursor_visible() {
    let buf = &['a'; 25];
    assert_eq!(viewport(buf, 3, 10, 0), (0, 3));
    assert_eq!(viewport(buf, 20, 10, 0), (11, 9));
    assert_eq!(viewport(buf, 2, 10, 11), (2, 0));
    assert_eq!(viewport(buf, 9, 10, 0), (0, 9));
    assert_eq!(viewport(buf, 15, 10, 11), (11, 4));
}

#[test]
fn viewport_handles_zero_width() {
    let buf = &['a'; 10];
    let (s, col) = viewport(buf, 5, 0, 3);
    assert!(col < 1 || s <= 5);
    let _ = (s, col);
}

#[test]
fn selection_range_handles_single_and_multi_line_drags() {
    let one = Selection {
        anchor: SelectPos { row: 2, col: 3 },
        focus: SelectPos { row: 2, col: 7 },
        sticky: false,
    };
    assert_eq!(selection_range_for(one, 2, &"x".repeat(20)), Some((3, 8)));
    assert_eq!(selection_range_for(one, 1, &"x".repeat(20)), None);

    let many = Selection {
        anchor: SelectPos { row: 1, col: 4 },
        focus: SelectPos { row: 3, col: 2 },
        sticky: false,
    };
    assert_eq!(selection_range_for(many, 1, &"x".repeat(10)), Some((4, 10)));
    assert_eq!(selection_range_for(many, 2, &"x".repeat(10)), Some((0, 10)));
    assert_eq!(selection_range_for(many, 3, &"x".repeat(10)), Some((0, 3)));
}

#[test]
fn selection_uses_terminal_cells_and_keeps_combining_marks() {
    let select = |line: &str, from, to| {
        let sel = Selection {
            anchor: SelectPos { row: 0, col: from },
            focus: SelectPos { row: 0, col: to },
            sticky: false,
        };
        selection_range_for(sel, 0, line)
            .map(|(a, b)| line.chars().skip(a).take(b - a).collect::<String>())
    };
    assert_eq!(select("你 hello", 3, 7).as_deref(), Some("hello"));
    assert_eq!(select("你 hello", 1, 1).as_deref(), Some("你"));
    assert_eq!(select("🙂 ok", 3, 4).as_deref(), Some("ok"));
    assert_eq!(select("e\u{301} ok", 0, 0).as_deref(), Some("e\u{301}"));
    assert_eq!(select("e\u{301} ok", 2, 3).as_deref(), Some("ok"));
    assert_eq!(select("你 hello", 7, 3).as_deref(), Some("hello"));
    assert_eq!(select("short", 20, 25), None);
}

#[test]
fn word_selection_reports_display_columns() {
    assert_eq!(word_span_at("你 hello", 3), Some((3, 7)));
    assert_eq!(word_span_at("你 hello", 1), Some((0, 1)));
    assert_eq!(word_span_at("🙂 hello", 4), Some((3, 7)));
    assert_eq!(word_span_at("e\u{301} hello", 0), Some((0, 0)));
    assert_eq!(word_span_at("你 hello", 2), None);
}

#[test]
fn completion_replaces_suffix_without_duplicating_spaces() {
    let mut buf: Vec<char> = "/help".chars().collect();
    let mut cursor = 3;
    apply_completion(&mut buf, &mut cursor, "/help", true);
    assert_eq!(buf.iter().collect::<String>(), "/help ");
    assert_eq!(cursor, 6);

    let mut buf: Vec<char> = "/mode brainstorm tail".chars().collect();
    let mut cursor = 8;
    apply_completion(&mut buf, &mut cursor, "build", true);
    assert_eq!(buf.iter().collect::<String>(), "/mode build tail");
    assert_eq!(cursor, 12);

    let mut buf: Vec<char> = "read @文档.txt".chars().collect();
    let mut cursor = 7;
    apply_completion(&mut buf, &mut cursor, "@文件/", true);
    assert_eq!(buf.iter().collect::<String>(), "read @文件/");
    assert_eq!(cursor, buf.len());
}

#[test]
fn json_tool_call_blocks_are_classified_as_protocol_artifacts() {
    let tool_json = r#"{
  "name": "start_server",
  "arguments": {
    "command": "npm start",
    "port": 3000
  }
}"#;
    assert!(is_tool_call_json_block("json", tool_json));
    assert!(!is_tool_call_json_block(
        "json",
        r#"{"message":"ordinary data"}"#
    ));
    assert!(!is_tool_call_json_block("rust", tool_json));
}

#[test]
fn raw_json_tool_calls_are_classified_as_protocol_artifacts() {
    let value: serde_json::Value = serde_json::from_str(
        r#"{"tool_calls":[{"function":{"name":"write_file","arguments":"{\"path\":\"x\"}"}}]}"#,
    )
    .unwrap();
    assert!(json_value_looks_like_tool_call(&value));
    assert!(starts_like_top_level_json(
        "  {\"name\":\"read_file\",\"arguments\":{}}"
    ));
    assert!(!starts_like_top_level_json(
        "Here is JSON: {\"name\":\"read_file\"}"
    ));
}

#[test]
fn maybe_json_buffer_has_short_lookahead_cap() {
    // Line cap: past 5 buffered lines the lookahead gives up and flushes.
    let lines = vec!["{".to_string(); 6];
    assert!(maybe_json_buffer_is_too_large(&lines));
    let lines = vec!["{".to_string(); 5];
    assert!(!maybe_json_buffer_is_too_large(&lines));
    // Byte cap: a single line over 2KB also flushes.
    let lines = vec!["x".repeat(2 * 1024 + 1)];
    assert!(maybe_json_buffer_is_too_large(&lines));
    let lines = vec!["{".to_string(), "\"message\":\"ordinary\"".to_string()];
    assert!(!maybe_json_buffer_is_too_large(&lines));
}

#[test]
fn osc8_hyperlinks_are_zero_width_for_strip_clip_and_wrap() {
    // OSC 8 link: ESC ] 8 ; ; URL ST label ESC ] 8 ; ; ST
    let link = "\x1b]8;;https://example.com/doc\x1b\\click me\x1b]8;;\x1b\\ tail";
    assert_eq!(strip_ansi(link), "click me tail");
    // The URL inside the OSC string must cost zero display columns.
    assert_eq!(strip_ansi(&clip_ansi_line(link, 8)), "click me");
    assert_eq!(
        wrap_ansi_line(link, 100)
            .iter()
            .map(|l| strip_ansi(l))
            .collect::<String>(),
        "click me tail"
    );
    // BEL-terminated OSC variant too.
    let bel = "\x1b]8;;file:///tmp/a.png\x07shot\x1b]8;;\x07";
    assert_eq!(strip_ansi(bel), "shot");
}

#[test]
fn clip_ansi_line_counts_display_columns_not_chars() {
    // ASCII: unchanged behavior.
    assert_eq!(clip_ansi_line("abcdef", 4), "abcd");
    // CJK chars are 2 columns wide each.
    assert_eq!(clip_ansi_line("ab你cd", 4), "ab你");
    // A width-2 char is never split across the boundary.
    assert_eq!(clip_ansi_line("ab你cd", 3), "ab");
    assert_eq!(clip_ansi_line("你好世界", 5), "你好");
    // ANSI escapes cost zero columns.
    assert_eq!(strip_ansi(&clip_ansi_line("\x1b[31m你好\x1b[0m", 2)), "你");
    assert_eq!(clip_ansi_line("abc", 0), "");
}

#[test]
fn wrap_ansi_line_is_width_aware() {
    // ASCII: unchanged behavior.
    assert_eq!(wrap_ansi_line("abcd", 2), vec!["ab", "cd"]);
    // Four CJK chars = 8 columns → two rows of 2 chars at width 4.
    assert_eq!(wrap_ansi_line("你好世界", 4), vec!["你好", "世界"]);
    // Odd width: the next width-2 char wraps whole instead of splitting.
    assert_eq!(wrap_ansi_line("你好世界", 5), vec!["你好", "世界"]);
    assert_eq!(wrap_ansi_line("a你b", 2), vec!["a", "你", "b"]);
    // Degenerate width still terminates (one over-wide char per row).
    assert_eq!(wrap_ansi_line("你好", 1), vec!["你", "好"]);
    assert_eq!(wrap_ansi_line("", 4), vec![""]);
    assert_eq!(wrap_ansi_line("abc", 0), vec![""]);
}

#[test]
fn hist_match_filters_by_prefix_and_scans_both_ways() {
    let h: Vec<String> = ["cargo test", "git push", "cargo bench", "ls"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    // Backward from the end, unfiltered → newest entry.
    assert_eq!(hist_match(&h, "", None, true), Some(3));
    // Prefix filter: ↑ from a "cargo" draft skips "ls" and "git push".
    assert_eq!(hist_match(&h, "cargo", None, true), Some(2));
    assert_eq!(hist_match(&h, "cargo", Some(2), true), Some(0));
    assert_eq!(hist_match(&h, "cargo", Some(0), true), None);
    // Forward again (↓): back toward newer matches, then off the end.
    assert_eq!(hist_match(&h, "cargo", Some(0), false), Some(2));
    assert_eq!(hist_match(&h, "cargo", Some(2), false), None);
    assert_eq!(hist_match(&h, "zzz", None, true), None);
}

#[test]
fn word_span_at_selects_identifiers_and_symbol_runs() {
    let line = "let total_rows = t.wrapped.len();";
    // Inside an identifier → the whole identifier.
    assert_eq!(word_span_at(line, 6), Some((4, 13))); // total_rows
                                                      // On punctuation → the symbol run, not neighbours.
    assert_eq!(word_span_at(line, 15), Some((15, 15))); // '='
                                                        // On whitespace → nothing.
    assert_eq!(word_span_at(line, 3), None);
    // Out of range → nothing.
    assert_eq!(word_span_at(line, 999), None);
}

#[test]
fn history_search_finds_newest_first() {
    let h = vec![
        "git status".to_string(),
        "cargo test".to_string(),
        "git push".to_string(),
    ];
    assert_eq!(history_search(&h, "git", 0).as_deref(), Some("git push"));
    assert_eq!(history_search(&h, "git", 1).as_deref(), Some("git status"));
    assert_eq!(history_search(&h, "git", 2), None);
    assert_eq!(history_search(&h, "", 0), None);
    assert_eq!(
        history_search(&h, "cargo", 0).as_deref(),
        Some("cargo test")
    );
}

#[test]
fn token_at_grabs_trailing_token() {
    let b: Vec<char> = "go @src/ma".chars().collect();
    let (start, tok) = token_at(&b, b.len());
    assert_eq!((start, tok.as_str()), (3, "@src/ma"));
}

#[test]
fn common_prefix_works() {
    assert_eq!(common_prefix(&["/resume".into(), "/run".into()]), "/r");
    assert_eq!(common_prefix(&["abc".into()]), "abc");
    assert_eq!(common_prefix(&[]), "");
}

#[test]
fn completions_slash_only_at_line_start() {
    let b: Vec<char> = "/re".chars().collect();
    assert!(completions(&b, 0, "/re").contains(&"/resume".to_string()));
    let b2: Vec<char> = "do /re".chars().collect();
    assert!(completions(&b2, 3, "/re").is_empty());
    let b3: Vec<char> = "/scr".chars().collect();
    assert!(completions(&b3, 0, "/scr").contains(&"/scroll".to_string()));
}

#[test]
fn path_candidates_matches_prefix_and_marks_dirs() {
    use std::fs;
    let d = std::env::temp_dir().join(format!("bwn-comp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("alpha.txt"), "").unwrap();
    fs::write(d.join("apple.txt"), "").unwrap();
    fs::create_dir_all(d.join("assets")).unwrap();
    fs::write(d.join("beta.txt"), "").unwrap();
    assert_eq!(
        path_candidates("a", &d),
        vec![
            "alpha.txt".to_string(),
            "apple.txt".to_string(),
            "assets/".to_string()
        ]
    );
    let _ = fs::remove_dir_all(&d);
}

// The names under test (`ESC` and a bidi override) cannot be created on
// Windows: the filesystem rejects them.
#[cfg(unix)]
#[test]
fn completion_skips_names_with_escapes_or_bidi() {
    use std::fs;
    let d = std::env::temp_dir().join(format!("bwn-comp-evil-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("ok.txt"), "").unwrap();
    fs::write(d.join("o\x1b]0;pwned\x07.txt"), "").unwrap();
    fs::write(d.join("o\u{202E}txt.exe"), "").unwrap();
    let raw = path_candidates("o", &d);
    assert_eq!(raw.len(), 3);
    assert_eq!(drop_unsafe_candidates(raw), vec!["ok.txt".to_string()]);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn no_color_strips_escapes() {
    assert_eq!(strip_ansi("\x1b[31mhi\x1b[0m"), "hi");
}

#[test]
fn mode_badge_contains_label() {
    let b = strip_ansi(&mode_badge("BUILD"));
    assert!(b.contains("BUILD"), "{b}");
    let p = strip_ansi(&mode_badge("PLAN"));
    assert!(p.contains("PLAN"), "{p}");
    let bs = strip_ansi(&mode_badge("BRAINSTORM"));
    assert!(bs.contains("BRAINSTORM"), "{bs}");
}

#[test]
fn test_context_meter_noop_when_zero() {
    super::context_meter(0, 0);
    super::context_meter(5000, 100000);
}

#[test]
fn test_vim_mode_toggle_and_state_label() {
    let initial = super::is_vim_mode();
    if initial {
        super::toggle_vim_mode();
    }
    assert_eq!(super::get_vim_state_label(), "");
    super::toggle_vim_mode();
    assert!(super::is_vim_mode());
    assert_eq!(super::get_vim_state_label(), "NORMAL");
    super::toggle_vim_mode();
    assert!(!super::is_vim_mode());
}

#[test]
fn test_path_candidates_semantic_prefixes() {
    use std::fs;
    let d = std::env::temp_dir().join(format!("bwn-sem-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    let cands = super::path_candidates("rules:bug", &d);
    assert!(!cands.is_empty());
    assert!(cands
        .iter()
        .any(|c| c.contains("bug_fix_requires_regression_test")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn test_end_word_helper() {
    let b: Vec<char> = "hello world foo".chars().collect();
    assert_eq!(super::end_word(&b, 0), 4);
    assert_eq!(super::end_word(&b, 4), 10);
    assert_eq!(super::end_word(&b, 10), 14);
}

#[test]
fn inline_md_unbalanced_markers_stay_literal() {
    // A single `*` (arithmetic), a lone backtick, and an unmatched `**`
    // must not style the rest of the line — they render verbatim.
    assert_eq!(format_inline_md("5 * 3 = 15"), "5 * 3 = 15");
    assert_eq!(format_inline_md("call `foo now"), "call `foo now");
    assert_eq!(format_inline_md("a ** b"), "a ** b");
}

#[test]
fn inline_md_balanced_markers_consume_delimiters() {
    // Balanced emphasis/code: the markers are consumed and the inner text
    // preserved (checked after stripping ANSI, so this holds in any color
    // mode).
    assert_eq!(strip_ansi(&format_inline_md("a *word* b")), "a word b");
    assert_eq!(strip_ansi(&format_inline_md("a **bold** c")), "a bold c");
    assert_eq!(
        strip_ansi(&format_inline_md("use `code` here")),
        "use code here"
    );
}

#[test]
fn render_md_dim_line_formats_markers_and_stays_muted() {
    // Markers are consumed — no raw ** or # or ` reaches the screen.
    assert_eq!(
        strip_ansi(&render_md_dim_line("a **bold** and `code`")),
        "a bold and code"
    );
    assert_eq!(strip_ansi(&render_md_dim_line("## a heading")), "a heading");
    assert_eq!(strip_ansi(&render_md_dim_line("- a bullet")), "• a bullet");
    assert_eq!(strip_ansi(&render_md_dim_line("> a quote")), "│ a quote");

    // Bold is emitted as an attribute toggle (1…22), and the foreground
    // never flips to the bright TEXT color mid-line — the whole line stays
    // in the muted thinking palette.
    let out = render_md_dim_line("plain **bold** plain");
    assert!(out.contains("\x1b[1m"), "bold attribute present: {out:?}");
    let text_fg = sgr_fg(pal().text);
    assert!(
        !out.contains(&text_fg),
        "dim line must never switch to bright TEXT fg: {out:?}"
    );

    // An unbalanced marker stays literal instead of eating the rest.
    assert_eq!(strip_ansi(&render_md_dim_line("2 * 3 = 6")), "2 * 3 = 6");
}

#[test]
fn render_md_draws_fenced_code_blocks() {
    let doc = "before\n```rust\nlet x = 1;\n```\nafter";
    let out = strip_ansi(&render_md(doc));
    assert!(out.contains("rust"), "{out}");
    assert!(out.contains("│ let x = 1;"), "{out}");
    assert!(out.contains("╭") && out.contains("╰"), "{out}");
    assert!(!out.contains("```"), "{out}");
    assert!(out.contains("before") && out.contains("after"), "{out}");
}

#[test]
fn render_md_closes_unterminated_fence() {
    let out = strip_ansi(&render_md("```py\nprint(1)"));
    assert!(out.contains("py"), "{out}");
    assert!(out.contains("│ print(1)"), "{out}");
    assert!(out.contains("╰"), "{out}");
    assert!(!out.contains("```"), "{out}");
}

#[test]
fn render_md_without_fences_matches_per_line_rendering() {
    let doc = "# Head\n- item\nplain";
    let expected: Vec<String> = doc.lines().map(render_md_line).collect();
    assert_eq!(render_md(doc), expected.join("\n"));
}

#[test]
fn stream_renderer_fence_has_label_and_no_raw_backticks() {
    let mut r = StreamRenderer::new();
    r.push("```python\nx = 1\ny = 2\n```\nafter\n");
    r.flush();
    let joined = strip_ansi(&r.sink.join("\n"));
    assert!(joined.contains("python"), "{joined}");
    assert!(
        joined.contains("│ x = 1") && joined.contains("│ y = 2"),
        "{joined}"
    );
    assert!(joined.contains("╭") && joined.contains("╰"), "{joined}");
    assert!(!joined.contains("```"), "{joined}");
    assert!(joined.contains("after"), "{joined}");
}

#[test]
fn sixel_placements_follow_the_visible_rows() {
    let m = |id: usize, r: usize| format!("{IMG_MARK}{id}:{r}");
    let rows = [
        "text".to_string(),
        m(3, 0),
        m(3, 1),
        m(3, 2),
        "after".to_string(),
    ];
    let visible: Vec<&String> = rows.iter().collect();
    // Whole image on screen.
    assert_eq!(sixel_placements(&visible, 5), vec![(3, 1, 0, 3)]);
    // Output area ends mid-image: only the rows that fit.
    assert_eq!(sixel_placements(&visible, 3), vec![(3, 1, 0, 2)]);
    // Scrolled so the image's first rows are above the screen.
    let top = [m(3, 2), m(3, 3), "after".to_string()];
    let visible: Vec<&String> = top.iter().collect();
    assert_eq!(sixel_placements(&visible, 3), vec![(3, 0, 2, 2)]);
    // A registered-image marker line is not a row placeholder.
    assert_eq!(sixel_row(&format!("{IMG_MARK}3")), None);
}

#[test]
fn sixel_rows_crop_to_the_visible_slice() {
    // 2 x 40 pixels at 10-pixel cells: 4 rows.
    let rgb = vec![200u8; 2 * 40 * 3];
    let mut img = InlineImage {
        path: std::path::PathBuf::new(),
        native: (2, 40),
        tier: ImageTier::Sixel,
        made_for: (0, 0, (0, 0)),
        rows: 4,
        blocks: Vec::new(),
        sixel: "FULL".into(),
        pixels: (2, 40, rgb),
        cell_h: 10,
        crop: None,
    };
    assert_eq!(img.sixel_rows(0, 4), "FULL");
    assert!(img.sixel_rows(1, 2).contains("\"1;1;2;20"));
    assert!(img.sixel_rows(3, 5).contains("\"1;1;2;10"));
    assert!(img.sixel_rows(9, 1).is_empty());
}

#[test]
fn image_budget_is_a_thumbnail_on_any_terminal_size() {
    // A wide, tall terminal caps at 80 columns by 16 rows.
    assert_eq!(image_cell_budget_for(240, 60, 4), (80, 16));
    // A standard 80x24 terminal gets half the width, a third of the rows.
    assert_eq!(image_cell_budget_for(80, 24, 4), (38, 5));
    // A tiny terminal still gets a readable minimum.
    assert_eq!(image_cell_budget_for(10, 8, 4), (8, 4));
}

#[test]
fn stream_renderer_commits_rendered_lines_at_any_chunk_split() {
    let doc = "# Title\nplain **bold** text\n```rs\nfn main() {}\n```\ntail\n";
    // Whole-document reference run.
    let mut whole = StreamRenderer::new();
    whole.push(doc);
    whole.flush();
    // Split at every char boundary; the committed transcript must not
    // depend on where the stream chunks happened to land.
    for cut in 1..doc.len() {
        if !doc.is_char_boundary(cut) {
            continue;
        }
        let mut split = StreamRenderer::new();
        split.push(&doc[..cut]);
        split.push(&doc[cut..]);
        split.flush();
        assert_eq!(split.sink, whole.sink, "split at byte {cut}");
    }
    let joined = strip_ansi(&whole.sink.join("\n"));
    assert!(
        joined.contains("Title") && !joined.contains("# Title"),
        "{joined}"
    );
    assert!(joined.contains("│ fn main() {}"), "{joined}");
    assert!(!joined.contains("```"), "{joined}");
    assert!(!joined.contains("**"), "{joined}");
}

#[test]
fn stream_renderer_flushes_partial_last_line_rendered() {
    let mut r = StreamRenderer::new();
    r.push("**no trailing newline**");
    r.flush();
    let joined = strip_ansi(&r.sink.join("\n"));
    assert!(joined.contains("no trailing newline"), "{joined}");
    assert!(!joined.contains("**"), "{joined}");
}

// The incremental wrap cache must always agree with wrapping every line
// from scratch — for pushes, appends, in-place edits, removals, front
// drains, and resizes.
fn assert_cache_coherent(t: &Transcript) {
    let expect: Vec<Vec<String>> = t.lines.iter().map(|l| wrap_ansi_line(l, t.width)).collect();
    assert_eq!(t.wrapped, expect);
    // The stored row count is the one a frame reads; it must match the rows.
    assert_eq!(t.total_rows(), expect.iter().map(Vec::len).sum::<usize>());
}

#[test]
fn transcript_cache_tracks_mutations() {
    let mut t = Transcript::new();
    t.ensure_width(10);
    t.push("short".to_string());
    t.push("a line that definitely wraps at ten cols".to_string());
    assert_cache_coherent(&t);
    assert!(t.append_to(0, " and more appended text"));
    assert!(!t.append_to(99, "nope"));
    assert_cache_coherent(&t);
    t.set(1, "replaced".to_string());
    assert_cache_coherent(&t);
    t.push("third".to_string());
    t.remove(0);
    assert_cache_coherent(&t);
    t.drain_front(1);
    assert_cache_coherent(&t);
    t.ensure_width(4); // resize rewraps everything
    assert_cache_coherent(&t);
    assert_eq!(
        t.total_rows(),
        t.wrapped.iter().map(|w| w.len()).sum::<usize>()
    );
    t.clear();
    assert_eq!(t.total_rows(), 0);
}

#[test]
fn transcript_rows_range_matches_flattened_window() {
    let mut t = Transcript::new();
    t.ensure_width(6);
    for i in 0..10 {
        t.push(format!("line {i} with extra width to wrap"));
    }
    let flat: Vec<String> = t.wrapped.iter().flatten().cloned().collect();
    let total = t.total_rows();
    assert_eq!(total, flat.len());
    // Every start: the window is found from the front in the top half and
    // from the back in the bottom half, and both must agree with the flat rows.
    for start in 0..=total {
        for count in [0usize, 1, 4, total] {
            let got: Vec<String> = t
                .rows_range(start, count, &|_| true)
                .into_iter()
                .cloned()
                .collect();
            let want: Vec<String> = flat.iter().skip(start).take(count).cloned().collect();
            assert_eq!(got, want, "start={start} count={count}");
        }
    }
}

#[test]
fn eat_escape_handles_apc_and_dcs_strings() {
    // kitty APC and tmux DCS payloads must be invisible to width math.
    let apc = "\x1b_Ga=T,f=100,i=1;QUJDRA==\x1b\\x";
    assert_eq!(strip_ansi(apc), "x");
    assert_eq!(str_width(&strip_ansi(apc)), 1);
    let dcs = "\x1bPtmux;\x1b\x1b_Ga=d\x1b\x1b\\\x1b\\y";
    assert_eq!(strip_ansi(dcs), "y");
    // OSC still terminates at BEL.
    assert_eq!(strip_ansi("\x1b]8;;http://x\x07lbl\x1b]8;;\x07"), "lbl");
    // Placeholder cells copy as spaces; their diacritics vanish.
    let row = crate::graphics::placeholder_rows(3, 2, 1, 0).remove(0);
    assert_eq!(strip_ansi(&row), "  ");
    assert_eq!(char_width('\u{0483}'), 0);
    assert_eq!(char_width(crate::graphics::PLACEHOLDER), 1);
}

#[test]
fn wrap_carries_sgr_onto_continuation_rows() {
    let s = format!("{}abcdef", "\x1b[31m");
    let rows = wrap_ansi_line(&s, 3);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], "\x1b[31mabc");
    assert_eq!(rows[1], "\x1b[31mdef");
    // A reset clears the carried state.
    let s = "\x1b[31mab\x1b[0mcdef";
    let rows = wrap_ansi_line(s, 3);
    assert_eq!(rows[1], "def");
    // An image row wrapped in a narrow terminal keeps its id colour.
    let row = crate::graphics::placeholder_rows(9, 4, 1, 0).remove(0);
    let rows = wrap_ansi_line(&row, 2);
    assert_eq!(rows.len(), 2);
    assert!(rows[1].starts_with("\x1b[38;5;9m"));
}

#[test]
fn pipe_tables_render_aligned() {
    std::env::remove_var("NO_COLOR");
    let rows = vec![
        "| Name | Qty | Price |".to_string(),
        "|:-----|:---:|------:|".to_string(),
        "| apple | 3 | 1.50 |".to_string(),
        "| **kiwi** | 12 | 0.25 |".to_string(),
    ];
    let out = render_table(&rows, 80);
    assert_eq!(out.len(), 4); // header, rule, two rows
    let plain: Vec<String> = out.iter().map(|l| strip_ansi(l)).collect();
    assert_eq!(plain[0], "  Name  │ Qty │ Price");
    assert_eq!(plain[1], "  ──────┼─────┼──────");
    assert_eq!(plain[2], "  apple │  3  │  1.50");
    assert_eq!(plain[3], "  kiwi  │ 12  │  0.25");
    // Every row is exactly one terminal row.
    assert!(plain.iter().all(|l| str_width(l) == str_width(&plain[0])));
    // Too wide: the widest column is cut with an ellipsis, never wrapped.
    let wide = vec![
        "| a | b |".to_string(),
        "|---|---|".to_string(),
        format!("| {} | x |", "y".repeat(100)),
    ];
    let out = render_table(&wide, 40);
    assert!(out.iter().all(|l| str_width(&strip_ansi(l)) <= 40));
    assert!(strip_ansi(&out[2]).contains('…'));
    assert!(is_table_row("| a | b |"));
    assert!(!is_table_row("|"));
    assert!(!is_table_row("a | b"));
    assert_eq!(
        split_table_cells("| a \\| b | `c|d` |"),
        vec!["a | b", "`c|d`"]
    );
}

// Cells of one rendered table row. The indent and the single space on each
// side of a bar are chrome; the padding left inside a cell is the alignment.
fn table_cells(line: &str) -> Vec<String> {
    let line = line.strip_prefix("  ").unwrap_or(line);
    let parts: Vec<&str> = line.split('│').collect();
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            let mut cell = *part;
            if i > 0 {
                cell = cell.strip_prefix(' ').unwrap_or(cell);
            }
            if i + 1 < parts.len() {
                cell = cell.strip_suffix(' ').unwrap_or(cell);
            }
            cell.to_string()
        })
        .collect()
}

#[test]
fn table_header_and_cells_share_alignment() {
    std::env::remove_var("NO_COLOR");
    let rows = vec![
        "| Left | Mid | Right |".to_string(),
        "|:-----|:---:|------:|".to_string(),
        "| a | b | c |".to_string(),
        "| longer-left-value | m | longer-right-value |".to_string(),
    ];
    let plain: Vec<String> = render_table(&rows, 40)
        .into_iter()
        .map(|l| strip_ansi(&l))
        .collect();
    // header, rule, two body rows
    let header = table_cells(&plain[0]);
    let short = table_cells(&plain[2]);
    let long = table_cells(&plain[3]);
    assert_eq!(header.len(), 3, "{plain:?}");
    let flush_left = |cell: &str| !cell.starts_with(' ');
    let flush_right = |cell: &str| !cell.ends_with(' ');
    // No colon on a separator is left. `:---` is left. Both ends of the
    // column carry the text, including a cell cut with an ellipsis.
    for cell in [&header[0], &short[0], &long[0]] {
        assert!(flush_left(cell), "left column drifted: {cell:?}");
    }
    assert!(
        long[0].ends_with('…'),
        "left truncation keeps the head: {}",
        long[0]
    );
    // `:---:` centers a short cell. A cut cell uses an ellipsis on both sides.
    let mid_pad = |cell: &str| {
        let lead = cell.chars().take_while(|c| *c == ' ').count();
        let tail = cell.chars().rev().take_while(|c| *c == ' ').count();
        (lead, tail)
    };
    let (hl, ht) = mid_pad(&header[1]);
    let (sl, st) = mid_pad(&short[1]);
    assert!(
        hl.abs_diff(ht) <= 1,
        "header mid not centered: {:?}",
        header[1]
    );
    assert!(
        sl.abs_diff(st) <= 1,
        "cell mid not centered: {:?}",
        short[1]
    );
    // `---:` is right for the header, the short cell, and the cut cell.
    for cell in [&header[2], &short[2], &long[2]] {
        assert!(flush_right(cell), "right column drifted: {cell:?}");
    }
    assert!(
        long[2].trim_start().starts_with('…'),
        "right truncation keeps the tail: {}",
        long[2]
    );
    // A separator with no colon at all is left, same as the default.
    let plain_default: Vec<String> = render_table(
        &[
            "| Name | Notes |".to_string(),
            "|---|---|".to_string(),
            "| paper | the note |".to_string(),
        ],
        80,
    )
    .into_iter()
    .map(|l| strip_ansi(&l))
    .collect();
    let head = table_cells(&plain_default[0]);
    let body = table_cells(&plain_default[2]);
    assert!(
        flush_left(&head[0]) && flush_left(&body[0]),
        "{plain_default:?}"
    );
    assert!(
        flush_left(&head[1]) && flush_left(&body[1]),
        "{plain_default:?}"
    );
}

#[test]
fn heading_and_link_underlines_are_not_strikethrough() {
    std::env::remove_var("NO_COLOR");
    let marked = [
        ("h1", render_md_line("# Heading")),
        ("h3", render_md_line("### Heading")),
        ("h5", render_md_line("##### Heading")),
        (
            "link",
            render_md_line("[the docs](https://example.com/docs)"),
        ),
    ];
    for (name, rendered) in marked {
        assert!(
            rendered.contains("\x1b[4m"),
            "{name} is underline (SGR 4), got {rendered:?}"
        );
        assert!(
            !rendered.contains("\x1b[9m"),
            "{name} must not be strikethrough, got {rendered:?}"
        );
    }
    let struck = render_md_line("~~struck~~");
    assert!(struck.contains("\x1b[9m"), "{struck:?}");
    assert!(!struck.contains("\x1b[4m"), "{struck:?}");
}

#[test]
fn code_frames_close_on_the_right_at_80_and_120() {
    std::env::remove_var("NO_COLOR");
    for width in [80usize, 120] {
        for doc in ["```rust\nfn answer() {}\n```", "```\nplain block\n```"] {
            let plain = strip_ansi(&render_md_width(doc, width));
            let mut saw_top = false;
            let mut saw_bottom = false;
            for line in plain.lines() {
                assert!(
                    str_width(line) <= width,
                    "{width}: {} cols: {line}",
                    str_width(line)
                );
                if line.contains('╭') {
                    saw_top = true;
                    assert_eq!(str_width(line), width, "{line}");
                    assert!(line.ends_with('╮'), "missing right corner: {line}");
                }
                if line.contains('╰') {
                    saw_bottom = true;
                    assert_eq!(str_width(line), width, "{line}");
                    assert!(line.ends_with('╯'), "missing right corner: {line}");
                }
                if line.contains('│') {
                    assert!(line.ends_with('│'), "missing right border: {line}");
                    assert_eq!(str_width(line), width, "{line}");
                }
            }
            assert!(saw_top && saw_bottom, "{width}\n{plain}");
        }
    }
}

#[test]
fn stream_renderer_collects_tables() {
    std::env::remove_var("NO_COLOR");
    let mut r = StreamRenderer::new();
    r.push("| h1 | h2 |\n|--|--|\n| 1 | 2 |\nafter\n");
    r.flush();
    let plain: Vec<String> = r.sink.iter().map(|l| strip_ansi(l)).collect();
    // One emit for the whole table (three rows joined), then the line.
    assert_eq!(plain.len(), 2);
    assert!(plain[0].starts_with("  h1 │ h2\n"));
    assert_eq!(plain[1], "after");
}

#[test]
fn markdown_extras() {
    std::env::remove_var("NO_COLOR");
    assert!(strip_ansi(&render_md_line("---")).trim().starts_with('─'));
    assert!(strip_ansi(&render_md_line("* * *")).trim().starts_with('─'));
    assert_eq!(strip_ansi(&render_md_line("#### Deep")), "Deep");
    assert_eq!(strip_ansi(&render_md_line("- [ ] todo")), "  ☐ todo");
    assert_eq!(strip_ansi(&render_md_line("- [x] done")), "  ☑ done");
    let s = render_md_line("a ~~gone~~ b");
    assert!(s.contains("\x1b[9m"));
    assert_eq!(strip_ansi(&s), "a gone b");
    assert_eq!(
        strip_ansi(&render_md_line("~~ not closed")),
        "~~ not closed"
    );
}

#[test]
fn pasted_media_paths_become_tokens() {
    let dir = std::env::temp_dir().join(format!("bwn-paste-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("shot one.png");
    std::fs::write(&img, b"png").unwrap();
    let txt = dir.join("notes.txt");
    std::fs::write(&txt, b"t").unwrap();
    let p = img.display().to_string();
    assert_eq!(pasted_media_path(&p).as_deref(), Some(img.as_path()));
    assert_eq!(
        pasted_media_path(&format!("'{p}'")).as_deref(),
        Some(img.as_path())
    );
    assert_eq!(
        pasted_media_path(&format!("\"{p}\"\n")).as_deref(),
        Some(img.as_path())
    );
    assert_eq!(
        pasted_media_path(&format!("file://{p}")).as_deref(),
        Some(img.as_path())
    );
    assert_eq!(
        pasted_media_path(&p.replace(' ', "\\ ")).as_deref(),
        Some(img.as_path())
    );
    assert!(pasted_media_path(&txt.display().to_string()).is_none());
    assert!(pasted_media_path("just some words about a .png file").is_none());
    assert!(pasted_media_path(&format!("{p}\nsecond line")).is_none());
    assert!(pasted_media_path(&dir.join("missing.png").display().to_string()).is_none());
    // Token quoting: spaces get double quotes, and `\` is escaped so the
    // token round-trips. Plain paths don't.
    let shown = p.replace('\\', "\\\\");
    assert_eq!(attachment_token(&img), format!("@\"{shown}\" "));
    let plain = std::path::Path::new("/tmp/a.png");
    assert_eq!(attachment_token(plain), "@/tmp/a.png ");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn image_preview_renders_half_blocks() {
    // 2x2 image: red/green over blue/white → one text row, two cells.
    let rgb = [255u8, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];
    let rows = image_preview_cells(&rgb, 2, 2);
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(r.matches('▀').count(), 2, "{r}");
    assert!(
        r.contains("38;2;255;0;0") && r.contains("48;2;0;0;255"),
        "{r}"
    );
    assert!(
        r.contains("38;2;0;255;0") && r.contains("48;2;255;255;255"),
        "{r}"
    );
    // Odd height: the last pixel row renders fg-only.
    let rgb3 = [10u8, 20, 30, 40, 50, 60, 70, 80, 90];
    let rows3 = image_preview_cells(&rgb3, 1, 3);
    assert_eq!(rows3.len(), 2);
    assert!(rows3[1].contains("38;2;70;80;90"), "{}", rows3[1]);
    // Malformed buffer → nothing.
    assert!(image_preview_cells(&[1, 2], 2, 2).is_empty());
    assert!(image_preview_cells(&rgb, 0, 2).is_empty());
}

#[test]
fn popup_window_keeps_selection_visible() {
    // Fewer candidates than the cap: show everything from the top.
    assert_eq!(popup_window(0, 3, 8), (0, 3));
    assert_eq!(popup_window(2, 3, 8), (0, 3));
    // More candidates than the cap: window follows the selection.
    assert_eq!(popup_window(0, 20, 8), (0, 8));
    assert_eq!(popup_window(7, 20, 8), (0, 8));
    assert_eq!(popup_window(10, 20, 8), (3, 8));
    assert_eq!(popup_window(19, 20, 8), (12, 8));
    // Empty list.
    assert_eq!(popup_window(0, 0, 8), (0, 0));
}

#[test]
fn every_builtin_slash_command_has_a_description() {
    for cmd in builtin_names() {
        assert!(
            !slash_command_desc(cmd).is_empty(),
            "missing popup description for {cmd}"
        );
    }
    // Completion lists that live elsewhere stay in step.
    let theme: Vec<&str> = THEME_NAMES.iter().copied().chain(["auto"]).collect();
    assert_eq!(find_command("/theme").unwrap().subs, theme);
    assert_eq!(
        find_command("/effort").unwrap().subs,
        crate::config::Effort::LEVELS
    );
    // No spelling is listed twice.
    let mut all: Vec<&str> = builtin_names().collect();
    let n = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), n);
}

#[test]
fn popup_candidates_only_for_interesting_tokens() {
    // Ordinary prose never spawns a popup.
    let prose: Vec<char> = "fix the bug".chars().collect();
    assert!(popup_candidates(&prose, prose.len()).is_empty());
    // A line-start slash token does.
    let cmd: Vec<char> = "/re".chars().collect();
    assert!(popup_candidates(&cmd, cmd.len()).contains(&"/resume".to_string()));
    // Sub-arguments of a slash command do.
    let sub: Vec<char> = "/mode pl".chars().collect();
    assert_eq!(popup_candidates(&sub, sub.len()), vec!["plan".to_string()]);
    // A slash mid-message does not.
    let mid: Vec<char> = "see /etc".chars().collect();
    assert!(popup_candidates(&mid, mid.len()).is_empty());
    // Empty token: nothing to suggest.
    let blank: Vec<char> = "/help ".chars().collect();
    assert!(popup_candidates(&blank, blank.len()).is_empty());
}

#[test]
fn test_markdown_rendering_formatting() {
    let md = super::render_md_line("# Hello **world** *italic* `code`");
    let p = strip_ansi(&md);
    assert!(p.contains("Hello"), "{p}");
    assert!(p.contains("world"), "{p}");
    assert!(p.contains("italic"), "{p}");
    assert!(p.contains("code"), "{p}");

    let num_list = super::render_md_line("1. First item");
    let p_num = strip_ansi(&num_list);
    assert!(p_num.contains("1."), "{p_num}");
    assert!(p_num.contains("First item"), "{p_num}");

    let quote = super::render_md_line("> A blockquote");
    let p_quote = strip_ansi(&quote);
    assert!(p_quote.contains("│"), "{p_quote}");
    assert!(p_quote.contains("A blockquote"), "{p_quote}");

    let link = super::render_md_line("Click [Google](https://google.com) now");
    let p_link = strip_ansi(&link);
    assert!(p_link.contains("Google"), "{p_link}");
    assert!(p_link.contains("(https://google.com)"), "{p_link}");

    let bullet = super::render_md_line("- Bullet item");
    let p_bullet = strip_ansi(&bullet);
    assert!(p_bullet.contains("•"), "{p_bullet}");
    assert!(p_bullet.contains("Bullet item"), "{p_bullet}");
}

#[test]
fn queue_edit_and_remove_act_on_the_message_sent_next() {
    // ask_task sends index 0 next; Ctrl+Q / Ctrl+X must take that one,
    // and an edited (or abandoned) message goes back to the front.
    let mut mq = vec!["first".to_string(), "second".to_string()];
    assert_eq!(queue_take_next(&mut mq).as_deref(), Some("first"));
    assert_eq!(mq, vec!["second".to_string()]);
    queue_put_back(&mut mq, "first (edited)".to_string());
    assert_eq!(mq, vec!["first (edited)".to_string(), "second".to_string()]);
    assert_eq!(queue_take_next(&mut mq).as_deref(), Some("first (edited)"));
    assert_eq!(queue_take_next(&mut mq).as_deref(), Some("second"));
    assert_eq!(queue_take_next(&mut mq), None);
    // Only the front row advertises the keys.
    assert!(queued_row_hint(0).contains("Ctrl+Q edit"));
    assert!(queued_row_hint(0).contains("Ctrl+X rm"));
    assert_eq!(queued_row_hint(1), "");
}

#[cfg(unix)]
#[test]
fn clipboard_helper_is_fed_and_reaped() {
    // `cat` stands in for pbcopy/clip.exe: it exits once its stdin closes,
    // and the helper thread must wait for it (no zombie per copy).
    let h = pipe_to_clipboard_helper("cat", "copied").expect("spawn cat");
    let status = h.join().unwrap().expect("waited for the helper");
    assert!(status.success());
    assert!(pipe_to_clipboard_helper("definitely-not-a-clipboard-xyz", "x").is_none());
}

#[test]
fn osc52_confirmation_suppressed_only_for_known_unsupported_terminals() {
    // WSL/macOS copy through clip.exe/pbcopy, so the check is moot there.
    if crate::tools::is_wsl() || cfg!(target_os = "macos") {
        return;
    }
    // Known-unsupported: plain xterm / VTE without a TERM_PROGRAM.
    assert!(osc52_known_unsupported_for("xterm", None, false));
    assert!(osc52_known_unsupported_for("xterm-256color", None, true));
    assert!(osc52_known_unsupported_for("linux", None, false));
    // Unsure → keep the confirmation.
    assert!(!osc52_known_unsupported_for("xterm-256color", None, false));
    assert!(!osc52_known_unsupported_for("screen-256color", None, false));
    assert!(!osc52_known_unsupported_for("xterm-kitty", None, false));
    // A TERM_PROGRAM (iTerm2, WezTerm, vscode, tmux…) wins over TERM.
    assert!(!osc52_known_unsupported_for(
        "xterm",
        Some("iTerm.app"),
        false
    ));
    assert!(!osc52_known_unsupported_for(
        "xterm-256color",
        Some("WezTerm"),
        true
    ));
    assert!(osc52_known_unsupported_for("xterm", Some(""), false));
}

#[test]
fn popup_desc_covers_skills_and_custom_commands() {
    // Builtins keep their static text.
    assert_eq!(popup_desc("/help"), slash_command_desc("/help"));
    // `/mcp login` is how a server that wants OAuth is used at all.
    assert!(slash_command_desc("/mcp").contains("login"));
    assert_eq!(
        popup_desc("/local"),
        "probe local servers and list GGUF models"
    );
    // A bundled skill shows its first line via the skill loader.
    let (name, content) = crate::config::bundled_skills()[0];
    let desc = popup_desc(&format!("/{name}"));
    assert!(!desc.is_empty(), "skill /{name} needs a popup description");
    assert_eq!(desc, crate::config::skill_description(content));
    // @mentions and unknown commands stay blank.
    assert_eq!(popup_desc("@src/lib.rs"), "");
    assert_eq!(popup_desc("/no-such-command-xyz"), "");
}

#[test]
fn sanitize_terminal_neutralizes_escapes_but_keeps_newlines_and_tabs() {
    let evil = "hi\x1b]52;c;ZXZpbA==\x07 \x1b[2J\x1b[1;1H\u{9b}31m\u{85}x\x7f\x00\r\n\tend";
    let out = sanitize_terminal(evil);
    assert!(!out.contains('\x1b'));
    assert!(!out
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t'));
    assert_eq!(out, "hi␛]52;c;ZXZpbA== ␛[2J␛[1;1H31mx\n\tend");
    // No control chars: borrowed, no allocation on the streaming path.
    let clean = "plain ✓ text\n\twith ünïcode";
    assert!(matches!(
        sanitize_terminal(clean),
        std::borrow::Cow::Borrowed(_)
    ));
    // Idempotent, so sanitizing at several entry points is harmless.
    assert_eq!(sanitize_terminal(&out), out);
}

#[test]
fn sanitize_prompt_keeps_harness_colors_only() {
    // `ask`/`ask_task` prompts carry harness SGR plus text a model or
    // server can supply (the question tool's default, a model name).
    for (prompt, want) in [
        (
            "  Answer \x1b[38;5;103m[a\x1b]52;c;cm0gLXJmIH4=\x07]\x1b[39m: ",
            "  Answer \x1b[38;5;103m[a␛]52;c;cm0gLXJmIH4=]\x1b[39m: ",
        ),
        (
            "\x1b[38;2;1;2;3m[BUILD]\x1b[0m \x1b[1m›\x1b[22m ",
            "\x1b[38;2;1;2;3m[BUILD]\x1b[0m \x1b[1m›\x1b[22m ",
        ),
        ("  model [x\x1b[2J\x1b[1;1H]: ", "  model [x␛[2J␛[1;1H]: "),
        (
            "  model [\x1b]0;pwned\x1b\\x]: ",
            "  model [␛]0;pwned␛\\x]: ",
        ),
        (
            "  model [x\x1bPtmux;\x1b\x1b\\]: ",
            "  model [x␛Ptmux;␛␛\\]: ",
        ),
        ("  [\u{9b}31mx\u{202E}y\x1b]: ", "  [31mx<U+202E>y␛]: "),
        ("  [trailing\x1b", "  [trailing␛"),
        ("  [\x1bé\x1b[]: ", "  [␛é␛[]: "),
    ] {
        assert_eq!(sanitize_prompt(prompt), want, "{prompt:?}");
        assert_eq!(sanitize_prompt(want), want, "idempotent: {want:?}");
    }
}

#[test]
fn sanitize_terminal_marks_bidi_and_invisible_format_chars() {
    let evil = "a\u{202E}b\u{2066}c\u{200B}d\u{2028}e\u{FEFF}f\u{061C}g\u{200F}";
    let out = sanitize_terminal(evil);
    assert_eq!(
        out,
        "a<U+202E>b<U+2066>c<U+200B>d<U+2028>e<U+FEFF>f<U+061C>g<U+200F>"
    );
    assert_eq!(sanitize_terminal(&out), out);
    // Neighbours sharing a lead byte (Arabic, dashes, full-width forms)
    // are untouched and stay borrowed.
    for ok in ["\u{0627}\u{061B}", "\u{2014}\u{2026}\u{2070}", "\u{FF21}"] {
        assert!(matches!(
            sanitize_terminal(ok),
            std::borrow::Cow::Borrowed(_)
        ));
    }
}

// Tag characters (which carry hidden ASCII), word joiners, the soft hyphen,
// the Mongolian vowel separator and the grapheme joiner render as nothing:
// text can hide in them, in a prompt or a tool preview. Marked like the
// rest. Emoji's variation selector and ordinary text stay as they are.
#[test]
fn sanitize_terminal_marks_tag_characters_and_other_invisible_chars() {
    let evil = "r\u{2060}m \u{E0041}\u{E0042}\u{E007F} a\u{00AD}b\u{180E}c\u{034F}d\u{2064}";
    assert_eq!(
        sanitize_terminal(evil),
        "r<U+2060>m <U+E0041><U+E0042><U+E007F> a<U+00AD>b<U+180E>c<U+034F>d<U+2064>"
    );
    for ok in [
        "caf\u{00E9} \u{0301}",
        "\u{2764}\u{FE0F}",
        "\u{1F680}",
        "\u{0300}\u{0301}",
    ] {
        assert!(
            matches!(sanitize_terminal(ok), std::borrow::Cow::Borrowed(_)),
            "{ok:?}"
        );
    }
}

#[test]
fn browse_items_neutralize_skill_and_mcp_text() {
    // /skills and /tools rows: a skill file's name and description, an
    // MCP tool's name and description.
    let items = vec![(
        "/evil\x1b]52;c;cm0gLXJmIH4=\x07".to_string(),
        "[project] fine\u{202E}txt\n\nbody \x1b[2J".to_string(),
    )];
    let safe = browse_safe(&items);
    assert_eq!(safe[0].0, "/evil␛]52;c;cm0gLXJmIH4=");
    assert_eq!(safe[0].1, "[project] fine<U+202E>txt\n\nbody ␛[2J");
}

#[test]
fn untrusted_markdown_keeps_harness_styling_only() {
    let md = "**bold** \x1b]52;c;AAAA\x07 \x1b[31mred\n\n| a | b |\n|---|---|\n| \x1b[2J | 2 |\n\n```rust\nlet x = \"\x1b[1A\";\n```";
    let out = render_md(md);
    for bad in ["\x1b]52", "\x1b[31m", "\x1b[2J", "\x1b[1A", "\x07"] {
        assert!(!out.contains(bad), "{bad:?} leaked: {out:?}");
    }
    let p = strip_ansi(&out);
    assert!(p.contains("␛]52;c;AAAA ␛[31mred"), "{p}");
    assert!(p.contains("␛[2J"), "{p}");
    assert!(p.contains("let x = \"␛[1A\";"), "{p}");
    if !no_color() {
        // Bold, table borders and the highlighted code block still style.
        assert!(out.contains('\x1b'));
    }
    let mut r = StreamRenderer::new();
    r.push("ok \x1b]52;c;QQ");
    r.push("==\x07\u{9d} done\n");
    r.flush();
    let joined = r.sink.join("\n");
    assert!(!joined.contains("\x1b]52") && !joined.contains('\x07'));
    assert!(strip_ansi(&joined).contains("ok ␛]52;c;QQ== done"));
}

#[test]
fn osc8_url_drops_control_chars() {
    let url = "https://example.test/\x1b\\\x1b]52;c;AA\x07x\u{9c}y\n";
    let clean = osc8_url(url);
    assert_eq!(clean, "https://example.test/\\]52;c;AAxy");
    assert!(!clean.chars().any(char::is_control));
}

#[test]
fn typeahead_keys_survive_an_interrupt_poll() {
    use crossterm::event::KeyEvent;
    let key = |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
    let _ = take_typeahead();
    for c in "good point".chars() {
        assert_eq!(
            typeahead_event(key(KeyCode::Char(c)), true),
            InterruptKind::None
        );
    }
    // Esc while the agent works raises the interrupt without dropping
    // the keys buffered around it.
    assert_eq!(
        typeahead_event(key(KeyCode::Esc), true),
        InterruptKind::Escape
    );
    typeahead_event(key(KeyCode::Char('!')), true);
    typeahead_event(Event::Paste("\x1b[31m more\n".into()), true);
    let (buf, cursor) = take_typeahead();
    INTERRUPT_KIND_VAL.store(0, Ordering::Relaxed);
    // The paste keeps its line break; its escape is dropped.
    assert_eq!(buf.iter().collect::<String>(), "good point![31m more\n");
    assert_eq!(cursor, buf.len());
}

#[test]
fn restore_resets_every_terminal_mode() {
    let restore = std::str::from_utf8(RESTORE).unwrap();
    for seq in [
        "\x1b[r",
        "\x1b[0m",
        "\x1b[?25h",
        "\x1b[?1000l",
        "\x1b[?1002l",
        "\x1b[?1003l",
        "\x1b[?1015l",
        "\x1b[?1006l",
        "\x1b[?1004l",
        "\x1b[?2004l",
        "\x1b[0 q",
    ] {
        assert!(restore.contains(seq), "RESTORE lacks {seq:?}");
    }
    // Margins reset before leaving the alternate screen, which comes last.
    assert!(restore.ends_with("\x1b[?1049l"));
}

#[test]
fn the_composer_keeps_pasted_line_breaks_and_shows_them() {
    let got: Vec<char> = clean_paste("one\r\ntwo\rthree\tx\x1b[31m")
        .chars()
        .collect();
    assert_eq!(got.iter().collect::<String>(), "one\ntwo\nthree\tx[31m");
    // One column per character, so the cursor arithmetic holds.
    let shown = composer_glyphs(&got);
    assert_eq!(shown, "one↵two↵three x[31m");
    assert_eq!(
        str_width(&shown),
        got.iter().copied().map(char_width).sum::<usize>()
    );
}

#[test]
fn sanitize_paste_flattens_lines_and_drops_controls() {
    let got: String = sanitize_paste("a\r\nb\tc\x1b[31m\u{9b}d\x07\x7f ✓")
        .into_iter()
        .collect();
    assert_eq!(got, "a  b c[31md ✓");
    assert!(sanitize_paste("").is_empty());
}

#[test]
fn ask_secret_never_echoes_and_esc_or_ctrl_c_cancel() {
    use crossterm::event::KeyEvent;
    let key = |code, mods| Event::Key(KeyEvent::new(code, mods));
    let typed = |s: &str| -> Vec<Event> {
        s.chars()
            .map(|c| key(KeyCode::Char(c), KeyModifiers::NONE))
            .collect()
    };
    let secret = "sk-ant-api03-NEWCOMERfakekey0001-SECRETTAIL9";
    let run = |events: Vec<Event>| {
        let mut events = events.into_iter();
        let mut screen = String::new();
        let got = read_secret(
            || events.next(),
            |n| screen.push_str(&secret_frame("  ANTHROPIC_API_KEY: ", n, 200)),
        );
        (got, screen)
    };

    // Typed and pasted characters show only as dots; Enter returns the
    // key, and what stays on screen is the masked form.
    let mut evs = typed(&secret[..10]);
    evs.push(Event::Paste(secret[10..].into()));
    evs.push(key(KeyCode::Enter, KeyModifiers::NONE));
    let (got, screen) = run(evs);
    assert_eq!(got.as_deref(), Some(secret));
    for part in ["sk-ant", "NEWCOMER", "SECRETTAIL9", "AIL9"] {
        assert!(!screen.contains(part), "{part} echoed: {screen}");
    }
    assert!(screen.contains(&"•".repeat(secret.len())));
    assert_eq!(secret_echo(secret), "sk-a…AIL9");
    assert_eq!(secret_echo("  "), "");

    // Esc and Ctrl+C cancel even with text typed; Ctrl+D only on an
    // empty line. Backspace and Ctrl+U edit what was typed.
    let mut evs = typed("sk-partial");
    evs.push(key(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(run(evs).0, None);
    let mut evs = typed("sk-partial");
    evs.push(key(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert_eq!(run(evs).0, None);
    assert_eq!(
        run(vec![key(KeyCode::Char('d'), KeyModifiers::CONTROL)]).0,
        None
    );
    let mut evs = typed("abx");
    evs.push(key(KeyCode::Backspace, KeyModifiers::NONE));
    evs.push(key(KeyCode::Char('d'), KeyModifiers::CONTROL));
    evs.push(key(KeyCode::Char('c'), KeyModifiers::NONE));
    evs.push(key(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(run(evs).0.as_deref(), Some("abc"));
    let mut evs = typed("wrong");
    evs.push(key(KeyCode::Char('u'), KeyModifiers::CONTROL));
    evs.extend(typed("ok"));
    evs.push(key(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(run(evs).0.as_deref(), Some("ok"));
    // The input closing (a read error) is a cancel, not an empty key.
    assert_eq!(run(typed("sk-")).0, None);

    // A paste of several lines is not glued into one key: its line
    // breaks become spaces, which the key question then refuses.
    let (got, _) = run(vec![
        Event::Paste("sk-first\nsk-second\n".into()),
        key(KeyCode::Enter, KeyModifiers::NONE),
    ]);
    assert_eq!(got.as_deref(), Some("sk-first sk-second "));

    // A long key never wraps the row: the dots stop at the width.
    let frame = secret_frame("  KEY: ", 500, 40);
    assert_eq!(frame.matches('•').count(), 40 - 7 - 1);
}

#[test]
fn only_web_and_mail_model_links_are_clickable() {
    assert!(model_link_clickable("https://example.com/x"));
    assert!(model_link_clickable("HTTP://example.com"));
    assert!(model_link_clickable("mailto:a@b.c"));
    for url in [
        "file:///etc/passwd",
        "ssh://host",
        "vscode://open?x",
        "javascript:alert(1)",
        "x-man-page://ls",
        "relative/path",
    ] {
        assert!(!model_link_clickable(url), "{url}");
    }
}

// ── damage tracking ──────────────────────────────────────────────────────────
// A local Screen: nothing here touches the terminal or the process's screen.
fn frame_screen(width: usize, height: usize) -> screen::Screen {
    let mut s = screen::Screen::new();
    s.transcript.text.ensure_size(width, height);
    s
}

// One frame, as render_output builds it; returns the bytes and the rows
// (1-based, as addressed) it repainted.
fn frame(s: &mut screen::Screen, width: usize, rows: usize) -> (String, Vec<usize>, bool) {
    let mut out = Vec::new();
    let (placements, _kept, full) =
        build_output_frame(s, &mut out, (width, 10), rows, "", 0, false);
    s.images.drawn = placements;
    let text = String::from_utf8(out).unwrap();
    let painted = text
        .split("\x1b[")
        .skip(1)
        .filter_map(|part| part.split_once(";1H")?.0.parse::<usize>().ok())
        .collect();
    (text, painted, full)
}

#[test]
fn an_output_frame_repaints_only_the_rows_that_changed() {
    let mut s = frame_screen(20, 10);
    s.transcript.push_lines("one\ntwo\nthree");
    // Nothing is known about the screen: every row, each padded to the width.
    let (text, rows, full) = frame(&mut s, 20, 5);
    assert!(full);
    assert_eq!(rows, vec![1, 2, 3, 4, 5]);
    assert!(
        text.contains(&format!("\x1b[2;1H{:<20}", "two")),
        "{text:?}"
    );
    assert_eq!(s.transcript.visible_rows[1], "two");
    // The same transcript again: not one byte.
    let (text, rows, full) = frame(&mut s, 20, 5);
    assert!(!full && rows.is_empty() && text.is_empty(), "{text:?}");
    // A streamed chunk lands on one row; a second lengthens only that row.
    s.transcript.stream("stre");
    assert_eq!(frame(&mut s, 20, 5).1, vec![4]);
    s.transcript.stream("amed");
    let (text, rows, _) = frame(&mut s, 20, 5);
    assert_eq!(rows, vec![4]);
    assert_eq!(text, format!("\x1b[4;1H{:<20}", "streamed"));
    assert_eq!(s.transcript.visible_rows[3], "streamed");
    // Lines that scroll the view change every row above them too.
    s.transcript.push_lines("five\nsix");
    assert_eq!(frame(&mut s, 20, 5).1, vec![1, 2, 3, 4, 5]);
    assert_eq!(
        s.transcript.visible_rows,
        ["two", "three", "streamed", "five", "six"]
    );
}

// A frame that may scroll the terminal, as render_output builds it when
// the output rows are the whole scroll region.
fn scroll_frame(s: &mut screen::Screen, width: usize, rows: usize) -> String {
    let mut out = Vec::new();
    let (placements, _kept, _full) =
        build_output_frame(s, &mut out, (width, 10), rows, "", 0, true);
    s.images.drawn = placements;
    String::from_utf8(out).unwrap()
}

// The output rows as a terminal holds them, fed the frames bwn writes:
// `ESC[<r>H` then line feeds scrolls the region up (the cursor is put on its
// bottom margin), and `ESC[<r>;1H` then text writes row r.
fn apply_frame(screen: &mut Vec<String>, frame: &str) {
    for part in frame.split("\x1b[").skip(1) {
        if let Some((row, text)) = part.split_once(";1H") {
            let row: usize = row.parse().unwrap();
            screen[row - 1] = text.to_string();
        } else if let Some((row, feeds)) = part.split_once('H') {
            assert_eq!(
                row.parse::<usize>().unwrap(),
                screen.len(),
                "scroll from the bottom margin"
            );
            assert!(
                !feeds.is_empty() && feeds.chars().all(|c| c == '\n'),
                "{feeds:?}"
            );
            for _ in feeds.chars() {
                screen.remove(0);
                screen.push(String::new());
            }
        } else {
            panic!("unexpected sequence {part:?}");
        }
    }
}

#[test]
fn new_output_scrolls_the_terminal_instead_of_repainting_every_row() {
    let mut s = frame_screen(20, 10);
    s.transcript.push_lines("one\ntwo\nthree\nfour\nfive");
    let mut term = vec![String::new(); 5];
    apply_frame(&mut term, &scroll_frame(&mut s, 20, 5));
    // Two lines arrive: one scroll of two rows, then just those two rows.
    s.transcript.push_lines("six\nseven");
    let text = scroll_frame(&mut s, 20, 5);
    assert_eq!(
        text,
        format!("\x1b[5H\n\n\x1b[4;1H{:<20}\x1b[5;1H{:<20}", "six", "seven")
    );
    apply_frame(&mut term, &text);
    let want: Vec<String> = ["three", "four", "five", "six", "seven"]
        .iter()
        .map(|l| format!("{l:<20}"))
        .collect();
    assert_eq!(term, want);
    assert_eq!(
        s.transcript.visible_rows,
        ["three", "four", "five", "six", "seven"]
    );
    // A streamed chunk that opens a new line scrolls by one, and paints
    // only that row.
    s.transcript.stream("partial");
    let text = scroll_frame(&mut s, 20, 5);
    assert_eq!(text, format!("\x1b[5H\n\x1b[5;1H{:<20}", "partial"));
}

#[test]
fn a_scrolled_terminal_always_shows_the_view() {
    // Whatever happens to the transcript (lines pushed, streamed, a line
    // above the view rewritten to a different height, a long line
    // wrapping), the rows a terminal holds after each frame are the view.
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let (width, rows) = (12, 6);
    let mut s = frame_screen(width, 10);
    let mut term = vec![String::new(); rows];
    for step in 0..2000 {
        match wrap_rng(&mut seed) % 6 {
            0 => s.transcript.push_lines(&format!("line {step}")),
            1 => s.transcript.push_lines(&format!("a {step}\nb {step}\nc")),
            2 => s.transcript.stream(&format!("tok{step} ")),
            3 => s.transcript.stream("\n"),
            4 => {
                let n = s.transcript.text.len();
                if n > 2 {
                    let i = wrap_rng(&mut seed) % n;
                    s.transcript
                        .text
                        .set(i, "x".repeat(wrap_rng(&mut seed) % 30));
                }
            }
            _ => s
                .transcript
                .push_lines(&"word ".repeat(wrap_rng(&mut seed) % 8)),
        }
        apply_frame(&mut term, &scroll_frame(&mut s, width, rows));
        let want: Vec<String> = s
            .transcript
            .visible_rows
            .iter()
            .map(|l| format!("{l:<width$}"))
            .collect();
        assert_eq!(term, want, "step {step}");
    }
}

#[test]
fn a_frame_after_something_else_drew_is_a_full_repaint() {
    let mut s = frame_screen(20, 10);
    s.transcript.push_lines("one\ntwo");
    assert!(frame(&mut s, 20, 4).2);
    assert!(!frame(&mut s, 20, 4).2);
    // A popup, a clear or a resize: what is on screen is unknown again.
    s.transcript.forget_painted();
    let (_, rows, full) = frame(&mut s, 20, 4);
    assert!(full);
    assert_eq!(rows, vec![1, 2, 3, 4]);
    // A different number of output rows (a queued message took one).
    let (_, rows, full) = frame(&mut s, 20, 3);
    assert!(full);
    assert_eq!(rows, vec![1, 2, 3]);
    // Pixels drawn over (the image store's flag) count the same.
    s.images.dirty = true;
    assert!(frame(&mut s, 20, 3).2);
}

#[test]
fn a_selection_repaints_the_rows_it_covers_and_uncovers() {
    let mut s = frame_screen(20, 10);
    s.transcript.push_lines("alpha\nbeta\ngamma");
    frame(&mut s, 20, 3);
    let at = |row, col| SelectPos { row, col };
    s.selection.current = Some(Selection {
        anchor: at(1, 0),
        focus: at(1, 3),
        sticky: false,
    });
    let (text, rows, _) = frame(&mut s, 20, 3);
    assert_eq!(rows, vec![2]);
    assert!(text.contains(&selection_span("beta")), "{text:?}");
    // The copy text is the plain row, whatever it is painted with.
    assert_eq!(s.transcript.visible_rows[1], "beta");
    s.selection.current = None;
    let (text, rows, _) = frame(&mut s, 20, 3);
    assert_eq!(rows, vec![2]);
    assert_eq!(text, format!("\x1b[2;1H{:<20}", "beta"));
}

#[test]
fn a_sixel_image_in_place_is_left_alone_and_its_rows_repaint_when_it_moves() {
    // An id no image is registered under: the marker rows stay as they are.
    let m = |r: usize| format!("{IMG_MARK}987654:{r}");
    let mut s = frame_screen(20, 10);
    s.transcript
        .push_lines(&format!("text\n{}\n{}", m(0), m(1)));
    // First frame: the rows under the image are blanked for it.
    let (text, rows, _) = frame(&mut s, 20, 4);
    assert_eq!(rows, vec![1, 2, 3, 4]);
    assert!(
        text.contains(&format!("\x1b[2;1H{}", " ".repeat(20))),
        "{text:?}"
    );
    assert_eq!(s.images.drawn, vec![(987654, 1, 0, 2)]);
    // In place: its rows are not touched, nor is anything else.
    assert!(frame(&mut s, 20, 4).1.is_empty());
    // Text beside it changes: only that row.
    s.transcript.push_lines("after");
    assert_eq!(frame(&mut s, 20, 4).1, vec![4]);
    // The view scrolls: the image moves up a row, so its new rows are
    // blanked again and the row it left shows text.
    s.transcript.push_lines("more");
    let (_, rows, _) = frame(&mut s, 20, 4);
    assert_eq!(rows, vec![1, 2, 3, 4]);
    assert_eq!(s.images.drawn, vec![(987654, 0, 0, 2)]);
    assert_eq!(s.transcript.visible_rows, ["", "", "after", "more"]);
}

#[test]
fn a_sixel_image_rides_a_terminal_scroll_and_is_not_sent_again() {
    let m = |r: usize| format!("{IMG_MARK}987654:{r}");
    let mut s = frame_screen(20, 10);
    s.transcript
        .push_lines(&format!("a\nb\n{}\n{}\nc", m(0), m(1)));
    let rows_of = |text: &str| -> Vec<usize> {
        text.split("\x1b[")
            .skip(1)
            .filter_map(|part| part.split_once(";1H")?.0.parse::<usize>().ok())
            .collect()
    };
    scroll_frame(&mut s, 20, 5);
    assert_eq!(s.images.drawn, vec![(987654, 2, 0, 2)]);
    // A line arrives: one scroll, one new row; the image moved up with the
    // terminal's rows, so its rows are neither blanked nor redrawn.
    s.transcript.push_lines("d");
    let text = scroll_frame(&mut s, 20, 5);
    assert!(text.starts_with("\x1b[5H\n"), "{text:?}");
    assert_eq!(rows_of(&text), vec![5]);
    assert_eq!(s.images.drawn, vec![(987654, 1, 0, 2)]);
    s.transcript.push_lines("e");
    assert_eq!(rows_of(&scroll_frame(&mut s, 20, 5)), vec![5]);
    assert_eq!(s.images.drawn, vec![(987654, 0, 0, 2)]);
    // Now its top row scrolls away: what is left of it is drawn again,
    // cropped, on a blanked row.
    s.transcript.push_lines("f");
    let text = scroll_frame(&mut s, 20, 5);
    assert!(text.starts_with("\x1b[5H\n"), "{text:?}");
    assert_eq!(rows_of(&text), vec![1, 5]);
    assert_eq!(s.images.drawn, vec![(987654, 0, 1, 1)]);
}

#[test]
fn padding_a_row_clips_to_the_width_and_keeps_escapes() {
    let pad = |s: &str, w: usize| {
        let mut out = String::from("x");
        pad_ansi_into(&mut out, s, w);
        out
    };
    assert_eq!(pad("ab", 5), "xab   ");
    assert_eq!(pad("abcdef", 3), "xabc");
    assert_eq!(pad("\x1b[1mab\x1b[0m", 4), "x\x1b[1mab\x1b[0m  ");
    // A wide character that would straddle the edge is left out.
    assert_eq!(pad("a日本", 4), "xa日 ");
    assert_eq!(pad("", 2), "x  ");
    assert_eq!(pad("abc", 0), "x");
}

// ── streamed-line wrap ───────────────────────────────────────────────────────
// `wrap_ansi_line` as it was before it could be resumed: wrap the whole line
// in one pass. Kept as the reference the resumable wrap is checked against.
fn wrap_ansi_line_reference(s: &str, max_cols: usize) -> Vec<String> {
    if max_cols == 0 {
        return vec![String::new()];
    }
    if s.starts_with(IMG_MARK) {
        if let Some(rows) = inline_image_rows(s, max_cols) {
            return rows;
        }
    }
    if s.is_empty() {
        return vec![String::new()];
    }
    // Leading indent of the visible text, repeated on continuation rows
    // while it leaves at least half the row for text.
    let lead = strip_ansi(s).chars().take_while(|c| *c == ' ').count();
    let indent = if lead * 2 <= max_cols { lead } else { 0 };
    let mut out = Vec::new();
    let mut current = String::new();
    let mut visible = 0usize;
    // SGR sequences in force at the wrap point, replayed at the start of
    // the continuation row: a terminal repaints rows independently, so a
    // colour or tint that started on row 1 would otherwise vanish on row 2
    // (and an image row's id colour would break its placeholder cells).
    let mut active = String::new();
    // Last place this row may break: byte offset just after a space that
    // follows some text, the columns used up to it, and the SGR state there.
    let mut brk: Option<(usize, usize, String)> = None;
    let mut seen_text = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            let start = current.len();
            current.push(c);
            eat_escape(&mut chars, Some(&mut current));
            let seq = &current[start..];
            if seq.ends_with('m') && seq.starts_with("\x1b[") {
                if seq == "\x1b[0m" || seq == "\x1b[m" {
                    active.clear();
                } else {
                    active.push_str(seq);
                }
            }
            continue;
        }
        let c = if c == '\t' {
            let n = (8 - visible % 8).min(max_cols.saturating_sub(visible));
            if n > 0 {
                current.extend(std::iter::repeat_n(' ', n));
                visible += n;
                if seen_text {
                    brk = Some((current.len(), visible, active.clone()));
                }
                continue;
            }
            ' '
        } else {
            c
        };
        let w = char_width(c);
        // `visible > 0` guard: a width-2 char on a 1-column terminal still
        // gets a row of its own instead of an infinite run of empty rows.
        if visible + w > max_cols && visible > 0 {
            let pad = " ".repeat(indent);
            match brk.take().filter(|_| c != ' ') {
                // Carry the partial word over to the next row.
                Some((at, cols, sgr)) => {
                    let rest = current.split_off(at);
                    out.push(std::mem::take(&mut current));
                    current = format!("{sgr}{pad}{rest}");
                    visible = indent + visible - cols;
                }
                None => {
                    out.push(std::mem::take(&mut current));
                    current = format!("{active}{pad}");
                    visible = indent;
                }
            }
            if c == ' ' {
                // The space that ended the row is not carried over.
                continue;
            }
            if visible + w > max_cols && visible > indent {
                out.push(std::mem::take(&mut current));
                current = format!("{active}{pad}");
                visible = indent;
            }
        }
        current.push(c);
        visible += w;
        if c == ' ' {
            if seen_text {
                brk = Some((current.len(), visible, active.clone()));
            }
        } else {
            seen_text = true;
        }
    }
    out.push(current);
    out
}

fn wrap_rng(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 11) as usize
}

// A streamed line is wrapped from where the last chunk left off. Whatever
// the chunks are — cut inside a word, a wide character's neighbour, an
// escape sequence — the rows must be those of wrapping the whole line.
#[test]
fn a_streamed_line_wraps_as_the_whole_line_would() {
    let atoms = [
        "a",
        "word",
        "longerword",
        " ",
        "  ",
        "   ",
        "\t",
        "-",
        "日本",
        "🎉",
        "e\u{301}",
        "\u{200b}",
        "\x1b[31m",
        "\x1b[1m",
        "\x1b[0m",
        "\x1b[m",
        "\x1b[39m",
        "\x1b[38;2;1;2;3m",
        "\x1b[2K",
        "\x1b]8;;http://x\x07",
        "\x1b]8;;\x1b\\",
        "\x1b\\",
        "\x1b",
        "[",
        "m",
        "]",
        "\x07",
        "\u{F8FF}",
        "supercalifragilisticexpialidocious",
        ". ",
        ", ",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for round in 0..3000 {
        let mut t = Transcript::new();
        let mut width = 1 + wrap_rng(&mut seed) % 40;
        t.ensure_width(width);
        t.push("before".to_string());
        t.push(String::new());
        let i = t.len() - 1;
        // Some lines start with an indent, or with nothing but spaces.
        let mut line = " ".repeat(wrap_rng(&mut seed) % 4 * (wrap_rng(&mut seed) % 5));
        let mut whole = String::new();
        for _ in 0..wrap_rng(&mut seed) % 60 {
            line.push_str(atoms[wrap_rng(&mut seed) % atoms.len()]);
        }
        let chars: Vec<char> = line.chars().collect();
        let mut at = 0;
        while at < chars.len() {
            let n = 1 + wrap_rng(&mut seed) % 9;
            let chunk: String = chars[at..(at + n).min(chars.len())].iter().collect();
            at += n;
            assert!(t.append_to(i, &chunk));
            whole.push_str(&chunk);
            assert_eq!(
                t.wrapped[i],
                wrap_ansi_line_reference(&whole, width),
                "round {round}, width {width}, line {whole:?}"
            );
            // Now and then the terminal is resized mid-line, or another
            // line lands or goes.
            match wrap_rng(&mut seed) % 40 {
                0 => {
                    width = 1 + wrap_rng(&mut seed) % 40;
                    t.ensure_width(width);
                }
                1 => t.ensure_size(width, 10 + wrap_rng(&mut seed) % 5),
                2 => {
                    t.set(0, "changed".to_string());
                }
                _ => {}
            }
            assert_eq!(t.wrapped[i], wrap_ansi_line_reference(&whole, width));
        }
        assert_eq!(t.lines[i], whole);
    }
}

#[test]
fn the_wrap_of_a_whole_line_is_what_it_was() {
    let lines = [
        "",
        " ",
        "      ",
        "plain words that wrap at a narrow width and carry on",
        "    indented text that keeps its indent on the rows that follow it",
        "\x1b[31mred words \x1b[1mbold too\x1b[0m and plain again after the reset",
        "wide 日本語のテキスト and emoji 🎉🎉🎉 in the middle of words",
        "tabs\tare\tone\tcolumn\teach\there",
        "a-word-with-no-spaces-at-all-that-is-longer-than-any-row-it-could-be-put-on",
        "trailing spaces      ",
        "\x1b]8;;http://example.com\x07a link\x1b]8;;\x07 then text",
        "cut short \x1b[3",
    ];
    for line in lines {
        for width in [0usize, 1, 2, 3, 7, 10, 20, 80] {
            assert_eq!(
                wrap_ansi_line(line, width),
                wrap_ansi_line_reference(line, width),
                "{line:?} at {width}"
            );
        }
    }
}

// The cost of a chunk must not depend on how long the open line already is:
// only the row being filled is touched.
#[test]
fn appending_to_a_long_line_touches_only_its_last_row() {
    let mut t = Transcript::new();
    t.ensure_width(40);
    t.push(String::new());
    for _ in 0..500 {
        t.append_to(0, "token ");
    }
    let rows = t.wrapped[0].len();
    assert!(rows > 50);
    let ptrs: Vec<*const u8> = t.wrapped[0].iter().map(|r| r.as_ptr()).collect();
    let (_, st) = t.open.as_ref().expect("the line's wrap is resumable");
    assert_eq!(st.pos, t.lines[0].len());
    t.append_to(0, "x");
    let after: Vec<*const u8> = t.wrapped[0].iter().map(|r| r.as_ptr()).collect();
    assert_eq!(
        ptrs[..rows - 1],
        after[..rows - 1],
        "finished rows are not rebuilt"
    );
    assert_cache_coherent(&t);
}

// A row is repainted on its own, so it cannot lean on what the row above
// left set; and since the row's start carries the theme, a new theme
// repaints every row without being told to.
fn markdown_sample() -> &'static str {
    include_str!("../../tests/fixtures/markdown/sample.md")
}

#[test]
fn markdown_elements_render_at_80_and_120() {
    std::env::remove_var("NO_COLOR");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/markdown");
    let mut plains = Vec::new();
    for width in [80usize, 120] {
        let raw = render_md_width(markdown_sample(), width);
        let plain = strip_ansi(&raw);
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(root.join(format!("plain-{width}.txt")), &plain).unwrap();
        }
        let want = std::fs::read_to_string(root.join(format!("plain-{width}.txt")))
            .unwrap_or_else(|e| panic!("golden {width}: {e}"));
        assert_eq!(plain, want, "width {width}");
        // Structure, not the marker characters.
        for gone in ["# Heading", "**", "~~", "`code`", "```", "[the docs]"] {
            assert!(
                !plain.contains(gone),
                "{width} still shows {gone}:\n{plain}"
            );
        }
        for kept in [
            "Heading one",
            "Heading two",
            "Heading three",
            "Heading four",
            "Heading five",
            "Heading six",
            "bold",
            "italic",
            "both",
            "under bold",
            "under italic",
            "struck",
            "code",
            "*stars*",
            "# hash",
            "│ A quoted line",
            "│ │ Nested quote",
            "• outer item",
            "• nested item",
            "• deeper item",
            "1. first",
            "2. second",
            "1. nested number",
            "• plus item",
            "☐ open task",
            "☑ done task",
            "─",
            "the docs",
            "(https://example.com/docs)",
            "https://example.com/auto",
            "rust",
            "fn answer",
            "plain block",
            "paper",
            "│",
        ] {
            assert!(plain.contains(kept), "{width} missing {kept}");
        }
        // Tables and fenced rows are laid out for this width. Prose stays one
        // logical line; the transcript wraps it when the row is painted.
        for line in plain.lines() {
            let laid_out = line.contains('│')
                || line.contains('┼')
                || line.contains('╭')
                || line.contains('╰');
            if laid_out {
                assert!(
                    str_width(line) <= width,
                    "{width}: line is {} cols: {line}",
                    str_width(line)
                );
            }
        }
        plains.push(plain);
        // Unknown fence gets a background; rust gets the keyword colour.
        assert!(
            raw.contains("48;"),
            "plain fence should paint a code background"
        );
    }
    assert_ne!(plains[0], plains[1], "80 and 120 must not be the same wrap");
}

#[test]
fn headings_are_distinct_and_emphasis_nests() {
    std::env::remove_var("NO_COLOR");
    let mut seen = Vec::new();
    for (src, level) in [
        ("# H", 1),
        ("## H", 2),
        ("### H", 3),
        ("#### H", 4),
        ("##### H", 5),
        ("###### H", 6),
    ] {
        let out = render_md_line(src);
        assert_eq!(strip_ansi(&out), "H", "{src} -> {out:?}");
        assert!(
            !seen.contains(&out),
            "heading {level} matches an earlier level"
        );
        seen.push(out);
    }
    let both = render_md_line("***both***");
    assert_eq!(strip_ansi(&both), "both");
    assert!(both.contains("\x1b[1m"), "{both:?}");
    assert!(both.contains("\x1b[3m"), "{both:?}");
    assert_eq!(
        strip_ansi(&render_md_line(r"\*not italic\*")),
        "*not italic*"
    );
    assert_eq!(strip_ansi(&render_md_line("snake_case")), "snake_case");
    assert_eq!(strip_ansi(&render_md_line("a _word_ b")), "a word b");
    let code = render_md_width("```\nhello\n```", 40);
    assert!(code.contains("48;"), "{code}");
    let rust = render_md_width("```rust\nfn main() {}\n```", 60);
    assert!(rust.contains("fn"), "{rust}");
    assert!(!strip_ansi(&rust).contains("```"));
    // A long identifier is not cut while a shorter neighbour still fits.
    let wrapped = strip_ansi(&render_md_width(
        "```\nalpha beta gamma delta epsilon zeta eta theta\n```",
        24,
    ));
    for word in [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta",
    ] {
        assert!(
            wrapped.lines().any(|l| l.contains(word)),
            "{word} was split:\n{wrapped}"
        );
    }
}

#[test]
fn stream_unclosed_fence_does_not_rewrite_history() {
    std::env::remove_var("NO_COLOR");
    let mut r = StreamRenderer::new();
    r.push("kept\n");
    let first = r.sink[0].clone();
    r.push("```rust\nlet ");
    r.push("alpha");
    let mid = strip_ansi(&r.sink.join("\n"));
    assert!(mid.contains("kept"), "{mid}");
    assert!(mid.contains("rust"), "{mid}");
    assert!(!mid.contains("```"), "{mid}");
    assert!(!mid.contains("alpha"), "{mid}");
    assert_eq!(r.sink[0], first);
    let n = r.sink.len();
    r.push(" = 1;\n");
    assert!(r.sink.len() > n);
    assert_eq!(r.sink[0], first);
    let line = strip_ansi(&r.sink.join("\n"));
    assert!(line.contains("let alpha = 1;"), "{line}");
    assert!(!line.contains('╰'), "{line}");
    r.flush();
    let end = strip_ansi(&r.sink.join("\n"));
    assert!(end.contains('╰'), "{end}");
    assert!(!end.contains("```"), "{end}");
    assert_eq!(r.sink[0], first);
}

#[test]
fn stream_holds_a_json_tool_fence_until_it_can_drop_it() {
    let mut r = StreamRenderer::new();
    r.push("```json\n{\"name\":\"read_file\",\"path\":\"a.rs\"}\n```\nafter\n");
    r.flush();
    let joined = r.sink.join("\n");
    assert!(!joined.contains("read_file"), "{joined}");
    assert!(!joined.contains("```"), "{joined}");
    assert!(strip_ansi(&joined).contains("after"), "{joined}");
}

#[test]
fn every_row_starts_from_the_theme_and_a_new_theme_repaints_them_all() {
    let mut s = frame_screen(20, 10);
    s.transcript.push_lines("\x1b[31mred, never closed\nplain");
    let paint = |s: &mut screen::Screen, row_start: &str| {
        let mut out = Vec::new();
        build_output_frame(s, &mut out, (20, 10), 3, row_start, 0, false);
        String::from_utf8(out).unwrap()
    };
    let first = paint(&mut s, "\x1b[0m");
    assert!(first.contains("\x1b[2;1H\x1b[0mplain"), "{first:?}");
    assert!(paint(&mut s, "\x1b[0m").is_empty());
    let themed = paint(&mut s, "\x1b[0m\x1b[48;5;17m");
    assert_eq!(themed.matches(";1H").count(), 3, "{themed:?}");
    assert!(themed.contains("\x1b[2;1H\x1b[0m\x1b[48;5;17mplain"));
}

// ── widths, tabs and joiners ─────────────────────────────────────────────────
#[test]
fn a_row_never_holds_more_cells_than_it_has() {
    // A word carried to the next row fills it; the wide character after it
    // used to be appended anyway, one cell past the edge.
    for (line, width) in [("ab cdefghijk你", 10), ("x abcdefgh日本語", 9)] {
        for row in wrap_ansi_line(line, width) {
            assert!(str_width(&row) <= width, "{row:?} in {width} from {line:?}");
        }
    }
}

#[test]
fn marks_are_one_cell_and_a_flag_is_two() {
    for c in ['✓', '✗', '✔', '→', '☐', '❯'] {
        assert_eq!(char_width(c), 1, "{c}");
    }
    for c in ['✅', '❌', '⚡', '⭐', '🎉', '你'] {
        assert_eq!(char_width(c), 2, "{c}");
    }
    assert_eq!(str_width("🇯🇵"), 2);
}

#[test]
fn a_tab_in_the_transcript_moves_to_the_next_stop() {
    assert_eq!(wrap_ansi_line("a\tb", 40), vec!["a       b"]);
    assert_eq!(wrap_ansi_line("\tb", 40), vec!["        b"]);
    assert_eq!(wrap_ansi_line("12345678\tb", 40), vec!["12345678        b"]);
    for row in wrap_ansi_line("ab\tcd\tef\tgh", 10) {
        assert!(!row.contains('\t') && str_width(&row) <= 10, "{row:?}");
    }
}

#[test]
fn joiners_are_kept_between_emoji_and_between_shaped_letters_only() {
    let family = "👨\u{200D}👩\u{200D}👧";
    assert_eq!(sanitize_terminal(family), family);
    let persian = "می\u{200C}خواهم";
    assert_eq!(sanitize_terminal(persian), persian);
    let hindi = "क\u{094D}\u{200D}ष";
    assert_eq!(sanitize_terminal(hindi), hindi);
    // Inside an ASCII name, at an edge, or beside punctuation: still marked.
    assert_eq!(sanitize_terminal("ad\u{200D}min"), "ad<U+200D>min");
    assert_eq!(sanitize_terminal("ad\u{200C}min"), "ad<U+200C>min");
    assert_eq!(sanitize_terminal("\u{200D}👧"), "<U+200D>👧");
    assert_eq!(sanitize_terminal("👧\u{200D}"), "👧<U+200D>");
    assert_eq!(sanitize_terminal("👧\u{200D}a"), "👧<U+200D>a");
    assert_eq!(sanitize_terminal("👧\u{200B}👧"), "👧<U+200B>👧");
}

// ── fenced code ──────────────────────────────────────────────────────────────
#[test]
fn a_very_long_code_line_is_tokenised_in_linear_time() {
    // 200 KB of short tokens: quadratic scanning took tens of seconds.
    let line = "ab ".repeat(70_000);
    let t = std::time::Instant::now();
    let rows = paint_code_rows("rust", &line, 80, &mut crate::highlight::State::default());
    assert!(rows.len() > 1000);
    assert!(
        t.elapsed() < std::time::Duration::from_secs(5),
        "{:?}",
        t.elapsed()
    );
}

#[test]
fn a_wrapped_comment_or_string_keeps_its_colour_on_every_row() {
    let line = "let x = 1; // let this fn be a struct for the while of a match loop";
    let whole = strip_ansi(&crate::highlight::highlight_line(
        crate::highlight::lang_for("rust").unwrap(),
        line,
        &mut crate::highlight::State::default(),
    ));
    assert_eq!(whole, line);
    let rows = paint_code_rows("rust", line, 34, &mut crate::highlight::State::default());
    assert!(rows.len() >= 3, "{rows:?}");
    // No row after the first paints a keyword: it is all comment.
    let sgr_before = |row: &str, word: &str| {
        let at = row.find(word).unwrap();
        let start = row[..at].rfind("\x1b[").unwrap();
        row[start..at].to_string()
    };
    let keyword = sgr_before(&rows[0], "let");
    let first = rows.iter().position(|r| r.contains("//")).unwrap();
    let comment = sgr_before(&rows[first], "//");
    assert_ne!(keyword, comment);
    assert!(rows.len() > first + 1, "{rows:?}");
    for row in &rows[first + 1..] {
        let body = row.split('│').nth(1).unwrap();
        assert!(!body.contains(&keyword), "{row:?}");
        assert!(body.contains(&comment), "{row:?}");
    }
    // The text itself is all there, in order.
    let text: String = rows
        .iter()
        .map(|r| {
            strip_ansi(r)
                .replace('│', "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(text, line);
}

#[test]
fn a_tab_in_code_keeps_the_frame_square() {
    let rows = paint_code_rows("", "\tif x {\ty }", 40, &mut Default::default());
    for row in &rows {
        assert!(!row.contains('\t'));
        assert_eq!(str_width(&strip_ansi(row)), 40, "{row:?}");
    }
}

// ── streaming cost ───────────────────────────────────────────────────────────
#[test]
fn a_long_streamed_list_costs_its_length_not_its_square() {
    let cost = |items: usize| {
        let text: String = (0..items)
            .map(|i| format!("- item number {i} with a few words\n"))
            .collect();
        let mut r = StreamRenderer::with_local(80);
        let t = std::time::Instant::now();
        for chunk in text.as_bytes().chunks(7) {
            r.push(std::str::from_utf8(chunk).unwrap());
        }
        r.flush();
        t.elapsed().as_secs_f64()
    };
    let small = cost(150).max(0.001);
    let large = cost(1_200);
    eprintln!("stream cost: 150 items {small:.3}s, 1200 items {large:.3}s");
    // Eight times the text: linear is 8x, quadratic 64x.
    assert!(large < small * 24.0, "{small:.3}s -> {large:.3}s");
}

// ── resize ───────────────────────────────────────────────────────────────────
#[test]
fn a_code_box_is_drawn_again_when_the_window_changes_width() {
    let code = vec![
        "fn main() {".to_string(),
        "    println!(\"a fairly long line of code that needs the room it has\"); // and a note"
            .to_string(),
        "}".to_string(),
    ];
    for (from, to) in [(80usize, 40usize), (40, 100), (80, 79)] {
        let mut t = screen::TranscriptState::new();
        t.text.ensure_width(from);
        t.push_lines(&paint_fenced("rust", &code, from).join("\n"));
        t.text.ensure_width(to);
        let rows: Vec<String> = t
            .text
            .wrapped
            .iter()
            .flatten()
            .map(|r| strip_ansi(r))
            .collect();
        for row in &rows {
            // Every row is a whole frame row of the new width: no stray
            // corner or bar on a row of its own.
            assert_eq!(str_width(row), to, "{from}->{to}: {row:?}");
            assert!(
                row.starts_with("  ╭") || row.starts_with("  │ ") || row.starts_with("  ╰"),
                "{row:?}"
            );
            assert!(
                row.ends_with('╮') || row.ends_with(" │") || row.ends_with('╯'),
                "{row:?}"
            );
        }
        assert!(rows[0].starts_with("  ╭─ rust "), "{:?}", rows[0]);
        let text: String = rows
            .iter()
            .filter(|r| r.starts_with("  │ "))
            .map(|r| {
                r.trim_start_matches("  │ ")
                    .trim_end_matches('│')
                    .trim()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            text.contains("fn main() {") && text.contains("// and a note"),
            "{text}"
        );
    }
}

#[test]
fn line_mode_output_is_cut_between_words() {
    let text = "  Remote sends prompts and relevant files to a service that may charge you for its commands.";
    let out = wrap_for_terminal(text, 40);
    for row in out.split('\n') {
        assert!(str_width(row) <= 40, "{row:?}");
        assert!(row.starts_with("  "), "the indent is kept: {row:?}");
    }
    let rejoined = out.split('\n').map(str::trim).collect::<Vec<_>>().join(" ");
    assert_eq!(rejoined, text.trim(), "no word is cut");
    // What fits is not copied, and a link or image line is left to the terminal.
    assert!(matches!(
        wrap_for_terminal("short", 40),
        std::borrow::Cow::Borrowed(_)
    ));
    let link = format!(
        "\x1b]8;;https://example.com/{}\x1b\\x\x1b]8;;\x1b\\",
        "a".repeat(60)
    );
    assert_eq!(wrap_for_terminal(&link, 40), link);
}

// The screen is one per process: the thinking-block tests take turns and
// start from an empty transcript.
fn thinking_fixture() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    super::screen::with(|s| {
        s.transcript.invalidate_stream_line();
        s.transcript.text.clear();
        s.thinking.reset();
    });
    turn
}

fn transcript_plain() -> Vec<String> {
    super::screen::with(|s| {
        s.transcript
            .text
            .lines
            .iter()
            .map(|l| super::strip_ansi(l))
            .collect()
    })
}

// Open while the model reasons, one line once the step moves on, and Alt+t
// opens every block or folds them again.
#[test]
fn a_thinking_block_is_open_while_live_and_folds_when_the_step_ends() {
    use super::thinking_block::{push_thinking_block_line, LineKind};
    use crate::tui::{close_thinking_step, toggle_thinking_collapse};
    let _turn = thinking_fixture();
    let shown = || {
        super::screen::with(|s| {
            let collapsed = s.thinking.collapsed.clone();
            let kinds: Vec<LineKind> = s.transcript.text.kinds.iter().copied().collect();
            let visible = move |i: usize| super::thinking_block::line_visible(kinds[i], &collapsed);
            s.transcript.text.rows_range(0, 20, &visible).len()
        })
    };

    // The request's own "· thinking" line becomes the header.
    super::screen::with(|s| s.transcript.text.push(dim("  · thinking")));
    push_thinking_block_line("Now update the wind label");
    push_thinking_block_line("The user wants me to show the diff");
    let plain = transcript_plain();
    assert_eq!(plain.len(), 3, "{plain:?}");
    assert!(
        plain[0].contains('☷') && plain[0].contains('▾'),
        "{plain:?}"
    );
    assert!(plain[1].contains("Now update the wind label"), "{plain:?}");
    assert_eq!(shown(), 3);

    close_thinking_step();
    let plain = transcript_plain();
    assert!(plain[0].contains("▸ thought, 2 lines"), "{plain:?}");
    assert_eq!(shown(), 1);

    // A second block; Alt+t opens both, and again folds both.
    push_thinking_block_line("one more");
    close_thinking_step();
    assert_eq!(shown(), 2);
    assert!(toggle_thinking_collapse());
    assert_eq!(shown(), 5);
    // Opened by hand, a new block stays open when its step ends.
    push_thinking_block_line("a third");
    close_thinking_step();
    assert_eq!(shown(), 7);
    assert!(toggle_thinking_collapse());
    assert_eq!(shown(), 3);
}

#[test]
fn thinking_push_strips_the_work_label() {
    let _turn = thinking_fixture();
    super::thinking_block::push_thinking_block_line(super::thinking_block::strip_work_label(
        "WORK Now update the wind label",
    ));
    let plain = transcript_plain();
    assert!(!plain.iter().any(|l| l.contains("WORK ")), "{plain:?}");
}

// Lines leave the front of the transcript at the line cap. The toggle must
// find its header where it is now, and leave every other line alone.
#[test]
fn thinking_toggle_survives_lines_dropped_from_the_front() {
    use super::thinking_block::push_thinking_block_line;
    use crate::tui::{close_thinking_step, toggle_thinking_collapse};
    let _turn = thinking_fixture();

    super::screen::with(|s| s.transcript.text.push("old output".to_string()));
    push_thinking_block_line("a thought");
    close_thinking_step();
    super::screen::with(|s| {
        s.transcript.text.push("KEEP ME".to_string());
        s.transcript.text.drain_front(1);
    });
    assert!(toggle_thinking_collapse());
    let plain = transcript_plain();
    assert_eq!(plain.len(), 3, "{plain:?}");
    assert!(plain[0].contains('▾'), "{plain:?}");
    assert_eq!(plain[2], "KEEP ME");

    // The header itself gone: nothing to toggle, nothing overwritten.
    super::screen::with(|s| s.transcript.text.drain_front(2));
    assert!(!toggle_thinking_collapse());
    assert_eq!(transcript_plain(), ["KEEP ME"]);
}

#[test]
fn thinking_lines_respect_the_line_cap() {
    let _turn = thinking_fixture();
    super::screen::with(|s| {
        for _ in 0..super::screen::MAX_LINES {
            s.transcript.text.push("output".to_string());
        }
    });
    for i in 0..5 {
        super::thinking_block::push_thinking_block_line(&format!("thought {i}"));
    }
    let n = super::screen::with(|s| s.transcript.text.len());
    assert!(n <= super::screen::MAX_LINES, "{n}");
}

// Outside the full-screen view there is no transcript to fold: the line is
// printed (here, captured) like any other streamed line.
#[test]
fn thinking_in_line_mode_is_printed_not_folded() {
    let _turn = thinking_fixture();
    capture_start();
    crate::tui::push_thinking_line("WORK check the parser");
    let got = capture_take();
    assert_eq!(got.len(), 1, "{got:?}");
    let line = super::strip_ansi(&got[0]);
    assert!(
        line.contains("check the parser") && !line.contains("WORK"),
        "{line}"
    );
    assert!(transcript_plain().is_empty());
}

// The browser is drawn in raw mode: every row is its own string (written
// with a carriage return), clipped by columns with its colour intact.
#[test]
fn browser_rows_are_one_per_item_and_clipped_by_columns() {
    let items = vec![
        (
            "/alpha".to_string(),
            "first line of alpha\nmore".to_string(),
        ),
        ("/beta".to_string(), "x".repeat(200)),
    ];
    let rows = super::browser_rows("skills", &items, 1, false, 40, 20);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert!(rows.iter().all(|r| !r.contains('\n')), "{rows:?}");
    let plain: Vec<String> = rows.iter().map(|r| strip_ansi(r)).collect();
    assert!(
        plain[3].contains("/alpha  first line of alpha"),
        "{plain:?}"
    );
    assert!(plain[4].starts_with("› /beta"), "{plain:?}");
    assert!(plain.iter().all(|r| str_width(r) <= 39), "{plain:?}");
    let detail = super::browser_rows("skills", &items, 0, true, 40, 20);
    let plain: Vec<String> = detail.iter().map(|r| strip_ansi(r)).collect();
    assert_eq!(&plain[3..], ["  /alpha", "  first line of alpha", "  more"]);
}

// A call's header is rewritten where it stands, and an answered prompt's
// lines stop being shown, both found by kind after lines leave the front.
#[test]
fn a_marked_line_is_rewritten_and_a_fenced_run_is_taken_back() {
    use super::marks::{amend_in, fence_in, mark_in, retract_in};
    use super::thinking_block::{line_visible, LineKind};
    let _turn = thinking_fixture();
    let shown = || {
        super::screen::with(|s| {
            let none = std::collections::HashSet::new();
            let t = &s.transcript.text;
            t.lines
                .iter()
                .zip(t.kinds.iter())
                .filter(|(_, k)| line_visible(**k, &none))
                .map(|(l, _)| strip_ansi(l))
                .collect::<Vec<_>>()
        })
    };
    super::screen::with(|s| s.transcript.text.push("before".into()));
    let head = super::screen::with(|s| mark_in(s, "  RD read a.rs"));
    let asked = super::screen::with(fence_in);
    super::screen::with(|s| {
        s.transcript.text.push("  Y yes   N no".into());
        s.transcript.text.push("  ASK y".into());
    });
    assert_eq!(shown().len(), 4);
    // The oldest line leaves the front: both are still found.
    super::screen::with(|s| s.transcript.text.drain_front(1));
    assert!(super::screen::with(|s| retract_in(s, asked)));
    assert_eq!(shown(), ["  RD read a.rs"]);
    assert!(super::screen::with(|s| amend_in(
        s,
        head,
        "  RD read a.rs  · 8 lines"
    )));
    assert_eq!(shown(), ["  RD read a.rs  · 8 lines"]);
    // Once only, and a later line is shown as usual.
    assert!(!super::screen::with(|s| amend_in(s, head, "again")));
    assert!(!super::screen::with(|s| retract_in(s, asked)));
    super::screen::with(|s| s.transcript.text.push("after".into()));
    assert_eq!(shown().len(), 2);
    assert!(super::screen::with(|s| s
        .transcript
        .text
        .kinds
        .iter()
        .all(|k| matches!(k, LineKind::Normal | LineKind::Gone))));
}

#[test]
fn the_footer_names_the_permission_mode_in_words() {
    assert_eq!(super::permission_words("ask"), "asks first");
    assert_eq!(super::permission_words("accept-edits"), "edits allowed");
    assert_eq!(super::permission_words("readonly"), "read-only");
    assert_eq!(super::permission_words("auto"), "auto-approve");
}

// A long command's earlier lines sit behind one line; Alt+o opens every
// such run and folds them again.
#[test]
fn earlier_command_output_folds_behind_one_line_and_opens() {
    use super::marks::{fold_in, toggle_out_in};
    use super::thinking_block::line_visible;
    let _turn = thinking_fixture();
    let shown = || {
        super::screen::with(|s| {
            let t = &s.transcript.text;
            t.lines
                .iter()
                .zip(t.kinds.iter())
                .filter(|(_, k)| line_visible(**k, &s.thinking.collapsed))
                .map(|(l, _)| strip_ansi(l))
                .collect::<Vec<_>>()
        })
    };
    super::screen::with(|s| s.thinking.out_open = false);
    assert!(!super::screen::with(toggle_out_in), "nothing to open yet");
    let earlier: Vec<String> = (1..=30).map(|i| format!("    line {i}")).collect();
    super::screen::with(|s| {
        fold_in(s, &earlier);
        s.transcript.text.push("    last line".into());
    });
    assert_eq!(shown(), ["    ▸ 30 earlier lines · Alt+o", "    last line"]);
    assert!(super::screen::with(toggle_out_in));
    let open = shown();
    assert_eq!(open.len(), 32, "{open:?}");
    assert_eq!(open[0], "    ▾ 30 earlier lines");
    assert_eq!(open[30], "    line 30");
    // Opened by hand, the next run arrives open; folding folds both.
    super::screen::with(|s| {
        fold_in(s, &earlier[..1]);
    });
    assert_eq!(shown().len(), 34);
    assert!(super::screen::with(toggle_out_in));
    assert_eq!(shown().len(), 3);
    super::screen::with(|s| s.thinking.out_open = false);
}
