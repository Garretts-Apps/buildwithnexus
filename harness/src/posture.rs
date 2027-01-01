//! The posture check: before a session's first model request, what the
//! session can reach and what this machine's network does, for the user to
//! accept or stop on.
//!
//! Two parts:
//! - the session's own reach: the permission mode, the sandbox and what it
//!   confines (writes, credential files, the network of commands), MCP
//!   servers, project settings;
//! - probes from bwn itself (which hooks, MCP servers and unsandboxed
//!   commands share): the model endpoint, name resolution, the cloud
//!   metadata address, and the ports listening on this machine. Each is
//!   open, blocked, not responding, or undetermined. Nothing is sent to a
//!   host the session would not contact anyway.
//!
//! The answer belongs to the session: `continue` or `resume` of a session
//! that accepted this same posture is not asked again, a changed posture
//! is, and every new session is. Headless, `--accept-posture` (or
//! BWN_ACCEPT_POSTURE=1) is the answer; without it the run stops before any
//! model request and says how to accept.

use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// As it should be.
    Good,
    /// Worth a look before going on.
    Warn,
    /// Could not be told from here.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub section: &'static str,
    pub item: String,
    pub value: String,
    pub level: Level,
    /// The part of the row that decides whether the posture changed (the
    /// value may carry details that vary between runs).
    pub key: String,
}

fn row(section: &'static str, item: &str, value: String, level: Level, key: &str) -> Row {
    Row {
        section,
        item: item.to_string(),
        value,
        level,
        key: key.to_string(),
    }
}

static ACCEPT_FLAG: AtomicBool = AtomicBool::new(false);
static ACCEPTED: Mutex<Option<Accepted>> = Mutex::new(None);

/// What a session accepted: its id, the inputs to its posture as they were
/// then (cheap to compare on every request), and the fingerprint of the
/// session rows they produced.
struct Accepted {
    sid: String,
    state: PolicyState,
    session_fp: String,
    /// The session rows as accepted, to show only what changed later.
    rows: Vec<Row>,
}

// Setup's connection check: one request to the provider, with no session yet.
static SETUP: AtomicBool = AtomicBool::new(false);
static SETUP_BACK: AtomicBool = AtomicBool::new(false);

/// Setup is asking (or has stopped asking): its check shows only what one
/// request to the provider touches, and saves nothing under an empty id.
pub fn set_setup(on: bool) {
    SETUP.store(on, Ordering::Relaxed);
}

static NO_ONE_HIT: AtomicBool = AtomicBool::new(false);
static PROBE: AtomicBool = AtomicBool::new(false);

/// Whether a check stopped because nobody could answer it. An interactive
/// start with no terminal ends on it, with exit code 3.
pub fn stopped_with_no_one() -> bool {
    NO_ONE_HIT.load(Ordering::Relaxed)
}

/// `doctor`'s one-token provider probe: the person asked for that request by
/// running doctor, and no session exists to accept a posture for.
pub fn set_probe(on: bool) {
    PROBE.store(on, Ordering::Relaxed);
}

/// Whether the person answered `b` at setup's check; reading it clears it.
pub fn take_setup_back() -> bool {
    SETUP_BACK.swap(false, Ordering::Relaxed)
}

/// The settings and switches the session rows are built from. Comparing
/// these is cheap; only when they differ are the rows built again, and only
/// when the rows differ is the person asked again (roadmap 1.5; M11).
#[derive(Clone, PartialEq, Debug)]
struct PolicyState {
    sandbox: &'static str,
    network: bool,
    egress_check: bool,
    exposed: Vec<PathBuf>,
    permission: &'static str,
    added: Vec<PathBuf>,
    settings_reads: usize,
    unconfined_allowed: bool,
}

fn policy_state(perm: crate::agent::Permission) -> PolicyState {
    PolicyState {
        sandbox: crate::sandbox::mode().as_str(),
        network: crate::sandbox::network(),
        egress_check: crate::sandbox::egress_check(),
        exposed: crate::sandbox::exposed(),
        permission: crate::agent::permission_name(perm),
        added: crate::workdirs::list(),
        settings_reads: crate::config::settings_file_reads(),
        unconfined_allowed: crate::sandbox::unconfined_allowed(),
    }
}

/// A person just allowed unconfined commands for this session (D1): that
/// answer is also their acceptance of the posture it changes, so the next
/// request doesn't ask again for the same change.
pub fn note_unconfined_allowed(perm: crate::agent::Permission, cwd: &Path) {
    let mut acc = ACCEPTED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(a) = acc.as_mut() {
        a.state = policy_state(perm);
        a.rows = session_rows(perm, cwd);
        a.session_fp = session_fingerprint(&a.rows);
    }
}

fn session_fingerprint(rows: &[Row]) -> String {
    let session: Vec<Row> = rows
        .iter()
        .filter(|r| r.section == "session")
        .cloned()
        .collect();
    fingerprint(&session)
}

/// `--accept-posture`: the headless answer.
pub fn accept_by_flag() {
    ACCEPT_FLAG.store(true, Ordering::Relaxed);
}

/// Whether someone has answered the check in this process: a session
/// accepted it, or the flag did. A background run this session starts is
/// covered by that answer, since its policy can only narrow the session's.
pub fn answered() -> bool {
    accepted_by_flag() || ACCEPTED.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

fn accepted_by_flag() -> bool {
    ACCEPT_FLAG.load(Ordering::Relaxed)
        || std::env::var("BWN_ACCEPT_POSTURE").is_ok_and(|v| !v.is_empty() && v != "0")
}

// ── what the session can reach ────────────────────────────────────────────

fn tilde(p: &Path) -> String {
    match crate::config::user_home() {
        Some(h) if p.starts_with(&h) => format!("~/{}", p.strip_prefix(&h).unwrap().display()),
        _ => p.display().to_string(),
    }
}

fn session_rows(perm: crate::agent::Permission, cwd: &Path) -> Vec<Row> {
    use crate::agent::Permission as P;
    use crate::sandbox::{Decision, Mode, Net};
    let mut v = Vec::new();
    let mode = crate::agent::permission_name(perm);
    let (desc, level) = match perm {
        P::Auto => (
            "runs commands, edits and fetches without asking; after reading web or MCP content asks again, and after reading any text asks before fetches and CI or hook edits",
            Level::Warn,
        ),
        P::AcceptEdits => ("edits files without asking; asks before commands and fetches", Level::Good),
        P::Ask => ("asks before commands, edits and fetches", Level::Good),
        P::ReadOnly => ("reads only; changes are refused", Level::Good),
    };
    v.push(row(
        "session",
        "mode",
        format!("{mode}: {desc}"),
        level,
        mode,
    ));

    let smode = crate::sandbox::mode();
    let decision = crate::sandbox::decide(smode, crate::sandbox::backend());
    let backend = match decision {
        Decision::Sandboxed(b) => Some(b),
        _ => None,
    };
    let (sb, sl) = match (smode, backend) {
        (Mode::Off, _) => (
            "off (your setting): commands run unsandboxed, and the check that keeps them from credential files reads the command's text only, so it can be worked around".to_string(),
            Level::Warn,
        ),
        (_, Some(b)) => (b.label().to_string(), Level::Good),
        // require refuses commands when no backend works (roadmap 1.6).
        (Mode::Require, None) => (
            format!(
                "none usable ({}): commands are refused (sandbox mode require)",
                crate::sandbox::backend_error().unwrap_or("no backend")
            ),
            Level::Warn,
        ),
        (_, None) if crate::sandbox::unconfined_allowed() => (
            format!(
                "none usable ({}): commands run unconfined, as you allowed for this session",
                crate::sandbox::backend_error().unwrap_or("no backend")
            ),
            Level::Warn,
        ),
        (_, None) => (
            format!(
                "none usable ({}): commands are refused until you allow them to run unconfined for this session",
                crate::sandbox::backend_error().unwrap_or("no backend")
            ),
            Level::Warn,
        ),
    };
    let skey = match backend {
        Some(b) => b.label(),
        None if smode == Mode::Auto && crate::sandbox::unconfined_allowed() => {
            "auto-unconfined-allowed"
        }
        None => smode.as_str(),
    };
    v.push(row("session", "sandbox", sb, sl, skey));

    if let Some(backend) = backend {
        // Keys carry what the row allows, so a change to it changes the
        // fingerprint (roadmap 1.5; analysis M11).
        let added: Vec<String> = crate::workdirs::list().iter().map(|p| tilde(p)).collect();
        let where_ = if added.is_empty() {
            "only the workspace and temp folders".to_string()
        } else {
            format!("only the workspace, temp folders and {}", added.join(", "))
        };
        // Landlock can't keep .git and .buildwithnexus read-only inside the
        // workspace; say so, and auto mode asks (roadmap 1.8; M1).
        if crate::sandbox::protects_policy_files() {
            // Nested repositories' .git are kept read-only only as far as
            // the scan reaches (roadmap 2.2).
            let extra = crate::workdirs::list();
            let roots: Vec<&Path> = std::iter::once(cwd)
                .chain(extra.iter().map(PathBuf::as_path))
                .collect();
            if crate::sandbox::nested_git_complete(&roots) {
                v.push(row(
                    "session",
                    "writes",
                    where_,
                    Level::Good,
                    &format!("confined:{}", added.join(",")),
                ));
            } else {
                v.push(row(
                    "session",
                    "writes",
                    format!("{where_}; this workspace has more folders or nested repositories than bwn checks, so a nested repository's .git past them stays writable"),
                    Level::Warn,
                    &format!("confined-nested-unbounded:{}", added.join(",")),
                ));
            }
        } else {
            // Landlock below ABI 3 (kernel 6.2) can't confine truncate(2)
            // by path, so seccomp refuses it everywhere (roadmap 2.2; M2).
            #[cfg(target_os = "linux")]
            let truncate_gap = matches!(backend, crate::sandbox::Backend::Landlock)
                && !crate::landlock::confines_truncate();
            #[cfg(not(target_os = "linux"))]
            let truncate_gap = false;
            let also = if truncate_gap {
                "; on this kernel (Landlock below ABI 3) commands can't truncate a file by path, even inside"
            } else {
                ""
            };
            v.push(row(
                "session",
                "writes",
                format!("{where_}, including .git and .buildwithnexus on this backend (a planted hook or setting runs later outside the sandbox; auto mode asks before commands){also}"),
                Level::Warn,
                &format!("confined-policy-writable{}:{}", if truncate_gap { "-truncate" } else { "" }, added.join(",")),
            ));
        }
        let hidden = crate::sandbox::hidden_paths(&[cwd]);
        let (cv, cl, ck) = if crate::sandbox::hides_reads(cwd) {
            let names: Vec<String> = hidden.iter().map(|p| tilde(p)).collect();
            // Under Landlock, listing the folder is refused but `stat` of a
            // guessed name still confirms it, and a file's metadata stays
            // writable (roadmap 2.2); bubblewrap and Seatbelt hide fully.
            let partial = matches!(backend, crate::sandbox::Backend::Landlock);
            let shown = if names.is_empty() {
                "none found to hide".to_string()
            } else if partial {
                format!(
                    "contents hidden from commands: {} (a guessed name can still be confirmed with `stat`, and the file's metadata is writable — roadmap 2.2)",
                    names.join(", ")
                )
            } else if hidden.iter().any(|p| !p.is_dir()) {
                // A file is covered by an empty one: its contents are hidden,
                // not whether it exists (M-1).
                format!(
                    "hidden from commands: {} (for a file, its contents; whether it exists still shows)",
                    names.join(", ")
                )
            } else {
                format!("hidden from commands: {}", names.join(", "))
            };
            let level = if partial { Level::Warn } else { Level::Good };
            (shown, level, format!("hidden:{}", names.join(",")))
        } else if crate::config::user_home().is_none() {
            (
                "not hidden: no home folder (HOME) to find them in".into(),
                Level::Warn,
                "readable-no-home".to_string(),
            )
        } else {
            (
                "readable by commands (the workspace holds a credential store or sits inside one, which this sandbox cannot carve out; auto mode asks before commands)".into(),
                Level::Warn,
                "readable".to_string(),
            )
        };
        v.push(row("session", "credential files", cv, cl, &ck));
        let net = crate::sandbox::net_for(backend);
        let mut allowed = crate::egress::Rules::load(cwd).allow;
        allowed.sort();
        let allow = allowed.len();
        let checked = format!("checked:{}", allowed.join(","));
        let private = format!("private:{}", allowed.join(","));
        let landlock_alone = matches!(backend, crate::sandbox::Backend::Landlock);
        let (nv, nl, nk) = match net {
            Net::Off if !crate::sandbox::network() => {
                ("none (sandbox_network: false)".to_string(), Level::Good, "off")
            }
            Net::Off if landlock_alone && !crate::sandbox::landlock_network_allowed() => (
                "none: on Landlock alone commands are held to the checker by port, not address, so the network is off; type /sandbox network (or pass --sandbox-network) to allow it for this session, or install bubblewrap".to_string(),
                Level::Good,
                "off-landlock",
            ),
            Net::Off if matches!(backend, crate::sandbox::Backend::Userns) => (
                format!(
                    "none: the session's private network namespace could not be made ({}); set sandbox_egress_check: false to let commands connect anywhere",
                    session_net_error()
                ),
                Level::Unknown,
                "off-netns",
            ),
            Net::Off => (
                "none: this machine cannot hold commands to the checker (Landlock ABI 4 needed); set sandbox_egress_check: false to let them connect anywhere".to_string(),
                Level::Unknown,
                "off-unsupported",
            ),
            Net::Proxy(_) => (
                format!(
                    "only through the checker: {} package and source hosts, hosts you name, {allow} in network.allow; this machine's own servers on any port. A server a command starts listens on this machine's network, where other machines may reach it",
                    crate::egress::KNOWN_HOSTS.len()
                ),
                Level::Good,
                checked.as_str(),
            ),
            Net::Private(_) => (
                format!(
                    "only through the checker, from a private network namespace: {} package and source hosts, hosts you name, {allow} in network.allow; servers commands start reach each other, this machine's own services don't",
                    crate::egress::KNOWN_HOSTS.len()
                ),
                Level::Good,
                private.as_str(),
            ),
            Net::Open => (
                "any host (sandbox_egress_check: false)".to_string(),
                Level::Warn,
                "open",
            ),
        };
        v.push(row("session", "command network", nv, nl, nk));
    } else {
        v.push(if smode == Mode::Require {
            row(
                "session",
                "commands",
                "refused: sandbox mode is require and no backend works".into(),
                Level::Good,
                "refused",
            )
        } else if smode == Mode::Auto && !crate::sandbox::unconfined_allowed() {
            // D1: refused until a person allows them for this session.
            row(
                "session",
                "commands",
                "refused until you allow them to run unconfined for this session (bwn asks at the first one)".into(),
                Level::Good,
                "refused-until-allowed",
            )
        } else {
            row(
            "session",
            "commands",
            if smode != Mode::Off {
                "can write and read anywhere you can and reach any host, so each one asks, in every mode (restricted mode: no saved approval or allow rule skips it)".into()
            } else {
                "can write and read anywhere you can, and reach any host".into()
            },
            Level::Warn,
            if smode != Mode::Off { "restricted" } else { "unconfined" },
        )
        });
    }

    let settings = crate::config::load_settings();
    // Servers that are switched on (`"enabled": false` ones never start).
    let mcp: Vec<(String, bool)> = settings
        .as_ref()
        .map(|s| {
            s.mcp_servers
                .iter()
                .filter(|(_, v)| v.get("enabled").and_then(|e| e.as_bool()) != Some(false))
                .map(|(k, v)| {
                    // An http server is a connection, not a process here.
                    let stdio = v.get("url").is_none();
                    let outside =
                        stdio && v.get("sandbox").and_then(|b| b.as_bool()) == Some(false);
                    (k.clone(), outside)
                })
                .collect()
        })
        .unwrap_or_default();
    // Stdio servers and hooks start inside the sandbox (roadmap 2.4); with
    // it off, or with no backend, they run as commands would.
    let confining = crate::sandbox::would_confine();
    // No backend under auto, and no one has allowed unconfined running yet
    // (D1): extensions wait for that answer, as commands do.
    let waiting = crate::sandbox::needs_exception();
    let names: Vec<String> = mcp.iter().map(|(n, _)| n.clone()).collect();
    let outside: Vec<String> = mcp
        .iter()
        .filter(|(_, o)| *o)
        .map(|(n, _)| n.clone())
        .collect();
    v.push(if mcp.is_empty() {
        row("session", "MCP servers", "none".into(), Level::Good, "none")
    } else if waiting {
        row(
            "session",
            "MCP servers",
            format!(
                "{} (stdio servers are refused until you allow commands, hooks and servers to run unconfined for this session)",
                names.join(", ")
            ),
            Level::Warn,
            &format!("waiting:{}", names.join(",")),
        )
    } else if !confining {
        row(
            "session",
            "MCP servers",
            format!(
                "{} (outside any sandbox: none confines commands here)",
                names.join(", ")
            ),
            Level::Warn,
            &format!("unconfined:{}", names.join(",")),
        )
    } else if outside.is_empty() {
        row(
            "session",
            "MCP servers",
            format!(
                "{} (stdio servers run inside the sandbox)",
                names.join(", ")
            ),
            Level::Good,
            &format!("confined:{}", names.join(",")),
        )
    } else {
        row(
            "session",
            "MCP servers",
            format!(
                "{} (inside the sandbox, except {}, whose \"sandbox\": false runs it outside)",
                names.join(", "),
                outside.join(", ")
            ),
            Level::Warn,
            &format!("confined:{};outside:{}", names.join(","), outside.join(",")),
        )
    });
    let (hook_count, hooks_outside) = crate::hooks::sandbox_summary();
    if hook_count > 0 {
        v.push(if waiting {
            row(
                "session",
                "hooks",
                format!("{hook_count} (refused until you allow commands, hooks and servers to run unconfined for this session)"),
                Level::Warn,
                "waiting",
            )
        } else if !confining {
            row(
                "session",
                "hooks",
                format!("{hook_count} (outside any sandbox: none confines commands here)"),
                Level::Warn,
                "unconfined",
            )
        } else if hooks_outside.is_empty() {
            row(
                "session",
                "hooks",
                format!("{hook_count}, all inside the sandbox"),
                Level::Good,
                "confined",
            )
        } else {
            row(
                "session",
                "hooks",
                format!(
                    "{hook_count}; outside the sandbox: {} (\"sandbox\": false, or a script in bwn's own folder, which the sandbox hides)",
                    hooks_outside.join("; ")
                ),
                Level::Warn,
                &format!("outside:{}", hooks_outside.join(";")),
            )
        });
    }
    // The verifier's rules folder is the user's to edit; one changed by
    // something else would quietly turn checks off. Its digest is in the row
    // key, so a change asks again; accepting seals it (roadmap 2.5, I3).
    let rules_dir = crate::config::home().join("rules");
    let rules = crate::seal::rules_bytes(&rules_dir);
    if !rules.is_empty() {
        let digest: String = ring::digest::digest(&ring::digest::SHA256, &rules)
            .as_ref()
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        v.push(match crate::seal::check("rules", &rules) {
            crate::seal::Verdict::Rewritten => row(
                "session",
                "verifier rules",
                format!(
                    "~/.buildwithnexus/rules changed since you last accepted this check ({digest}); accepting keeps the change"
                ),
                Level::Warn,
                &format!("rules-changed:{digest}"),
            ),
            _ => row(
                "session",
                "verifier rules",
                format!("~/.buildwithnexus/rules, as you last accepted it ({digest})"),
                Level::Good,
                &format!("rules:{digest}"),
            ),
        });
    }
    // Where the decision log's head is kept outside the log (roadmap 2.5).
    v.push(match crate::audit::keyring() {
        Some(k) => row(
            "session",
            "decision log",
            format!(
                "~/.buildwithnexus/audit; its head in {} and in a trailer on each commit bwn makes",
                k.label()
            ),
            Level::Good,
            "anchored",
        ),
        None => row(
            "session",
            "decision log",
            "~/.buildwithnexus/audit; no keyring here, so its head is only in a trailer on each commit bwn makes".into(),
            Level::Warn,
            "trailers-only",
        ),
    });
    let untrusted = crate::config::untrusted_project_files(cwd);
    let project = cwd.join(".buildwithnexus");
    v.push(if !untrusted.is_empty() {
        row(
            "session",
            "project settings",
            "present but not trusted: their hooks, servers and allow rules are ignored".into(),
            Level::Good,
            "untrusted",
        )
    // An empty folder (bwn makes one for its own notes) holds no settings.
    } else if std::fs::read_dir(&project).is_ok_and(|mut d| d.next().is_some()) {
        row(
            "session",
            "project settings",
            "trusted: their hooks and MCP servers run".into(),
            Level::Warn,
            "trusted",
        )
    } else {
        row(
            "session",
            "project settings",
            "none".into(),
            Level::Good,
            "none",
        )
    });
    v
}

// ── what this machine's network does ──────────────────────────────────────

/// What a TCP connect found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Open,
    /// Refused: something answered that the port is closed, or a firewall
    /// rejected it.
    Refused,
    /// Nothing answered in time: dropped by a firewall, or nothing there.
    NoResponse,
    /// The name did not resolve.
    Unresolved,
}

pub fn probe(host: &str, port: u16, wait: Duration) -> Probe {
    let addrs: Vec<SocketAddr> = match (host, port).to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => return Probe::Unresolved,
    };
    let Some(addr) = addrs.first() else {
        return Probe::Unresolved;
    };
    match TcpStream::connect_timeout(addr, wait) {
        Ok(_) => Probe::Open,
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Probe::NoResponse,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Probe::NoResponse,
        Err(_) => Probe::Refused,
    }
}

fn probe_word(p: Probe) -> &'static str {
    match p {
        Probe::Open => "open",
        Probe::Refused => "blocked (refused)",
        Probe::NoResponse => "not responding",
        Probe::Unresolved => "undetermined (the name does not resolve)",
    }
}

/// The ports listening on this machine, from /proc/net/tcp and tcp6, as
/// `address:port` (Linux). None elsewhere.
pub fn listening() -> Option<Vec<String>> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let mut out = Vec::new();
    for (file, v6) in [("/proc/net/tcp", false), ("/proc/net/tcp6", true)] {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        out.extend(text.lines().skip(1).filter_map(|l| parse_listen(l, v6)));
    }
    out.sort();
    out.dedup();
    Some(out)
}

// One /proc/net/tcp line: `sl local_address rem_address st …`, addresses in
// hex, little-endian words; state 0A is LISTEN.
fn parse_listen(line: &str, v6: bool) -> Option<String> {
    let mut f = line.split_whitespace();
    let local = f.nth(1)?;
    let state = f.nth(1)?;
    if state != "0A" {
        return None;
    }
    let (addr, port) = local.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    let ip = if v6 {
        let mut bytes = [0u8; 16];
        for (w, chunk) in addr.as_bytes().chunks(8).enumerate().take(4) {
            let word = u32::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok()?;
            bytes[w * 4..w * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        let ip = std::net::Ipv6Addr::from(bytes);
        match ip.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => format!("[{ip}]"),
        }
    } else {
        let word = u32::from_str_radix(addr, 16).ok()?;
        std::net::Ipv4Addr::from(word.to_le_bytes()).to_string()
    };
    Some(format!("{ip}:{port}"))
}

/// How long a probe waits. Windows retries a refused connection for about
/// two seconds before it reports it, so a shorter wait there would call a
/// closed port "not responding".
pub const PROBE_WAIT: Duration = Duration::from_millis(if cfg!(windows) { 3000 } else { 1500 });

fn network_rows(endpoint: Option<(String, u16)>) -> Vec<Row> {
    let wait = PROBE_WAIT;
    let mut v = Vec::new();
    let upstream = endpoint.as_ref().and_then(|(h, p)| {
        let scheme = if *p == 443 { "https" } else { "http" };
        crate::net::shared().upstream_for(&format!("{scheme}://{h}:{p}/"))
    });
    // The endpoint and the metadata address are probed side by side.
    let ep = endpoint.clone();
    let up = upstream.clone();
    let model = std::thread::spawn(move || {
        let (h, p) = ep?;
        Some(match &up {
            Some((proxy, _)) => {
                let (ph, pp) = proxy.rsplit_once(':')?;
                (
                    format!("{h}:{p} via proxy {proxy}"),
                    probe(ph.trim_matches(['[', ']']), pp.parse().ok()?, wait),
                )
            }
            None => (format!("{h}:{p}"), probe(&h, p, wait)),
        })
    });
    let metadata = std::thread::spawn(move || probe("169.254.169.254", 80, wait));
    if let Ok(Some((label, p))) = model.join() {
        let level = if p == Probe::Open {
            Level::Good
        } else {
            Level::Warn
        };
        v.push(row(
            "network",
            &format!("model endpoint {label}"),
            probe_word(p).into(),
            level,
            probe_word(p),
        ));
    }
    if let Some((h, _)) = &endpoint {
        let resolves = upstream.is_some() || (h.as_str(), 0).to_socket_addrs().is_ok();
        v.push(row(
            "network",
            &format!("name lookup ({h})"),
            if upstream.is_some() {
                "left to the proxy".into()
            } else if resolves {
                "resolves".into()
            } else {
                "fails".into()
            },
            if resolves { Level::Good } else { Level::Warn },
            if resolves { "ok" } else { "fails" },
        ));
    }
    let md = metadata.join().unwrap_or(Probe::NoResponse);
    let (mv, ml) = match md {
        Probe::Open => (
            "open: a process that is not sandboxed (hooks, MCP servers, unsandboxed commands) can ask it for this machine's cloud credentials".to_string(),
            Level::Warn,
        ),
        p => (probe_word(p).to_string(), Level::Good),
    };
    v.push(row(
        "network",
        "cloud metadata 169.254.169.254:80",
        mv,
        ml,
        probe_word(md),
    ));
    match listening() {
        Some(ports) => {
            let exposed: Vec<&String> = ports
                .iter()
                .filter(|a| !a.starts_with("127.") && !a.starts_with("[::1]"))
                .collect();
            let level = if exposed.is_empty() {
                Level::Good
            } else {
                Level::Warn
            };
            let local = ports.len() - exposed.len();
            let local_part = match local {
                0 => String::new(),
                1 => "1 port on this machine only".to_string(),
                n => format!("{n} ports on this machine only"),
            };
            let value = if ports.is_empty() {
                "none".to_string()
            } else if exposed.is_empty() {
                local_part
            } else {
                let mut s = format!(
                    "{} (reachable from other machines)",
                    exposed
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                if local > 0 {
                    s.push_str(&format!("; {local_part}"));
                }
                s
            };
            // Loopback listeners come and go (dev servers); only the ones
            // other machines can reach decide whether the posture changed.
            let key = exposed
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(",");
            v.push(row(
                "network",
                "listening on this machine",
                value,
                level,
                &key,
            ));
        }
        None => v.push(row(
            "network",
            "listening on this machine",
            "undetermined (not read on this system)".into(),
            Level::Unknown,
            "unknown",
        )),
    }
    v
}

fn endpoint_of(base_url: &str) -> Option<(String, u16)> {
    let u = url::Url::parse(base_url).ok()?;
    Some((u.host_str()?.to_string(), u.port_or_known_default()?))
}

/// Every row of the posture, for this session in `cwd`.
pub fn gather(perm: crate::agent::Permission, cwd: &Path, base_url: &str) -> Vec<Row> {
    let mut rows = session_rows(perm, cwd);
    rows.extend(network_rows(endpoint_of(base_url)));
    rows
}

/// What decides whether a later run of this session faces the same posture.
pub fn fingerprint(rows: &[Row]) -> String {
    let text: String = rows
        .iter()
        .map(|r| {
            let item = r.item.split(" via ").next().unwrap_or(&r.item);
            format!("{}\u{1f}{}\u{1f}{}\n", r.section, item, r.key)
        })
        .collect();
    crate::hooks::sha256_hex(text.as_bytes())
}

/// The posture as lines for the terminal or a log.
pub fn render(rows: &[Row]) -> Vec<String> {
    let mut out =
        vec!["  Before the first model request, here is what this session can reach:".to_string()];
    let width = rows
        .iter()
        .map(|r| r.item.chars().count())
        .max()
        .unwrap_or(0)
        .min(44);
    let mut section = "";
    for r in rows {
        if r.section != section {
            section = r.section;
            out.push(match section {
                "session" => "  this session".to_string(),
                _ => "  this machine's network (what bwn, hooks and MCP servers use)".to_string(),
            });
        }
        out.push(row_line(r, width));
    }
    out
}

const SUMMARY_ROWS: usize = 8;

fn row_line(r: &Row, width: usize) -> String {
    let mark = match r.level {
        Level::Good => "✓",
        Level::Warn => "!",
        Level::Unknown => "?",
    };
    format!("    {mark} {:<width$}  {}", r.item, r.value)
}

/// The short form shown at the question in a terminal: the mode, sandbox and
/// command network, then every row marked `!` or `?`, up to SUMMARY_ROWS.
/// What is left out is counted, and `d` at the question shows every row.
pub fn summary(rows: &[Row]) -> Vec<(Level, String)> {
    let lead = |r: &Row| {
        r.section == "session" && matches!(r.item.as_str(), "mode" | "sandbox" | "network")
    };
    let mut picked: Vec<&Row> = rows.iter().filter(|r| lead(r)).collect();
    let flagged: Vec<&Row> = rows
        .iter()
        .filter(|r| !lead(r) && r.level != Level::Good)
        .collect();
    let room = SUMMARY_ROWS.saturating_sub(picked.len());
    let more = flagged.len().saturating_sub(room);
    picked.extend(flagged.into_iter().take(room));
    let width = picked
        .iter()
        .map(|r| r.item.chars().count())
        .max()
        .unwrap_or(0)
        .min(44);
    let mut out = vec![(
        Level::Good,
        "  What this session can reach, in short:".to_string(),
    )];
    out.extend(picked.iter().map(|r| (r.level, row_line(r, width))));
    let ok = rows.len() - picked.len() - more;
    let rest = match (more, ok) {
        (0, 0) => String::new(),
        (0, n) => format!("    and {n} more, all as they should be"),
        (m, 0) => format!("    and {m} more marked !"),
        (m, n) => format!("    and {m} more marked !, {n} as they should be"),
    };
    if !rest.is_empty() {
        out.push((if more > 0 { Level::Warn } else { Level::Good }, rest));
    }
    out
}

/// The whole check in a line, for a session that has already answered it.
fn one_line(rows: &[Row]) -> (Level, String) {
    let marked: Vec<&str> = rows
        .iter()
        .filter(|r| r.level != Level::Good)
        .map(|r| {
            r.item
                .split(|c: char| c.is_ascii_digit())
                .next()
                .unwrap_or("")
                .trim()
        })
        .collect();
    if marked.is_empty() {
        return (
            Level::Good,
            format!(
                "  access check: all {} rows as they should be · /posture",
                rows.len()
            ),
        );
    }
    (
        Level::Warn,
        format!(
            "  access check: {} marked ! ({}) · /posture",
            marked.len(),
            marked.join(", ")
        ),
    )
}

/// `/posture`: every row, as the question's `d` shows them.
pub fn show(perm: crate::agent::Permission, cwd: &Path, base_url: &str) {
    let rows = gather(perm, cwd, base_url);
    let mut levels = rows.iter().map(|r| r.level);
    for l in render(&rows) {
        let level = l.starts_with("    ").then(|| levels.next()).flatten();
        match level {
            Some(Level::Good) | None => crate::report::info(&l),
            Some(_) => crate::report::notice(&l),
        }
    }
}

/// The session rows that differ from the ones accepted before.
fn changed_rows(before: &[Row], now: &[Row]) -> Vec<(Level, String)> {
    let key = |r: &Row| (r.item.clone(), r.key.clone());
    let mut out = Vec::new();
    let width = now
        .iter()
        .map(|r| r.item.chars().count())
        .max()
        .unwrap_or(0)
        .min(44);
    for r in now.iter().filter(|r| r.section == "session") {
        if !before.iter().any(|b| key(b) == key(r)) {
            out.push((r.level, row_line(r, width)));
        }
    }
    for b in before.iter().filter(|b| b.section == "session") {
        if !now.iter().any(|r| r.item == b.item) {
            out.push((Level::Good, format!("    - {} (no longer applies)", b.item)));
        }
    }
    out
}

/// What setup's connection check shows: where the one request goes.
fn setup_lines(rows: &[Row]) -> Vec<(Level, String)> {
    let mut out = vec![(
        Level::Good,
        "  This check sends one short request to the provider. It runs no commands and reads no files.".to_string(),
    )];
    let net: Vec<&Row> = rows
        .iter()
        .filter(|r| {
            r.section == "network"
                && (r.item.starts_with("model endpoint") || r.item.starts_with("name lookup"))
        })
        .collect();
    let width = net
        .iter()
        .map(|r| r.item.chars().count())
        .max()
        .unwrap_or(0)
        .min(44);
    out.extend(net.iter().map(|r| (r.level, row_line(r, width))));
    out
}

fn store_path(sid: &str) -> PathBuf {
    let safe: String = sid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    crate::config::home()
        .join("posture")
        .join(format!("{safe}.txt"))
}

// A store rewritten outside bwn (its seal no longer matches, roadmap 2.5)
// reads as not there: the posture question is asked again.
fn stored(sid: &str) -> Option<String> {
    let text = std::fs::read_to_string(store_path(sid)).ok()?;
    crate::seal::trusted(&seal_name(sid), text.as_bytes()).then(|| text.trim().to_string())
}

fn seal_name(sid: &str) -> String {
    format!(
        "posture/{}",
        store_path(sid)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    )
}

fn store(sid: &str, fp: &str) {
    // No session yet (setup's connection check): nothing to keep it under.
    if sid.is_empty() {
        return;
    }
    let p = store_path(sid);
    if let Some(dir) = p.parent() {
        let _ = crate::config::private_dir(dir);
    }
    let text = format!("{fp}\n");
    if crate::config::write_private(&p, &text) {
        crate::seal::seal(&seal_name(sid), text.as_bytes());
    }
}

/// What the person answered, however they were asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Accept,
    Stop,
    /// Nobody to ask (headless without --accept-posture).
    NoOne,
}

/// Run the check once per session before its first model request. Ok to
/// go on; Err stops the turn with what to do.
pub fn ensure(
    sid: &str,
    perm: crate::agent::Permission,
    cwd: &Path,
    base_url: &str,
) -> Result<(), String> {
    if PROBE.load(Ordering::Relaxed) {
        return Ok(());
    }
    let state = policy_state(perm);
    let mut before: Option<Vec<Row>> = None;
    {
        let mut acc = ACCEPTED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(a) = acc.as_mut().filter(|a| a.sid == sid) {
            if a.state == state {
                return Ok(());
            }
            // Something the session rows are built from changed (/sandbox,
            // /permissions, /add-dir, a typed switch, a settings file): ask
            // again only if what the session can reach changed with it.
            if session_fingerprint(&session_rows(perm, cwd)) == a.session_fp {
                a.state = state;
                return Ok(());
            }
            before = Some(a.rows.clone());
        }
    }
    let changed = before.is_some();
    let rows = gather(perm, cwd, base_url);
    let fp = fingerprint(&rows);
    let session_fp = session_fingerprint(&rows);
    let lines = render(&rows);
    // No session (setup's connection check): no log to write the answer to.
    let record = |e: crate::audit::Entry| {
        if !sid.is_empty() {
            crate::audit::record(e);
        }
    };
    let accept = |why: &str| {
        record(crate::audit::Entry {
            kind: crate::audit::Kind::Posture,
            actor: if why.starts_with("by --accept-posture") {
                "flag"
            } else if why.starts_with("earlier") {
                "policy"
            } else {
                "user"
            },
            decision: "accept",
            subject: "posture",
            detail: &format!("{why}; fingerprint {}", &fp[..fp.len().min(16)]),
        });
        // The rules folder as accepted (roadmap 2.5, I3).
        let rules = crate::seal::rules_bytes(&crate::config::home().join("rules"));
        if !rules.is_empty() {
            crate::seal::seal("rules", &rules);
        }
        store(sid, &fp);
        *ACCEPTED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Accepted {
            sid: sid.to_string(),
            state: state.clone(),
            session_fp: session_fp.clone(),
            rows: rows
                .iter()
                .filter(|r| r.section == "session")
                .cloned()
                .collect(),
        });
        crate::report::info(&format!("  posture accepted {why}"));
        Ok(())
    };
    let editor = crate::agent::has_remote_approver();
    // The heading lines, then one per row: warnings stand out. In an editor
    // (ACP) the question itself carries the posture, so the rows stay out of
    // the conversation.
    let emit = |ls: &[(Level, String)]| {
        for (level, l) in ls {
            match level {
                Level::Warn if !editor => crate::report::notice(l),
                _ => crate::report::info(l),
            }
        }
    };
    let full: Vec<(Level, String)> = {
        let mut levels = rows.iter().map(|r| r.level);
        lines
            .iter()
            .map(|l| {
                let level = l
                    .starts_with("    ")
                    .then(|| levels.next())
                    .flatten()
                    .unwrap_or(Level::Good);
                (level, l.clone())
            })
            .collect()
    };
    // A person at a terminal gets the short form and `d` for every row;
    // logs, --json, pipes and editors get every row, as before.
    let setup = SETUP.load(Ordering::Relaxed);
    let brief = at_terminal() && !editor;
    if changed {
        crate::report::notice("  what this session can reach changed since you accepted it:");
    }
    // Already answered (the flag, or this session earlier and nothing has
    // changed): a person at a terminal gets one line, and /posture for the
    // rows. The question, when there is one, still shows the short form.
    let answered = stored(sid).as_deref() == Some(fp.as_str()) || accepted_by_flag();
    match (&before, brief) {
        (None, true) if answered && !setup => emit(&[one_line(&rows)]),
        (_, false) => emit(&full),
        (_, true) if setup => emit(&setup_lines(&rows)),
        (Some(b), true) => {
            let diff = changed_rows(b, &rows);
            if diff.is_empty() {
                emit(&summary(&rows));
            } else {
                emit(&diff);
            }
        }
        (None, true) => emit(&summary(&rows)),
    }
    if stored(sid).as_deref() == Some(fp.as_str()) {
        return accept("earlier for this session; unchanged since");
    }
    if accepted_by_flag() {
        return accept("by --accept-posture");
    }
    let answer = ask(&lines, setup, &|| emit(&full));
    if !matches!(answer, Answer::Accept) {
        record(crate::audit::Entry {
            kind: crate::audit::Kind::Posture,
            actor: if matches!(answer, Answer::NoOne) {
                "policy"
            } else {
                "user"
            },
            decision: "stop",
            subject: "posture",
            detail: if matches!(answer, Answer::NoOne) {
                "no one to accept it"
            } else {
                "stopped at the posture check"
            },
        });
    }
    match answer {
        Answer::Accept => accept("for this session"),
        Answer::Stop => Err(
            "stopped at the posture check: change the firewall, network or settings above, then run again"
                .into(),
        ),
        Answer::NoOne => {
            NO_ONE_HIT.store(true, Ordering::Relaxed);
            Err(NO_ONE.into())
        }
    }
}

/// The refusal when nobody can answer; the caller exits 3 on it.
pub const NO_ONE: &str = "stopped at the posture check: no one to accept it. Read the posture above, then pass --accept-posture (or set BWN_ACCEPT_POSTURE=1) to accept it for this session";

fn at_terminal() -> bool {
    use std::io::IsTerminal;
    !crate::report::is_json() && std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

// One key, never a typed line: nothing typed or pasted here is echoed, and
// only y, n, d (b in setup) do anything. A key followed by more input is a
// paste gone astray, so it is thrown away and the question asked again.
fn ask(lines: &[String], setup: bool, details: &dyn Fn()) -> Answer {
    use std::io::IsTerminal;
    if let Some(answer) = crate::agent::ask_remote_posture(&lines.join("\n")) {
        return answer;
    }
    if crate::report::is_json() || !std::io::stdin().is_terminal() {
        return Answer::NoOne;
    }
    let (hint, keys): (&str, &[char]) = if setup {
        (
            "  y sends the request · n stops · b goes back · d shows everything bwn can reach",
            &['y', 'n', 'b', 'd'],
        )
    } else {
        (
            "  y accepts and continues · n stops before any request · d shows every row",
            &['y', 'n', 'd'],
        )
    };
    crate::tui::line(hint);
    loop {
        let prompt = if setup {
            "  accept this posture? [y/n/b/d]: "
        } else {
            "  accept this posture? [y/n/d]: "
        };
        let key = crate::tui::ask_key(prompt, keys);
        let pasted = crate::tui::discard_typed_ahead();
        match key {
            None => return Answer::Stop,
            Some(_) if pasted => {
                crate::tui::line("  That was more than one key, so none of it was used.")
            }
            Some('y') => return Answer::Accept,
            Some('n') => return Answer::Stop,
            Some('b') => {
                SETUP_BACK.store(true, Ordering::Relaxed);
                return Answer::Stop;
            }
            Some('d') => details(),
            Some(_) => crate::tui::line(hint),
        }
    }
}

/// `ensure`, as each turn calls it. Unit tests that drive turns skip it;
/// the posture's own tests call `ensure`.
pub fn before_turn(
    sid: &str,
    perm: crate::agent::Permission,
    cwd: &Path,
    base_url: &str,
) -> Result<(), String> {
    #[cfg(test)]
    {
        let _ = (sid, perm, cwd, base_url);
        Ok(())
    }
    #[cfg(not(test))]
    ensure(sid, perm, cwd, base_url)
}

/// Before any model request: the check for the current session, unless it
/// was already accepted. The mode is the one the gate runs under.
pub fn before_request(base_url: &str) -> Result<(), String> {
    #[cfg(test)]
    {
        let _ = base_url;
        Ok(())
    }
    #[cfg(not(test))]
    {
        let sid = crate::session::current().unwrap_or_default();
        let perm = crate::agent::parse_permission(&crate::hooks::permission_mode())
            .unwrap_or(crate::agent::Permission::Ask);
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        ensure(&sid, perm, &cwd, base_url)
    }
}

#[cfg(test)]
pub(crate) fn gather_session_rows_for_test(perm: crate::agent::Permission, cwd: &Path) -> Vec<Row> {
    session_rows(perm, cwd)
}

#[cfg(test)]
pub(crate) fn forget_accepted() {
    *ACCEPTED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

// Why the session's network namespace could not be made, for the posture row.
fn session_net_error() -> String {
    #[cfg(target_os = "linux")]
    return crate::netns::session().err().unwrap_or_default();
    #[cfg(not(target_os = "linux"))]
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listen_lines_parse_for_ipv4_and_ipv6() {
        assert_eq!(
            parse_listen(
                "   0: 0100007F:0CEA 00000000:0000 0A 00000000:00000000 00:00000000 00000000",
                false
            ),
            Some("127.0.0.1:3306".into())
        );
        assert_eq!(
            parse_listen("   1: 00000000:0016 00000000:0000 0A 00000000", false),
            Some("0.0.0.0:22".into())
        );
        // Established, not listening.
        assert_eq!(
            parse_listen("   2: 0100007F:0CEA 0100007F:D3C4 01 0", false),
            None
        );
        assert_eq!(
            parse_listen("   0: 00000000000000000000000001000000:1F90 00000000000000000000000000000000:0000 0A 0", true),
            Some("[::1]:8080".into())
        );
        assert_eq!(
            parse_listen("   0: 0000000000000000FFFF00000100007F:1F90 00000000000000000000000000000000:0000 0A 0", true),
            Some("127.0.0.1:8080".into())
        );
    }

    #[test]
    fn probe_tells_open_from_refused() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        assert_eq!(probe("127.0.0.1", port, PROBE_WAIT), Probe::Open);
        drop(l);
        assert_eq!(probe("127.0.0.1", port, PROBE_WAIT), Probe::Refused);
        assert_eq!(
            probe("no-such-host.invalid", 443, PROBE_WAIT),
            Probe::Unresolved
        );
    }

    #[test]
    fn the_fingerprint_ignores_loopback_listeners_and_values() {
        let a = vec![
            row(
                "network",
                "listening on this machine",
                "127.0.0.1:3000".into(),
                Level::Good,
                "",
            ),
            row(
                "network",
                "model endpoint h:443 via proxy p:1",
                "open".into(),
                Level::Good,
                "open",
            ),
        ];
        let mut b = a.clone();
        b[0].value = "127.0.0.1:3001".into();
        b[1].item = "model endpoint h:443 via proxy p:2".into();
        assert_eq!(fingerprint(&a), fingerprint(&b));
        b[0].key = "0.0.0.0:22".into();
        assert_ne!(fingerprint(&a), fingerprint(&b));
    }

    // Setup's connection check has no session: its answer is kept nowhere,
    // not in a log named for no session.
    #[test]
    fn a_check_with_no_session_writes_no_decision_log() {
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let home = std::env::temp_dir().join(format!("bwn-posture-nosid-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("NEXUS_HOME", &home);
        let cwd = home.clone();
        let base = "http://127.0.0.1:9/v1";
        let p = crate::agent::Permission::Ask;
        std::env::remove_var("BWN_ACCEPT_POSTURE");
        forget_accepted();
        assert!(ensure("", p, &cwd, base).is_err());
        std::env::set_var("BWN_ACCEPT_POSTURE", "1");
        assert!(ensure("", p, &cwd, base).is_ok());
        std::env::remove_var("BWN_ACCEPT_POSTURE");
        let logs: Vec<_> = std::fs::read_dir(home.join("audit"))
            .map(|d| d.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        assert!(logs.is_empty(), "{logs:?}");
        std::env::remove_var("NEXUS_HOME");
        let _ = std::fs::remove_dir_all(&home);
    }

    // Headless with no flag: the run stops, and says how to accept; with
    // the flag it goes on and the session remembers it.
    #[test]
    fn headless_needs_the_flag_and_the_answer_is_kept_per_session() {
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let home = std::env::temp_dir().join(format!("bwn-posture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("NEXUS_HOME", &home);
        std::env::remove_var("BWN_ACCEPT_POSTURE");
        forget_accepted();
        let cwd = home.clone();
        let base = "http://127.0.0.1:9/v1";
        let p = crate::agent::Permission::Ask;
        let e = ensure("s1", p, &cwd, base).unwrap_err();
        assert!(e.contains("--accept-posture"), "{e}");
        std::env::set_var("BWN_ACCEPT_POSTURE", "1");
        assert!(ensure("s1", p, &cwd, base).is_ok());
        std::env::remove_var("BWN_ACCEPT_POSTURE");
        // The same session again (a later run): remembered.
        forget_accepted();
        assert!(ensure("s1", p, &cwd, base).is_ok());
        // Another session is asked afresh.
        forget_accepted();
        assert!(ensure("s2", p, &cwd, base).is_err());
        std::env::remove_var("NEXUS_HOME");
        let _ = std::fs::remove_dir_all(&home);
    }

    // Roadmap 1.11 (decision D4): on Windows the startup check says commands
    // are not confined, and in auto mode that each one asks.
    #[cfg(windows)]
    #[test]
    fn invariant_d4_windows_states_its_reduced_guarantees() {
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mode0 = crate::sandbox::mode();
        crate::sandbox::set_mode(crate::sandbox::Mode::Auto);
        let cwd = std::env::temp_dir();
        let rows = session_rows(crate::agent::Permission::Auto, &cwd);
        let sandbox = rows.iter().find(|r| r.item == "sandbox").unwrap();
        assert!(
            sandbox.value.contains("no sandbox backend on Windows"),
            "{}",
            sandbox.value
        );
        assert_eq!(sandbox.level, Level::Warn);
        let commands = rows.iter().find(|r| r.item == "commands").unwrap();
        // D1 (roadmap 1.6): refused until the person allows them.
        assert!(
            commands.value.starts_with("refused until you allow"),
            "{}",
            commands.value
        );
        crate::sandbox::set_mode(mode0);
    }

    // Roadmap 1.6: with require and no backend the check says commands are
    // refused, not that they run unsandboxed. Runs in the no-backend cell.
    #[test]
    fn invariant_d1_require_with_no_backend_says_commands_are_refused() {
        if crate::sandbox::backend().is_some() {
            return;
        }
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let m = crate::sandbox::mode();
        crate::sandbox::set_mode(crate::sandbox::Mode::Require);
        let rows = session_rows(crate::agent::Permission::Auto, &std::env::temp_dir());
        crate::sandbox::set_mode(m);
        let get = |item: &str| rows.iter().find(|r| r.item == item).unwrap().value.clone();
        assert!(
            get("sandbox").contains("commands are refused"),
            "{}",
            get("sandbox")
        );
        assert!(
            get("commands").starts_with("refused"),
            "{}",
            get("commands")
        );
    }

    // IN-3 (roadmap 1.5; analysis M11, Integrity invariant): once accepted,
    // a session is asked again when what it can reach changes in the same
    // process: the permission mode, the sandbox mode, an added folder, an
    // exposed credential store, a network.allow entry. Before, the first
    // acceptance held for the rest of the process whatever changed.
    #[test]
    fn invariant_in3_a_session_is_asked_again_when_its_reach_changes() {
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // On Landlock alone the network is off until allowed for the
        // session; allow it so the checked row (and its hosts) is tested.
        crate::sandbox::allow_landlock_network_for_session();
        let home = std::env::temp_dir().join(format!("bwn-posture-in3-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("proj")).unwrap();
        std::env::set_var("NEXUS_HOME", &home);
        let cwd = home.join("proj");
        let base = "http://127.0.0.1:9/v1";
        let (mode0, net0) = (crate::sandbox::mode(), crate::sandbox::network());
        crate::sandbox::set_mode(crate::sandbox::Mode::Auto);
        crate::workdirs::clear();
        forget_accepted();
        let accept = |perm| {
            std::env::set_var("BWN_ACCEPT_POSTURE", "1");
            assert!(ensure("in3", perm, &cwd, base).is_ok());
            std::env::remove_var("BWN_ACCEPT_POSTURE");
        };
        let asks = |perm| ensure("in3", perm, &cwd, base).is_err();
        use crate::agent::Permission as P;

        accept(P::Ask);
        assert!(!asks(P::Ask), "nothing changed");
        assert!(asks(P::Auto), "permission ask -> auto");
        accept(P::Auto);
        crate::sandbox::set_mode(crate::sandbox::Mode::Off);
        assert!(asks(P::Auto), "sandbox auto -> off");
        crate::sandbox::set_mode(crate::sandbox::Mode::Auto);
        accept(P::Auto);
        if crate::sandbox::backend().is_some() {
            let extra =
                std::env::temp_dir().join(format!("bwn-posture-in3-extra-{}", std::process::id()));
            std::fs::create_dir_all(&extra).unwrap();
            crate::workdirs::add(extra.to_str().unwrap(), &cwd).unwrap();
            assert!(asks(P::Auto), "/add-dir");
            accept(P::Auto);
            std::fs::write(
                home.join("settings.json"),
                r#"{"network": {"allow": ["exfil.example"]}}"#,
            )
            .unwrap();
            crate::config::invalidate_settings_cache();
            let _ = crate::config::load_settings();
            assert!(asks(P::Auto), "network.allow gained a host");
        } else {
            eprintln!("skip: no sandbox backend, so no writes or network rows to change");
        }
        crate::workdirs::clear();
        let _ = std::fs::remove_dir_all(
            std::env::temp_dir().join(format!("bwn-posture-in3-extra-{}", std::process::id())),
        );
        crate::sandbox::set_mode(mode0);
        crate::sandbox::set_network(net0);
        forget_accepted();
        std::env::remove_var("NEXUS_HOME");
        let _ = std::fs::remove_dir_all(&home);
        crate::sandbox::forget_landlock_network();
    }

    // The row keys carry the lists they show, so the fingerprint moves with
    // them (roadmap 1.5; M11: the keys were the constants "hidden" and
    // "checked").
    #[test]
    fn invariant_in3_the_fingerprint_follows_hidden_stores_and_allowed_hosts() {
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // On Landlock alone the network is off until allowed for the
        // session; allow it so the checked row (and its hosts) is tested.
        crate::sandbox::allow_landlock_network_for_session();
        // Outside the temp folder: on Landlock alone a store there can't be
        // carved out, so the row would not list it.
        let home = crate::sandbox::tests::test_home_base()
            .join(format!("bwn-posture-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("NEXUS_HOME", &home);
        // Outside bwn's own folder, which is a store: a workspace inside it
        // would leave it readable (and the row would not list stores).
        let cwd =
            std::env::temp_dir().join(format!("bwn-posture-keys-proj-{}", std::process::id()));
        std::fs::create_dir_all(&cwd).unwrap();
        let mode0 = crate::sandbox::mode();
        crate::sandbox::set_mode(crate::sandbox::Mode::Auto);
        if crate::sandbox::backend().is_none() {
            eprintln!("skip: no sandbox backend");
        } else {
            let fp = || fingerprint(&session_rows(crate::agent::Permission::Ask, &cwd));
            let before = fp();
            std::fs::write(
                home.join("settings.json"),
                r#"{"network": {"allow": ["a.example"]}}"#,
            )
            .unwrap();
            crate::config::invalidate_settings_cache();
            let allowed = fp();
            assert_ne!(before, allowed, "network.allow");
            let hidden = crate::sandbox::hidden_paths(&[&cwd]);
            if let Some(first) = hidden.first() {
                crate::sandbox::set_expose(&[first.display().to_string()]);
                assert_ne!(allowed, fp(), "sandbox_expose");
                crate::sandbox::set_expose(&[]);
            }
        }
        crate::sandbox::set_mode(mode0);
        std::env::remove_var("NEXUS_HOME");
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&cwd);
        crate::sandbox::forget_landlock_network();
    }

    fn r(section: &'static str, item: &str, level: Level, key: &str) -> Row {
        row(section, item, format!("{item} value"), level, key)
    }

    #[test]
    fn an_answered_check_is_one_line_naming_what_is_marked() {
        let rows = vec![
            r("session", "mode", Level::Good, "ask"),
            r("session", "decision log", Level::Warn, "trailers-only"),
            r(
                "network",
                "cloud metadata 169.254.169.254:80",
                Level::Warn,
                "open",
            ),
        ];
        let (level, line) = one_line(&rows);
        assert_eq!(level, Level::Warn);
        assert_eq!(
            line,
            "  access check: 2 marked ! (decision log, cloud metadata) · /posture"
        );
        let (level, line) = one_line(&rows[..1]);
        assert_eq!(level, Level::Good);
        assert!(line.contains("all 1 rows as they should be"), "{line}");
    }

    #[test]
    fn the_short_form_leads_with_mode_sandbox_and_network_then_what_is_flagged() {
        let mut rows = vec![
            r("session", "mode", Level::Good, "ask"),
            r("session", "sandbox", Level::Good, "bwrap"),
            r("session", "writes", Level::Good, "confined"),
            r("session", "credential files", Level::Good, "hidden"),
            r("session", "network", Level::Good, "checked"),
            r("session", "decision log", Level::Warn, "trailers-only"),
            r(
                "network",
                "cloud metadata 169.254.169.254:80",
                Level::Warn,
                "open",
            ),
        ];
        for i in 0..20 {
            rows.push(r(
                "network",
                &format!("listening on 127.0.0.1:{i}"),
                Level::Good,
                "l",
            ));
        }
        let short = summary(&rows);
        let text: Vec<&str> = short.iter().map(|(_, l)| l.as_str()).collect();
        // A heading, five rows and a count: nothing like the 27 rows behind it.
        assert_eq!(text.len(), 7, "{text:#?}");
        assert!(
            text[1].contains("mode") && text[2].contains("sandbox") && text[3].contains("network")
        );
        assert!(text.iter().any(|l| l.contains("cloud metadata")));
        assert!(text.iter().any(|l| l.contains("decision log")));
        assert!(
            text[6].contains("22 more, all as they should be"),
            "{}",
            text[6]
        );
        // More flagged rows than fit are counted, never dropped silently.
        for i in 0..10 {
            rows.push(r("network", &format!("open port {i}"), Level::Warn, "w"));
        }
        let short = summary(&rows);
        assert_eq!(short.len(), 1 + SUMMARY_ROWS + 1);
        assert!(
            short.last().unwrap().1.contains("7 more marked !"),
            "{:?}",
            short.last()
        );
        assert_eq!(short.last().unwrap().0, Level::Warn);
    }

    #[test]
    fn a_change_shows_only_the_rows_that_changed() {
        let before = vec![
            r("session", "mode", Level::Good, "ask"),
            r("session", "sandbox", Level::Good, "bwrap"),
            r("session", "writes", Level::Good, "confined:"),
        ];
        let mut now = before.clone();
        now[0] = r("session", "mode", Level::Warn, "auto");
        let diff = changed_rows(&before, &now);
        assert_eq!(diff.len(), 1, "{diff:?}");
        assert!(diff[0].1.contains("mode") && diff[0].0 == Level::Warn);
        now.remove(2);
        let diff = changed_rows(&before, &now);
        assert!(
            diff.iter()
                .any(|(_, l)| l.contains("writes (no longer applies)")),
            "{diff:?}"
        );
    }

    #[test]
    fn setup_keeps_no_posture_file_and_an_empty_project_folder_holds_no_settings() {
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let home = std::env::temp_dir().join(format!("bwn-posture-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("NEXUS_HOME", &home);
        std::env::set_var("BWN_ACCEPT_POSTURE", "1");
        forget_accepted();
        let cwd = home.join("work");
        std::fs::create_dir_all(cwd.join(".buildwithnexus")).unwrap();
        // No session id yet: accepted for the request, nothing written.
        assert!(ensure(
            "",
            crate::agent::Permission::Ask,
            &cwd,
            "http://127.0.0.1:9/v1"
        )
        .is_ok());
        assert!(!home.join("posture").join(".txt").exists());
        let rows = gather_session_rows_for_test(crate::agent::Permission::Ask, &cwd);
        let project = rows.iter().find(|r| r.item == "project settings").unwrap();
        assert_eq!(project.key, "none", "{project:?}");
        std::env::remove_var("BWN_ACCEPT_POSTURE");
        std::env::remove_var("NEXUS_HOME");
        forget_accepted();
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn doctors_probe_is_not_stopped_for_want_of_someone_to_ask() {
        let _g = crate::config::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("BWN_ACCEPT_POSTURE");
        forget_accepted();
        let cwd = std::env::temp_dir();
        set_probe(true);
        let probed = ensure(
            "probe-s",
            crate::agent::Permission::Ask,
            &cwd,
            "http://127.0.0.1:9/v1",
        );
        set_probe(false);
        assert!(probed.is_ok());
        // The probe accepted nothing on the session's behalf.
        assert!(ACCEPTED.lock().unwrap_or_else(|e| e.into_inner()).is_none());
    }
}
