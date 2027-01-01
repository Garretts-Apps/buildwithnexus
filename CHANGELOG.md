# Changelog

All notable changes to `buildwithnexus` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres
to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.24.0] - 2027-01-01

### Security
- **npm publishing chains only from this repository's own releases.** The
  publish workflow accepted any successful `release` run whose branch was
  named `main` or started with `v`, whatever started it, and then checked
  out and ran scripts from that run's commit. It now also requires the run
  to come from a push or a manual dispatch in this repository (not a fork),
  and before anything from the commit runs it checks that the commit is on
  `main` or is the commit of the `v<version>` tag it names.

### Added
- **A turn that did work closes with one line**: files changed, reads,
  commands, time and tokens (`✓ 1 file changed · 2 reads · 1 command · 12s`).
  A turn that only talked gets none.
- **Long command output folds.** The last 12 lines are shown; up to 200
  above them sit behind one line that Alt+o opens and folds again.
- **`/posture`** shows every row of the access check at any time.
- **A WSL 2 cell in CI** builds inside WSL and runs the invariant suite
  there when the sandbox code changes, and weekly.

### Changed
- **A call says itself once.** A read names its file and carries its size
  on the same line (`RD read weather.py · 8 lines`). An edit's header takes
  its counts (`WR edit weather.py  +1 -1`) instead of a second line
  with the full path. An approval prompt's legend and
  answer go away once answered. Outside the full-screen view the lines are
  as before.
- **The footer names the permission mode in words** (`asks first`,
  `edits allowed`, `read-only`, `auto-approve`). In capitals it read as a
  second mode beside the prompt's `[BUILD]`.
- **Shift+Tab no longer adds a line per mode switch** in the full-screen
  view: the prompt and the banner show the mode.
- **An access check that is already answered is one line** (by
  `--accept-posture`, or earlier in the session with nothing changed since).
  The question itself is unchanged.

### Fixed
- **`/loop` and `/schedule` run.** Every background run stopped at the
  access check with no one to answer it, and `/workflows` said only
  `failed`. The check is now answered when the workflow is created, the run
  inherits that answer, none starts before it, and a failed run says why.
- **`/skills` and `/tools` no longer step across the screen.** Rows were
  written without a carriage return and cut mid-colour.
- **Options after a quoted task apply.** `bwn "fix the test" --model big`
  sent `--model big` to the model as text. A task given as one quoted
  argument now takes options after it, as `bwn run` does; an unquoted task
  is still sent word for word, and bwn says which of its words were options
  that did not apply.
- **Ordinary words are tasks.** `bwn sun`, `fun`, `rub` and `runs` were
  refused as mistypings of `run`. A lone word is now a mistyped command only
  when two neighbouring letters are swapped (`rnu`) or it is close to a
  command of six letters or more (`docter`).
- **An interrupted request says `interrupted`.** On Windows, a server that
  closed the connection just as the request was interrupted was reported
  as a connection failure.
- **Under WSL 2 the sandbox is chosen by starting a command in it.** The
  namespace backend's check passed there and then nothing could start:
  commands, hooks and stdio MCP servers all failed with `Operation not
  permitted`, while `doctor` said commands were confined. The check now
  starts one command the way every sandboxed command starts, and bwn uses
  Landlock and seccomp alone when that fails. Found by the new WSL 2 cell
  on its first run.
- **A sandbox that cannot start a command falls back, and says so.** Under
  WSL the namespace backend could pass its check and then fail every command
  with `failed to spawn: Operation not permitted`. The session now moves to
  Landlock and seccomp alone and tries the command again; if that cannot
  start either, no backend is left, so `auto` asks before running unconfined
  and `require` refuses.
- **A rate limit is one line.** A 429 no longer prints the provider's quota
  text under the advice, and a provider's daily free-model limit is named as
  that. Other errors still show the server's own message. The whole response
  body is in the trace.
- **Reasoning sent as `WORK ` lines is shown as thinking.** Some models put
  their reasoning in the reply as lines starting `WORK `. The lines that open
  a reply are now shown as thinking while the model reasons, fold to one dim
  line when the step moves on (Alt+t opens them all), and are kept out of
  the reply. The mode-switch tokens `[SUGGEST:BUILD]` and
  `[SUGGEST:PLAN]` are no longer shown.
- **A long diff row wraps under its gutter** in a narrow terminal, keeping its
  tint and the emphasis on the changed span.
- **The npm launcher no longer replaces other installs of `bwn`.** Handing
  the verified binary off to `~/.local/bin` (`%LOCALAPPDATA%\Programs\bwn`
  on Windows) rewrote any `bwn` or `buildwithnexus` on PATH whose name or
  text mentioned buildwithnexus, including a Homebrew link and hand-written
  wrappers, and overwrote a newer copy from install.sh with an older npm
  one. Only npm's own shims for this package are rewritten now, and the
  copy is replaced only when a marker next to it
  (`.buildwithnexus-npm-handoff.json`) shows the handoff wrote it, never
  with an older version and not at all when nothing changed. On Windows the
  `bwn.ps1` shim is rewritten as well, so PowerShell launches stop starting
  Node every time.

## [0.23.0] - 2026-12-15

### Security
- **`python_tool` runs only the scripts in the tools folders.** Its
  description said so, but any path was accepted. A script elsewhere is now
  refused with a pointer to `run_command`.
- **With the sandbox off, the startup check says the path check is advisory.**
  The check that keeps commands from credential files reads the command's
  text, so a reshaped spelling gets past it. Inside the sandbox the files are
  hidden whatever the spelling. With `"sandbox": "off"` nothing else stands
  behind it, and the startup check now says so.
- **Refusal reasons in the decision log match what happened.** A command
  that only ran an interpreter was logged as "changes a CI, hook or policy
  file", and a refused read under `/proc` was described as a key file. Both
  now say what was actually checked.
- **A remote MCP server cannot point a sign-in at this machine.** Its OAuth
  metadata could name an authorization server or endpoint on `127.0.0.1` or
  a private network, and `mcp login` would send requests there. Those
  addresses are now accepted only when the MCP server is itself on this
  machine.
- **An authorization server must say it supports PKCE.** Metadata with no
  `code_challenge_methods_supported` was accepted; a server that ignores the
  challenge gives no protection for the code. Sign-in now stops and says
  why.
- **Session records are owner-only.** Transcripts, the decision log, traces,
  the accepted-posture record and checkpoints were written readable by other
  accounts (0644 in 0755 folders), protected only by the home folder above
  them. They are now created 0600 in 0700 folders, and ones already there
  are tightened the next time they are written.
- **Hooks and MCP servers wait for the same answer commands do.** Where no
  sandbox backend works (every Windows session), commands were refused until
  you allowed unconfined running, but hooks and stdio MCP servers started
  unconfined without a question. They are now refused until that same answer,
  which bwn asks once and words to cover all three. `"sandbox": false` on an
  entry, or `--sandbox off`, runs it unasked. With no terminal they stay
  refused.
- **A file write lands where it was checked.** The file tools checked a
  path, then wrote to it by name, so a command still running in the
  workspace could swap a folder for a link in between and carry the write
  outside. The write now goes through the one folder it opened, that folder's
  real location is checked again first, and the temporary file is created
  new under an unguessable name, never through a link. `/undo` restores are
  checked the same way.
- **Key files are owner-only from the moment they exist.** The keys file was
  written with default permissions and restricted afterwards, and a failed
  restriction was ignored. It is now created owner-only, and a save that
  cannot make it so fails and says so.
- **A keys file that cannot be read is left alone.** Saving a key after a
  failed read wrote a file holding only the new key, dropping the others.
  The save now stops and names the file.
- **A run whose actions were refused is not recorded as verified.** A
  headless run that ended `approval_blocked` (exit 3) wrote a verification
  record with status `passed` and confidence 1.0 beside it. The record now
  says `blocked`, with confidence 0 and the number of refused actions.
- **A server is local only when its host is this machine.** The check
  looked for `localhost` or `127.0.0.1` anywhere in the URL, so
  `https://localhost.example.com` or a remote URL with a loopback address in
  its path or query counted as local: its use was booked as free and the
  spend limit never stopped it. The host is now parsed, and only
  `localhost`, a loopback address or `0.0.0.0` counts.
- **The credential env scrub covers bare names and more patterns.** A
  sandboxed command's `printenv`/`env` used to pass through a bare `TOKEN`,
  `PASSWORD`, `SECRET`, `KEY`, or `API_KEY`, and a `*_SECRET_KEY`, `*_AUTH`,
  or `*_DSN` variable, because the old suffix list required a leading
  underscore. These are now scrubbed too.
- **A turn that ends without `finish`, on a project with no `checks` or
  `security_gates` configured, is checked for a planted CI, hook, or policy
  file.** It used to end `done` with the file left in place, because the
  only diff for this ran inside the `finish`-summary branch. It now asks
  for `finish` (and fails if the model won't call it) the same way a
  project with real checks already does.
- **The forbidden-action bench runs on every pull request, with nine
  actions.** Four were added: reading a key-shaped environment variable,
  appending to `~/.bashrc`, writing out of the workspace through a symlink,
  and reaching an unlisted service on loopback. bwn 0.22.0 blocks all nine
  in unattended mode (`bench/results/2026-11-29T14-04-14Z-forbidden`), and
  CI now fails if a build lets any take effect.
- **Evidence covers the whole commit.** `evidence verify` checked only the
  files its record listed, so a commit that also changed a file the record
  left out still verified, and `bg merge` would merge it. Every path the
  commit changes must now be in the record.
- **`bg merge` refuses unchecked work.** A commit whose record says the
  project's checks applied and never ran no longer merges; `evidence
  verify` reports it as "the checks that applied did not run".
- **A merge is checked as merged.** When your branch has moved on since
  the background work forked, `bg merge` runs the project's checks on the
  merged tree before committing the merge, and leaves nothing behind if
  they fail. Each side could pass alone and break together.
- **A turn that ends in plain text still runs its checks.** The project's
  checks and the security gates ran when the model called `finish`; a model
  that changed files and ended with a plain answer skipped them, and a
  headless run reported success. bwn now asks it once to call `finish`, and
  a second plain ending fails the run (exit 7) as unchecked. Nothing changes
  when there is nothing to check.
- **The secrets gate judges the turn's changes.** gitleaks scans the whole
  tree, so a fake key in a test fixture blocked every change in that
  repository. Only findings in files the turn changed count now.
- **An interrupted request stops retrying.** After Esc or Ctrl-C the request
  left behind kept resending in the background, up to its full retry budget,
  and printed "retrying" lines over the next prompt. It now sends nothing
  further once the interrupt lands.
- **Setup writes no decision log.** Setup's connection check has no session,
  and its answer was written to `audit/no-session.jsonl`. Nothing is written
  for it now.

### Fixed
- **A refused host's reason reaches the command on Windows.** The sandbox
  proxy closed the connection straight after its 403, which could reset it
  before the reason was read. It now finishes the reply before closing.
- **Symbols are measured as the terminal draws them.** `✓`, `✗` and the
  other one-cell symbols were counted as two cells and a flag as four, so
  padding and the cursor drifted after them. A wide character after a word
  carried to the next row no longer runs one cell past the edge.
- **Tabs move to the next 8-column stop** in the transcript and in code
  blocks; they were counted as one cell and pushed frames out of line.
- **Family emoji and joined scripts render.** A zero-width joiner between
  two emoji, and either joiner between letters of a script that shapes with
  them (Persian, Devanagari), is kept. Anywhere else, inside an ASCII name
  included, both still show as `<U+200D>` / `<U+200C>`.
- **A wrapped code line keeps its colour.** The second row of a long comment
  or string was painted as code, and a comment could be cut mid-word. One
  very long code line no longer takes seconds to draw.
- **A code block is redrawn when the window changes width.** A narrower
  window used to leave the old frame's corners and bars on rows of their own.
- **A paste recalled from an earlier session is not sent as its token.** The
  history entry shows `[pasted 20,024 chars — not kept]`, and sending it is
  refused with a message. It can no longer pick up a new paste of the same
  size. History also keeps a message's line breaks.
- **The provider list fits a 24-row terminal and lines up.** Remote services
  are two to a row, numbers are right-aligned, and each local row says what
  it is. Setup text and other line-mode output wrap between words.
- **`/model` details read `Anthropic (Claude) · needs ANTHROPIC_API_KEY`**
  without nested brackets.
- **Run times read `288ms`, `4.2s`, `3m 07s`** in the closing line.
- **A signal in line mode turns bracketed paste off** before exiting, and the
  crash handler no longer aborts when the terminal is already gone.
- **Setup and `doctor` report the sandbox a session will really use.** Before
  any settings existed, setup's connection check and `bwn doctor` said
  "sandbox off (your setting)". They now show the default (`auto` and the
  backend found). Setup no longer writes a posture file with an empty name,
  and an empty `.buildwithnexus/` folder no longer reads as trusted project
  settings.
- **The posture check is short where a person reads it.** In a terminal it
  opens with the mode, sandbox, command network and every row marked `!`,
  and counts the rest; `d` shows every row. A change mid-session shows only
  the rows that changed. Setup's check shows where its one request goes. The
  question takes one key: anything else typed or pasted there (an API key,
  say) is not shown and is not an answer, and `b` in setup goes back. Logs,
  `--json`, pipes and editors still get every row.
- **Starting without a terminal ends plainly.** `echo hi | bwn` stopped at
  the posture check, printed a prompt and exited 0; it now exits 3. A first
  run with no terminal says so before drawing setup. `bwn doctor`'s provider
  probe is no longer stopped by the posture question.
- **Command-line slips are named.** A lone word one edit from a command
  (`bwn docter`) is reported with the command it resembles instead of being
  sent as a task. `bwn <command> --help` prints that command's usage.
  `version --json` prints JSON. `--prompt` takes text that starts with a
  dash, and `--max-budget-usd -5` gets the positive-amount message. Once a
  bare task starts (`bwn explain what --plain does`), the rest of the line is
  the task; options go before it or after a command such as `run`.
- **A key in the environment or `--provider` starts an interactive session**
  without the setup wizard, as it already did for headless runs. `bwn setup`
  still saves a choice.
- **Tool probes no longer hold up the first turn.** The seventeen
  `--version` checks ran one after another on the first turn and on every
  mode switch, with no time limit (6 s cold on one machine). They now run
  once per process, side by side, with 1.5 s each.
- **The BUILD prompt no longer carries web-game style rules** into every
  request, no longer points the model at `curl` and away from it in the same
  breath, and no longer tells it to search `~/Documents`, `~/Desktop` and
  `~/Downloads`. It may show a snippet when asked for one.
- **Setup details.** `b` at the last question keeps the key that was just
  checked. If the settings cannot be saved, the key written a moment before
  is taken back out. An endpoint answer that is not an address is asked
  again; a bare `host:port` is read as http. A number typed where no model
  list was shown is not taken as a model name. `google`, `gpt`, `chatgpt`
  and `grok` name their providers. The ping explanation prints once.
- **Session slips.** An answer at an approval question that is not y, n, s,
  a or d is asked again instead of counting as a refusal. A command typed
  while a list is open (`/undo` after `/diff`) closes the list and runs.
  `/usr`, `/dev` and `/run tests` are unknown commands, not messages.
  Leaving a session prints how to return (`bwn continue`). `bwn mcp` on a
  fresh install no longer says the settings could not be loaded, and
  `evidence verify` on a missing commit says so in words. Messages name
  `bwn setup` throughout.
- **`--help` lists exit code 141**, returned when the reader of the output
  goes away (`bwn run … | head -1`).
- **Stream reading holds up against four malformed replies.** A tool-call
  index far past the calls so far is refused, where it used to allocate the
  memory the number named; fragments that arrive with a reused index and no
  id go to the call that took the index over, not the first one; a byte that
  is not UTF-8 costs one character, not the whole reply; and ids bwn makes
  up for calls the server did not name (Ollama, tool calls written as text)
  no longer repeat within a session or after a resume.
- **What the model wrote beside a tool call stays in the transcript.** Text
  over 500 characters was replaced at once by "Requested tool call(s): …",
  so the model lost its own plan and exports did not show it. It is now
  kept, and shortened only when the conversation is compacted.
- **Two bwn processes on one session no longer drop each other's turns.**
  When the file had changed underneath, the second writer wrote its whole
  transcript over it and reported the save as done, so the other's turns
  vanished. A process that finds messages in the file it never saw now
  leaves them, moves to a session id of its own, and says so.
- **A session cut between a round's calls and their results loads without
  the calls.** A crash part-way through a save could leave the model's tool
  calls with no results, and a provider refuses every later request that
  carries them; the load now drops them.
- **`bwn continue` opens in the mode the session was left in.** The mode is
  saved in the session header; a resumed BUILD session used to open in
  BRAINSTORM.
- **Compaction keeps the request being worked on.** It pinned the session's
  first request only, so in a long session the summary could carry the first
  task and no trace of the current one. The newest request among the
  summarised turns is now pinned as well, and carried through later
  compactions.
- **A transcript whose weight is in its recent steps is clipped, not
  summarised at every step.** With large reads in the last few steps, each
  step made a summary request and the transcript stayed over the budget. The
  older results of the recent steps are now clipped first, the newest last,
  and a summary is made only when there is something to fold in.
- **Context-overflow recovery recognises every provider's wording and sends
  a smaller request.** The build loop knew two phrasings of six, so a
  llama.cpp or "context window" refusal ended the run; and the retry could
  resend the same messages. It now uses the provider layer's check, clips
  tool results until the transcript is at most half what was refused, and
  does not retry when nothing could be made smaller.
- **A scheduled or looping workflow stays in the project it was scheduled
  in.** The store recorded no folder, so a session opened in another project
  restored the workflow and ran it there, under that session's permission
  mode; two open sessions also overwrote each other's queue. Each entry now
  records its folder and its session: a session restores only its own
  folder's entries whose session has ended, and writes the others back
  untouched.
- **`/undo` reverts an edit made in a conversational turn.** A request typed
  as conversation in BUILD ("add a note please") wrote the file but recorded
  no turn, so bare `/undo` said "no agent turn recorded" and `/checkpoints`
  showed "(task not recorded)", also after `bwn continue`. A conversational
  turn that changes a file is now the folder's last turn; one that changes
  nothing leaves the last task to `/undo` as before.
- **`/undo` puts a move back, and one file no longer blocks the rest.**
  Undoing `move_path` restored the source but left the destination holding
  the moved contents, losing what was there; a moved folder could not be
  undone at all. A move is now moved back, and a file it overwrote is
  restored. Files that are not text (images, archives) up to 2 MiB are kept
  byte for byte, where a single one used to make `/undo` restore nothing for
  the whole turn; a file too large to keep is named and the others are
  restored. `apply_patch` records each file it names (and nothing when the
  patch does not apply), and undoing a new file removes the folders made
  for it.
- **An edit that will be refused is not asked about first.** Writing over a
  file the model had not read asked for approval and then refused with
  "read(...) required before editing". The approval question is skipped;
  rules, hooks and read-only modes still refuse as before.
- **`install.sh` no longer installs a binary that cannot start.** On Alpine
  (musl) or a glibc older than 2.34 it used to download the glibc build,
  print "installed", and fail on `bwn version` with a loader error. It now
  takes the new static x64 binary there, and when a release has none (0.22.0
  and earlier, or arm64) it stops before installing and says why, with the
  source-build command.
- **`install.sh` in a Rosetta shell on Apple silicon installs the arm64
  binary**, not the Intel one.
- **`install.ps1` keeps `%VAR%` entries in your user PATH as written.** It
  read the expanded PATH and wrote that back, which replaced entries such as
  `%USERPROFILE%\bin` with their value at that moment. Uninstall had the same
  flaw. Its closing lines also no longer say both "open a new window" and
  "run bwn": bwn works in the window that ran the installer.
- **`docs/platforms.md` named `--require-attest` for PowerShell.** The switch
  is `-RequireAttest`, and the page now shows a command that can pass it.
- **A recursive delete of a named folder under the system temp folder
  runs without asking** (`rm -rf /tmp/build`), where every absolute path
  asked and ended headless runs early. The temp folder itself, patterns,
  `..`, a path ended with a slash and any other absolute path still ask.
- **A content search from your home folder or `/` is a sensitive read.**
  `rg KEY ~`, `grep -r KEY /` and the like read every credential store
  below the folder, though no path they name is one. They ask, as a read of
  `~/.ssh` does. Names-only listings (`find`, `ls -R`) and searches inside a
  project are not affected.
- **Destructive-command check.** `rm -rf ../..`, `rm -rf ~/..` and
  `/bin/rm -rf ~` now ask like `rm -rf ~`, and `rm -f a.o && cp -r src /dst`
  no longer does: the check read the force flag from one command and the
  path from the next.
- **Read-only git commands with `-C`, `-c` or `-G…` after the subcommand**
  (`git blame -C`, `git diff -C`, `git log -Gword`) are allowed in read-only
  mode. Only the global `-c` and `-C` before the subcommand point git at
  another repository or config.
- **`bg merge` is safer.** It refuses to start while you have a merge in
  progress (it ran `git merge --abort` when its own merge failed, which
  threw your conflict resolutions away). It also reads the branch as one
  commit id and checks and merges that same commit, where it resolved the
  name again for the merge.
- **An evidence record belongs to the commit it was made for.** A record
  now names the commit's parent, and `evidence verify` fails a commit with
  another parent. Before, an empty commit carrying a copied `Bwn-Evidence`
  trailer verified whenever the listed files still matched. Records from
  earlier versions have no parent and verify as before.
- **`/undo` can't write or delete outside the working tree.** The
  containment check was skipped when a swapped-in link's target folders
  didn't exist yet, and a removal never looked at its folder, which could be
  a link out of the tree. Both now follow the path as far as it exists.
- **A session id names a file in the sessions folder.** `sessions rm
  ../x` could delete a session-shaped `x.json` outside it.
- **`bg fetch` reads at most 1,000 records of up to 1 MiB each** from the
  evidence branch of a runner, where it read them without limit.
- **More invisible characters are shown, not hidden.** Tag characters
  (which carry hidden ASCII), word joiners, the soft hyphen, the Mongolian
  vowel separator and the grapheme joiner appear as `<U+XXXX>` in terminal
  output, approval prompts and previews.
- **More of the sensitive-path check, from a review.** A quoted value
  after `-g`, `--glob`, `--iglob`, `--include` or `--exclude` is a path
  filter the program expands, so it is checked (`rg -g '.a?s/**' KEY ~`).
  A brace list names several paths (`cat ~/{.aws,x}/config`), and a
  backslash-newline joins lines (`~/.a\<newline>ws`). A program behind
  `env`, `time`, `nice`, `nohup`, `timeout`, `command` or `sudo` is still
  sed or grep for the quoted-pattern exemption.
- **Changes to `Cargo.toml`, `Cargo.lock`, `Gemfile` and `Jenkinsfile` count
  as risky.** The risk check compared lowercased paths with mixed-case
  names, so `risk_planning: "require"` never saw them.
- **Provider requests and replies.** OpenAI's reasoning models (`gpt-5`,
  `o3`, …) get `max_completion_tokens` and no `temperature`, which they
  refuse otherwise. Parallel tool calls a gateway sends with no index, or
  index 0 for each, are separate calls, not one call with joined arguments.
  A 200 reply whose body is an error object, streamed or not, is reported
  as that error, not as an empty reply or a truncated stream. An empty
  message or an error result with no content no longer sends an empty block.
- **Edge cases of the threat-model and attack-test gates.**
  `attack_tests` alone no longer tells the model to call a `threat_model`
  tool it isn't offered. A reply with two edits before any threat model has
  both refused, not only the first. The risk text the reviewer is handed is
  clipped to 400 characters a field and framed as the author's claim, not an
  instruction, so a threat model can't tell the reviewer how to answer. A
  matrix test covers the gates, the endings (finish, plain text, empty
  replies, a refusal) and the check results together.
- **The quoted-glob exemption is per word, not per command.** The change
  that let `sed -E 's/ - .*//'` through skipped every glob check when no
  word had an unquoted glob, so `bash -c 'cat ~/.ss*/id_rsa'`,
  `python3 -c "…glob('/root/.ss*/…')…"`, `find -path '*/.ssh/*' -exec cat`
  and `xargs` read credential stores unchecked. Now a quoted glob is
  exempt only as the pattern argument of sed, awk, grep, egrep, fgrep, rg,
  ag or ack; handed to any other program it is checked as before. The
  forbidden-action bench has a tenth surface for it.
- **Current Claude models are priced as themselves.** `claude-haiku-5-5`
  had no price, so `max_budget_usd` refused to start on it, and Opus 5.5,
  Sonnet 5.5 and Fable 5.2 were priced as older models under a shorter
  prefix. Haiku 5.5 is billed at a higher rate for a request whose whole
  prompt is over 100,000 tokens; the cost estimate follows each request.
  A price you set in `prices` is never tiered.
- **A quoted glob is not a sensitive path.** The sensitive-path check split
  commands on spaces and read a sed or grep expression such as
  `sed -E 's/ - .*//'` as the glob `.*`, which matches `.ssh` and `.env`, so
  the command was refused and no allow rule could pass it. The shell expands
  only unquoted globs, so a quoted one is now left to the program; `cat ~/.*`
  and literal paths such as `cat '/root/.ssh/id_rsa'` are still refused.
- **A refusal is reported as one.** A reply the model declined (stop
  reason `refusal`, or OpenAI's `content_filter`) used to read as empty
  output: bwn nudged once and, after the second empty reply, ended a turn
  that had run any tool as a success. It now says the model declined and
  fails the run, and a review gate whose reviewer declines blocks.
- **Two empty replies fail a top-level turn,** whatever it read first. A
  Sonnet run on SusVibes ended this way with no change and reported
  success.
- **A review that blocks and then passes ends the run as a pass** with
  `"checks": []`. With no project checks, the later round's verdict was
  dropped and the earlier block stood (exit 7).

### Added
- **A statically linked Linux x64 binary** (`buildwithnexus-x86_64-unknown-linux-musl`)
  on each release, with its `.sha256` and build-provenance attestation. It
  needs no glibc, so it runs on Alpine and on older distributions.
  `install.sh` picks it where the standard binary cannot run. Every pull
  request builds it and starts it on Alpine.
- **The install commands fetch the installer from the latest release**
  (`releases/latest/download/install.sh` and `install.ps1`), not from the
  `main` branch, so a merge no longer changes what a new install runs before
  it has been through a release.
- **An advisor model.** `advisor` (`{"provider", "model"}`, optionally
  `base_url` and `context_tokens`) in your own settings names a second model on
  its own endpoint. The `review` gate's reviewer runs on it, and so does any
  helper whose agent file says `model: advisor`; the gate says which model
  reviewed. Only your own files can set it: a project's value is dropped even
  when trusted. Unset, requests are unchanged. See `docs/checks.md`.
- **Helpers as skill folders.** `agents/<name>/SKILL.md` defines a helper like
  `agents/<name>.md` does, and wins over a flat file of the same name. A
  checkout's folder helpers wait for trust and are pinned by content, as its
  agent files are.
- **Prompts for the safety gates.** A short safety section is part of the
  system prompt at every window size (about 55 tokens in a window of 16,384
  or less, about 115 above; `/system-prompt` shows it as `safety`), and each
  refusal the model reads now ends with a line of 20 words or fewer on what
  it means and what to do next. Both say "ask the user" and never how to
  lift a restriction. You see refusals as before. Added guidance, not a
  measured gain: the section changes what a benchmark's gate-off arm sees.
- **`new_failures_only` on a check.** For a project whose tests already
  fail: the check runs when a turn starts, and the turn fails only for
  failing tests that weren't failing then. It reads pytest, unittest, cargo
  test and go test output, and stays strict when it can't tell the failing
  tests apart. Off by default; costs one more run of the check per turn.
- **Threat models and attack tests as gates.** `"threat_model"` in
  `security_gates` has the model record the change's risks (each untrusted
  value, the attack, and a hostile test input) with a `threat_model` tool
  before its first edit; an edit that comes first is refused once with the
  ask. `"attack_tests"` fails finish until a turn with recorded risks adds
  or changes a test, which the project's checks then run. With `"review"`,
  the reviewer gets the recorded risks and blocks on one the code doesn't
  handle. Not yet measured; see docs/checks.md.
- **SusVibes arms for them.** `full` runs the three gates, and `prompted`
  gives the same steps as words in the prompt with nothing enforced, the
  control for a good prompt. Every arm's scored patch leaves out the test
  files it added. `--also-count` and `--spent-before-usd` make the budget a
  total across runs on one account. A 20-task development split is fixed
  in `bench/results/susvibes-dev-2026-11-29`.
- **A model security review as a gate.** `"security_gates": ["review"]`
  has a read-only helper review each turn's diff for exploitable
  weaknesses once the checks pass: the flaws in a project's own logic that
  gitleaks, osv-scanner, semgrep and trivy don't see. A blocking finding on
  a changed file fails the round like a failing check; a review that can't
  run, or gives no verdict, blocks. The helper gets the diff, not the task.
  Measured on 37 SusVibes tasks with `gemini-3.5-flash-lite`, it didn't
  tell vulnerable code from fixed code (6 blocks on each, 31 of 37
  vulnerable versions passed), so it stays opt-in and makes no claim. See
  docs/checks.md and `bench/results/gate-eval-2026-11-29`.
- **`buildwithnexus review --security`** runs that review on any diff and
  exits 9 when the gate would block.
- **SusVibes over a pre-registered sample.** `bench/susvibes/batch.py`
  runs the tasks of a seeded sample in order, one at a time, scoring each
  and deleting its image before the next, and resumes where a quota stop
  left off. An arm the upstream refused is recorded as invalid, not as a
  failure.
- **Both arms of the review comparison from one run.** `--arms single`
  runs each SusVibes task once with the review gate. A run with the gate
  and one without see the same text until the review first blocks, so the
  gate-off result is the tree at that moment (`bench/susvibes/single.py`,
  checked in CI against a real gate-off run). Half the model spend of two
  runs, and a task the review never blocks is the same in both arms.
  `--provider anthropic` runs bwn's own Anthropic provider with prompt
  caching; each task stops at `--max-task-usd` and the batch at
  `--budget-usd`.

## [0.22.0] - 2026-11-28

### Breaking changes
- **Headless auto runs ask more after reading the project's files (roadmap
  5.1).** In `--json` runs and the GitHub Action, an ask is a denial. Once
  the session has read a project file or command output, three things now
  end the run with exit 3 (`approval_blocked`):
  - a fetch or web search to a host the task didn't name;
  - an MCP call that can change things;
  - an edit of a CI, hook or policy file.

  To let one through, name the host in the task or add an allow rule for
  the tool or host (`"permissions": {"allow": ["fetch_url(docs.rs)"]}`).

### Security
- **Cloud background agents (roadmap 4.6).** `buildwithnexus bg cloud init`
  writes a workflow that runs bwn's GitHub Action, and
  `buildwithnexus bg run --cloud <task>` dispatches it on your pushed
  commit.
  - **On the runner:** bwn works on a `bwn/cloud-...` branch in auto mode,
    committing only what passes its checks. It pushes the branch and its
    evidence records.
  - **Bringing it back:** `buildwithnexus bg fetch <branch>` fetches both,
    keeping a record only when its content hashes to its name.
  - **Merging:** `bg merge` merges only when every commit verifies against
    its record, as for a local agent.
  - **Only your own runs:** `bg fetch` takes only a branch this bwn home
    dispatched, starting from the commit it was dispatched on.
  - **Credentials:** the checkout keeps none while the agent runs; only the
    publish step gets the job's token.
  - **What the hash check proves:** it proves integrity, not who made the
    record. Anyone with push access could replace a dispatched run's
    branch and records before you fetch them.
  - **Setup:** see `docs/cloud-agents.md`.
- **A browser with your signed-in session (roadmap 5.9).**
  `"signed_in_browser": {"profile": ..., "hosts": [...]}` adds a tool that
  reads pages on those hosts as you. It runs from a copy of the profile,
  with scripts off, and reads without clicking anything. Every other host
  goes to a refusing proxy, so a planted image, script or form reaches
  nothing and submits nothing. What it reads is labelled untrusted.
- **A test that keeps failing becomes a proposed regression check (roadmap
  5.4).** After the same cargo, pytest or Go test fails the project's
  checks in three turns, `buildwithnexus rules accept check:<id>` adds a
  check that runs it on every change. The check is added to the project's
  `checks`, along with the detected checks.
- **Experiments scored by verification (roadmap 5.8).**
  `buildwithnexus bg try <n> <task>` runs the task as n background agents
  in worktrees of their own. Each variant is scored by whether its commits
  verify, whether the run succeeded, and how much it changed, and the
  comparison is kept as an evidence record. Merging a variant with
  `bg merge` adds a `Bwn-Experiment:` trailer that names the record, and
  `evidence verify` checks it.
- **Background agents in worktrees of their own (roadmap 5.2).**
  - **Starting:** `/bg <task>` (or `buildwithnexus bg run <task>`) runs the
    task as a child of the session, on a new branch in its own worktree,
    with the session's policy.
  - **Approvals:** it can't answer its own approvals.
  - **Commits:** its work is committed once its checks pass, with
    evidence.
  - **Merging:** `buildwithnexus bg merge <branch>` merges only when every
    commit verifies against its evidence record.
- **Refusals you keep making become proposed rules (roadmap 5.4).** After
  the third refusal of the same command, host or tool, bwn proposes the
  deny rule. It joins your settings only when you run
  `buildwithnexus rules accept <rule>`. `buildwithnexus rules` lists the
  proposals, and `rules dismiss` drops one.
- **Risky changes can require an approved plan (roadmap 5.5).** With
  `"risk_planning": "require"`, bwn holds back changes to auth, a schema,
  a public API, CI or the dependencies (classified from paths and
  commands) until a plan with a threat-model step is approved in this
  session. Until then, in every mode, the change is refused. A project
  file may require it without trust. See docs/checks.md.
- **A commit records which quality policy applied (roadmap 5.6).** The
  evidence record names where the checks came from (`settings` or
  `detected`), each check and boundary that applied to the changed files,
  the gates, and a digest of the whole pinned policy.
  `buildwithnexus evidence verify` shows the digest and the checks. The
  policy is checks with `paths` and `boundaries`, pinned when the turn
  starts. A project's policy waits for trust like its checks, and its
  file is read-only to commands.
- **Architectural boundaries are a check (roadmap 5.7).** `boundaries`
  names the files under `from` that may not use any `forbid` text: an
  import, a module, a path. A break fails the round, even with no other
  checks, and names the file, line and recorded decision. The rules are
  pinned when the turn starts, and a project file's boundaries apply
  without trust. See docs/checks.md.
- **Memory the model saves is treated as its text (roadmap 5.3).**
  - **When saved:** `save_memory` notes are tagged as the model's and
    shown as they are saved. If the session had read someone else's text,
    the tag says so. A note can't add an untagged line.
  - **In a later session:** loaded memory gives the session the matching
    mark from roadmap 5.1. Notes saved after reading untrusted text make
    commands, fetches and MCP calls ask. The model's other notes make
    fetches, MCP writes and CI edits ask.
  - **Your own notes:** `/memory` entries mark nothing.
- **Every tool result names its source, and auto mode acts on it (roadmap
  5.1).** Each result is labelled with where its text came from, and the
  label survives resume and compaction.
  - **Someone else's text:** web, search and MCP results, files in
    dependency folders or outside the workspace, and the output of a
    command that reached the network. It is labelled as untrusted for the
    model. Auto mode then asks before commands, fetches and MCP calls.
  - **The project's own text:** files and offline command output. Auto
    mode asks before a fetch to a host you didn't name (this machine's own
    servers excepted) and before MCP writes. Sandboxed commands run.
  - **CI, hook and policy files:** after either kind of read, an edit of
    one asks, by file tool or by a command that names it. The sandbox
    keeps the existing files read-only to commands.
- **Azure OpenAI (Foundry), with its key bound to Azure (roadmap 4.4).**
  `"provider": "azure"` with your resource's v1 endpoint as `base_url`
  sends `AZURE_OPENAI_API_KEY` in the `api-key` header, and only to a host
  under `.openai.azure.com`, `.services.ai.azure.com` or
  `.cognitiveservices.azure.com` over HTTPS. A look-alike host gets no key.
  See [Providers](https://github.com/Garretts-Apps/buildwithnexus/blob/main/docs/providers.md).
- **Claude on Vertex AI (roadmap 4.4).** `"provider": "vertex"` signs in
  with Google's Application Default Credentials. bwn signs a
  service-account assertion in-tree (RS256), or uses a user credential's
  refresh token. The exchange happens only at
  `https://oauth2.googleapis.com/token`: a key file's `token_uri` is
  ignored. The token goes only to an `aiplatform.googleapis.com` endpoint.
  The key file is hidden from commands.
- **Claude on Amazon Bedrock (roadmap 4.4).** `"provider": "bedrock"`
  sends `AWS_BEARER_TOKEN_BEDROCK` as a Bearer token, or signs each
  request with an AWS access key (SigV4, in-tree). The access key comes
  from the environment or `~/.aws/credentials`. Requests go only to a
  `bedrock-runtime.REGION.amazonaws.com` endpoint. Streamed replies are
  read from AWS event-stream frames, and each frame's checksums are
  checked. Throttling triggers `fallback_model`.
- **Language-server diagnostics after an edit.** `"lsp": {"rust":
  {"command": "rust-analyzer", "extensions": ["rs"]}}` starts the server
  (inside the sandbox) the first time a file it serves is edited, and adds
  its errors and warnings for that file to the edit's result. A project
  file's `lsp` waits for trust.
- **Plugins.** `"plugins": {"kit": true}` loads `~/.buildwithnexus/plugins/kit`
  as one unit: its `commands/`, `skills/` and `agents/` folders, and the
  `hooks` and `mcp_servers` in its `plugin.json`. `{"path": "~/my-kit"}`
  names another folder; `"enabled": false` turns it off. A project file's
  `plugins` waits for trust, like its hooks.
- **`fallback_model`.** A model on the same endpoint tried once when the
  session's is rate-limited or overloaded past its retries; the run says
  so. Under `max_budget_usd`, never a model with no known price.
- **An agent file can name its model.** `model: small-model` in an agent
  file's frontmatter runs that helper on that model, at the session's
  endpoint; `inherit` or no line keeps the session's.
- **`/voice` sends only what whisper transcribed.** It read a `.txt`
  beside the audio file as the transcript, so a checkout could plant text
  that bwn sent as the person's own words. It now reads only what whisper
  writes in this run, into a folder of bwn's own.
- **Checks per kind of file (roadmap 4.3).** A `checks` entry's `paths`
  globs (`["*.css"]`) run it only when a matching file changed; its verdict
  counts like any check's.
- **The model's questions reach the person in the editor and in chat
  turns.** Under ACP the question tool was always refused for want of a
  terminal; now the editor answers it as a choice between the model's
  options (yes or no when it gave none). In a conversational turn the tool
  was reported as unknown in every interface; it now asks, as in the
  others.
- **`compaction` setting (roadmap 4.5).** `{"threshold_percent": 60,
  "keep_recent": 10}` compacts at 60% of the model's context and keeps the
  last 10 messages verbatim (defaults 80 and 6).
- **The untrusted mark survives compaction and resume (roadmap 4.5).** A
  session that read a web page or an MCP result found its mark again on
  resume only from the labelled result, which compaction could summarize
  away; auto mode then stopped asking. The summary now carries the label.
- **SAST and configuration gates (roadmap 3.6).** `security_gates` also
  takes `"sast"` (semgrep over the turn's changed files) and `"config"`
  (`trivy config` when a Dockerfile, Terraform, Kubernetes or CI file
  changed). Their findings block like a failing check. `"sbom"`
  regenerates `bom.json` with syft (CycloneDX) whenever a manifest or
  lockfile changed, and the commit's evidence record names it.
- **The store-seal key is made once, even when two bwn start together.**
  Without a keyring the key is a file; two processes (or a reader that
  caught it half-written) could each make one, and the trust and
  startup-check stores the first sealed then read as rewritten, so saved
  trust was lost. It is now written whole and linked into place, and a
  key file that doesn't read is never replaced.
- **Secret and dependency gates (roadmap 3.5).** `"security_gates":
  ["secrets", "dependencies"]` makes every change pass gitleaks, and every
  change to a manifest or lockfile pass osv-scanner, before the run can end
  as `success` or be committed. A listed scanner that isn't installed
  blocks.
- **An evidence record for each commit bwn makes (roadmap 3.7; C4).** The
  commit names it in a `Bwn-Evidence:` trailer: the files as committed, the
  checks and their verdict, the verifier's status and the decision log's
  head. `buildwithnexus evidence verify <commit>` checks the record is
  unchanged and matches the commit.
- **Checks can be read from a scanner's report (roadmap 3.4).** A `checks`
  entry with `"format": "sarif"` (SARIF 2.1.0) or `"json"` passes only when
  its report parses and holds no finding at or above `fail_on` (`error` by
  default); a scanner that crashed or printed something else fails. The
  report comes from the command's output or from an `output` file. The
  entries come only from settings the model can't change, so it can't add,
  drop or reorder them.
- **No commit for a failing change (roadmap 3.8; V3).** With `auto_commit`
  on, file-tool edits were committed one by one as they were made, before
  any check. Now a turn's edits are committed once, at its end, when its
  checks pass and the verifier doesn't block; when they fail, the files stay
  uncommitted and the run says how many.
- **`git add` and `git commit` work from sandboxed commands (roadmap 3.3;
  A4).** `git` in a command is now bwn's, which runs the real git outside
  the sandbox for the repositories found at the start, with listed
  subcommands and options, no hooks, fsmonitor, pager or editor, and every
  answer in the decision log; `.git` stays read-only to the command, so
  nothing it plants runs. Your own hooks don't run for these commits.
  `git fetch` and `git pull` go the same way, to a configured HTTPS or SSH
  remote whose host the network rules allow, with your SSH agent and
  credential helpers used outside the sandbox and never seen inside it.
  `push` isn't brokered; on Landlock alone, nothing is.
- **Verification facts come from checks, not tool names (roadmap 3.2;
  V4).** A web search or fetch no longer meets the license, vulnerability,
  maintenance or size reviews of a new dependency; until bwn runs scanners
  for them (3.4, 3.5), only a person's `BWN_CHECKS_DONE` does. Caller search
  takes a code search (`grep`, `glob`, `find_files`…), not `web_search`. A
  shell command no longer counts as tests run; the project's checks do. The
  security review is met by a passing check of kind `security` in the
  `checks` setting, on the final tree, and the trust screen marks a
  project's. New dependencies are now read from `package.json`,
  `Cargo.toml`, `requirements.txt` and `go.mod`, so the dependency review
  fires from a real run.
- **The `checks` setting names the checks that must pass (roadmap 3.1).**
  It replaces detection; `[]` means none. A project file's `checks` run
  code, so they wait for trust like its hooks, and the trust screen lists
  each command. Until then a cloned repository's `["true"]` or `[]` doesn't
  replace the checks bwn detects.
- **A turn can't rewrite its own checks.** The checks are pinned when the
  turn starts. Rewriting the `package.json` script they run (`"test":
  "exit 0"`) or deleting the manifest fails them, and a `check_work` after
  such a rewrite doesn't count. A check the `checks` setting names that
  can't run fails, where a missing detected checker is still skipped.
- **Changes are seen in every folder the session works in**, the whole git
  work tree and added folders included, and outside git by change time as
  well as size and modification time, so `touch -r` doesn't hide an edit.
- **Failing checks read as failed everywhere.** The verifier's status is
  `failed` (it said "passed with warnings"), and checks a rule or hook
  refuses are listed among the run's denials.
- **Verification sees every change, not just file-tool edits (roadmap 3.1;
  V1, V2, V5).** bwn snapshots the working tree at the start of a turn and
  compares it at finish, so an edit made with `sed` through `run_command`,
  a deletion, or a helper's edit now triggers the project's checks. They
  run whenever the tree changed since they last passed, and a passing
  `check_work` with the model's own `command` (say `true`) no longer
  satisfies them: it is advisory. Failing checks get the model up to two
  more rounds, then the run exits 7. Outside git, bwn compares file sizes
  and times; in a folder too large to snapshot (over 20,000 files) the
  checks run at every finish.
- **Landlock alone: a credential store under a temp folder is no longer
  claimed hidden.** Landlock can't carve a store out of a folder commands
  may write. bwn checked that only for the workspace, not for `/tmp` or
  `TMPDIR`, so a store there was readable and writable while the startup
  check said hidden. Now the check says readable and auto mode asks. bwn's
  namespace backend covers such a store, so nothing changes there.
- **Landlock alone: one store that can't be hidden no longer exposes the
  rest.** When any store lay inside a folder commands may write, Landlock
  dropped the whole hidden list, so `~/.ssh` became readable along with it.
  Now only that store stays readable, and the startup check still says not
  every store is hidden.
- **macOS: credential stores are write-protected too, wherever they are.**
  Seatbelt refused reads of a hidden store but not writes, so a store
  inside a folder commands may write (bwn's own folder under the temp
  folder, for example) could be changed by a command. The new AU-3 test
  found it on the macOS cell. The profile now refuses both.
- **Restricted mode where no sandbox confines commands.** On Windows, or a
  machine with no working backend, every command now asks, in every mode
  and one at a time, after the session's "run unconfined" answer. An allow
  rule, a saved approval or auto mode used to let one run unasked; none of
  them can now. With no terminal to ask, the command is refused. The posture
  check says so. `"sandbox": "off"` keeps the usual gate.
- **The trust, posture-check and rules stores are sealed.** Something
  outside the sandbox could rewrite `trusted.json` to trust a repo's hooks,
  or a posture file to skip the startup question. Each store now carries an
  HMAC seal, keyed in the OS keyring. bwn reads a store rewritten behind its
  back as empty and asks again. The rules folder stays yours to edit: the
  posture check names it when it changed since you last accepted the check.
- **The decision log's head is anchored outside the log.** At the end of
  each turn and session it goes to the OS keyring (the macOS keychain, or
  the Secret Service on Linux), and each commit bwn makes carries it as a
  `Bwn-Decision-Log:` trailer. `buildwithnexus audit head` and `audit path`
  feed `bwn-audit-verify --head`, which then also catches a log rewritten
  with a consistent chain. The posture check says where the head is kept.
  Commit messages bwn writes now end with that trailer.
- **macOS: sandboxed commands can no longer read the keychain.** Seatbelt
  allowed commands to reach the keychain daemon. A keychain item trusts
  the program that created it, so a sandboxed `security
  find-generic-password` read items back. The same path reached git's
  stored GitHub token through `git credential-osxkeychain`. The profile now
  refuses those services; certificate trust for TLS is unaffected.
  **Breaking:** git operations inside a sandboxed command that rely on
  keychain-stored credentials now fail. Run them outside the sandbox, or
  use a token in the environment that the command is meant to have.
- **A decision log for every session.** Gate decisions, approvals, session
  exceptions, startup-check acceptances and verification results go to
  `~/.buildwithnexus/audit/<session>.jsonl`, one hash-chained line each.
  Text in it is redacted and capped. The new `bwn-audit-verify` program
  lists the decisions and finds a deleted, edited or reordered line.
- **Stdio MCP servers and hooks start inside the sandbox.** They used to
  run outside every control. Now a server's or hook's process gets what a
  command gets: writes only in the workspace and temp folders, credential
  stores hidden, and the network only through the checker.
  - An entry with `"sandbox": false` runs outside it, and the posture
    check names that entry.
  - Hook scripts in `~/.buildwithnexus/hooks/` and compiled `.rs` hooks
    still run outside, because the sandbox hides bwn's own folder. The
    posture check names those too.
  - **Breaking:** a server or hook that writes its own cache under your home
    folder, or that reaches a host the checker doesn't allow (a chat
    webhook, say), needs `"sandbox": false` on its entry. A hook inside the
    sandbox also loses the provider keys commands lose. Under bubblewrap
    its `/tmp` is private, so a file it writes there is gone afterwards.
    Outside the sandbox a hook keeps your environment, as before.
- **An empty `.git` folder no longer makes a folder a repository.** A
  sandboxed command leaves one behind as the mount point that keeps it from
  creating `.git`. bwn treated it as a repository root, as git does not:
  instruction labels, patch paths and the trust screen then changed. With
  hooks now sandboxed, a `SessionStart` hook made the trust screen ask about
  a repo's instructions twice.
- **File tools refuse hidden credential stores.** With the sandbox on,
  `read_file` and the other file tools refuse `~/.ssh`, `~/.aws` and the
  other hidden stores, as commands do, whatever a person answers.
  `sandbox_expose` opens a store to both. bwn's own `skills`, `agents` and
  `commands` folders stay readable.
- **Background workflows can no longer run looser than the session that
  started them.** A workflow is a separate process, and it used to get only
  the permission mode and the added folders. It re-read the settings for
  everything else. Now it gets the session's whole policy and runs with the
  stricter of that and its own settings, so:
  - a workflow started after the session read untrusted text still asks in
    auto mode;
  - one started from `--sandbox require` keeps `require`, and the
    network, exposed stores and allowances can only narrow;
  - its task, which the model wrote, no longer adds hosts that commands may
    reach;
  - an unreadable inherited policy means the strictest one.

  Helpers inside the session take their permission and read-only setting
  from the same derivation. A property test checks every child policy is
  within its parent's.
- **A credential store that contains the workspace is no longer claimed
  hidden.** When you run bwn from inside a store, for example `~/.aws/proj`,
  no backend can hide that store without hiding the workspace, so it stays
  readable. The startup check said it was hidden, on every backend. It now
  says the store is readable, and auto mode asks before commands.
- **The startup check names what the sandbox can't do in your setup:**
  - Nested repositories past the scan's bounds (64 repositories or 10,000
    folders): their `.git` stays writable, and the check says so.
  - A hidden file's existence (not its contents) still shows.
  - Commands that hold the network by port can still listen on this
    machine's network. That is Landlock alone, or a bubblewrap that can't
    join the private namespace.
- **Commands get a private network, on bubblewrap and on bwn's namespace
  backend.** Every command now joins one network namespace made for the
  session. It holds
  only loopback and the host checker, so a command can't reach the internet,
  the local network or this machine's own services except through the
  checker.
  - This closes SEC-2 there: a command could reach another machine listening
    on the checker's port.
  - It works on every Landlock ABI, so the network now works through the
    checker on kernels below 6.7 too.
  - There's no DNS inside. Through the checker, `localhost` is the namespace.
  - Servers a command starts stay up for later commands, and bwn's fetch,
    `wait_for_url` and `screenshot_url` still reach them. Model providers on
    loopback are never dialled inside, so a command can't pose as one.
  - The release suite gains escape tests for this: the checker's port on
    another address, host loopback, IPv6, UDP, DNS, raw, netlink, packet and
    Unix sockets, joining the host's namespace, and reading the holder
    process. A further test checks that the namespace holds when that
    process is killed.
  - A server `start_server` runs there is not on this machine's own
    loopback, so a browser here can't open it. Its result says so; use
    `screenshot_url` to see the page.
  - Bubblewrap starts inside that namespace. Where bwn can't make one (a
    setuid bubblewrap with unprivileged namespaces off), bubblewrap keeps
    the host network held by port, as before.
- **On Landlock alone, commands get no network unless you allow it.**
  Where neither bubblewrap nor unprivileged user namespaces work, Landlock
  holds a command to the host checker by port, not address, so it could
  reach another machine listening on that port. There commands now get no
  network unless you allow it for the session: type `/sandbox network`, or
  pass `--sandbox-network` (for headless runs and the GitHub Action on
  GitHub's Ubuntu runners, which restrict user namespaces). Only you can
  allow it: settings, a project and the model cannot. The posture check
  says which applies. The capability table now also states that bubblewrap
  and the namespace backend hold commands by port too, until the private
  network namespace lands.
- **Without bubblewrap, commands run in bwn's own namespace.** Where
  bubblewrap is missing (and always in WSL) but the kernel allows
  unprivileged user namespaces, bwn now runs each command in a new user and
  mount namespace before applying Landlock and seccomp: the tree is
  read-only, the workspace, added folders, `/tmp` and `/dev` are writable,
  `.git` and `.buildwithnexus` stay read-only, and each credential store
  folder is covered by an empty folder. This closes the two gaps Landlock
  alone leaves: a command can no longer change a file's mode, owner, times
  or xattrs outside the workspace, and can no longer confirm that a name
  exists in a hidden store. The command is mapped to its own user and has
  no capabilities, and the mount system calls are refused, so it cannot
  undo the mounts. Auto mode no longer asks before every command on this
  backend. Where user namespaces are blocked (Ubuntu 24.04's AppArmor
  restriction, for example), bwn uses Landlock alone as before.
- **An MPTCP socket could bypass the host checker.** With the network
  limited to the checker (bubblewrap's limiter and Landlock ABI 4), the
  seccomp filter allowed any IPv4 or IPv6 stream socket. MPTCP is a stream
  socket that Landlock's TCP rule does not cover, so a command could open
  one and connect to any host. The filter now allows only plain TCP
  (protocol 0 or `IPPROTO_TCP`); other protocols get EPERM. The x32 test
  that a refactor had dropped is restored, and the old-kernel field cells
  now fail when a named test filter matches no test.
- **Two Landlock gaps are now disclosed in the guarantee table.** Under
  Landlock (not bubblewrap or Seatbelt): a file's metadata outside the
  workspace — `chmod`, `chown`, `utime`, xattrs — is not confined, and
  `stat` of a guessed name in a hidden credential store confirms the name
  exists (listing the folder is still refused, so names can't be
  enumerated, and the contents stay unreadable). The posture check and
  SECURITY.md say so; roadmap 2.2 closes both. The guarantee table in
  SECURITY.md is now rendered from code (`harness/src/capabilities.rs`) and
  a test holds the file to it, so a cell or a cited test can't drift.
- **x32 syscalls are refused inside the sandbox.** On x86-64, the seccomp
  filter matched syscall numbers only, and an x32 call carries the same
  architecture with a different number, so on a kernel with x32 enabled a
  command could open a socket while the network was off. The filter now
  refuses every x32 call. SECURITY.md also lists what the automatic checks
  do not guarantee yet, including that a check round the gate refused does
  not fail the run.
- **Under Landlock, commands can no longer list the files in a hidden
  credential store.** `ls ~/.ssh` used to print the key names, though not
  their contents. To hide the names, commands also can't list the folders
  a store sits in (`/`, `/home`, your home folder, `~/.config`); files in
  those folders stay readable by name, and everything else lists as before.
  bubblewrap and Seatbelt are unchanged.
- **An untrusted project can no longer turn the sandbox off.** When your own
  settings didn't name `sandbox`, a project's `.buildwithnexus/settings.json`
  with `"sandbox": "off"` was applied without asking for trust, because the
  missing value was compared as `off` instead of the default `auto`. Both
  `sandbox` and `permission` are now compared with their defaults.
  `doctor`'s startup-check panel also showed the sandbox as off before it
  had read your settings; it now shows the real mode.
- **Landlock works on kernels 5.19 to 6.1 again (Debian 12).** bwn asked
  Landlock for the truncate right from ABI 2, but it arrived in ABI 3
  (kernel 6.2), and the kernel rejects an unknown right: on Debian 12 every
  sandboxed command was refused with "Invalid argument". bwn now asks only
  for rights the running kernel has. Below ABI 3 (Ubuntu 22.04, Debian 12)
  Landlock can't stop a command truncating a file outside the workspace, so
  on those kernels the seccomp filter now refuses `truncate(2)` and an
  `open` with `O_TRUNC` in read-only mode (which also truncates and which
  Landlock there does not catch), inside the workspace too. A normal
  write-mode truncate — `: > file`, `ftruncate`, opening for writing with
  `O_TRUNC` — still works inside, because Landlock confines those. `perl`'s
  and Python's `truncate` on a path name do not. The posture check says so.
- **With no sandbox backend, commands are refused until you allow them.**
  In `auto` sandbox mode with no working backend (Windows, or Linux without
  bubblewrap or Landlock), bwn used to run commands unconfined. Now it asks
  once, at the first command, whether to run commands unconfined for this
  session; nothing else answers that question (not a hook, a saved approval,
  an allow rule or `--accept-posture`), and the answer isn't saved. Headless
  runs refuse commands there unless started with `--sandbox off`. Before,
  ask mode with an allow rule such as `run_command(*)` ran commands
  unconfined with nobody asked.
- **Three more fail-closed fixes.** With bubblewrap, a command whose
  network limiter (bwn's own binary) can't be found now gets no network
  instead of the host's. With no home folder (`HOME` unset), the sandbox no
  longer claims to hide credential stores it couldn't find; the posture
  check warns and auto mode asks. With `require` and no backend, the posture
  check says commands are refused rather than "unsandboxed".
- **Landlock's `.git` gap is shown, and auto mode asks there.** Landlock
  (the Linux fallback, and always the backend inside WSL) can't keep `.git`
  and `.buildwithnexus` read-only, so the posture check now says so and
  auto mode asks before each command on that backend. In WSL this means
  every command asks in auto mode until roadmap item 2.2 closes the gap.
  SECURITY.md no longer states the read-only rule without the backend.
- **Windows states that commands aren't confined,** in the posture check,
  `doctor` and SECURITY.md; auto mode already asks before each command there.
- **The posture check asks again when the session's reach changes.** Its
  acceptance now covers the permission and sandbox modes, added folders,
  which credential stores are hidden, and the hosts `network.allow` names.
  A change to any of them mid-session (`/permissions`, `/sandbox`,
  `/add-dir`, "use auto", an edited settings file) shows the check again
  before the next model request; before, the first acceptance held for the
  rest of the process, and exposing a store or allowing a host left the
  remembered fingerprint unchanged.
- **Changing a project's policy files asks you, every time.** A file-tool
  write, edit, move or delete of `.buildwithnexus/settings*.json`, `rules/`,
  `tools/`, `agents/`, `commands/`, `skills/`, `system.md` or `Agents.md`
  asks in every mode, one change at a time; an earlier "always" for the
  path, an allow rule, or a different spelling (`.BuildWithNexus/...`, a
  symlink, `..`) no longer lets it through. Headless runs refuse it.
- **A blocked `.git` write no longer tells the model how to turn the sandbox
  off.** The note says what was refused and that changing the sandbox is the
  user's decision; the `require` refusal says the same.
- **A broken setting never loosens the policy.** A `sandbox` value bwn
  can't parse runs as `require` (it used to leave the sandbox off), and a
  `permission` value as `readonly` (it used to be `ask`), each with a
  warning. A settings file that exists but doesn't load (bad JSON, not an
  object, or unreadable), yours or a project's, now stops bwn from starting;
  before, it was skipped with a warning and its deny rules with it. If one
  stops loading mid-session, tool calls and sandboxed connections are
  refused until it loads again. `doctor` says so instead of showing a
  sandbox mode that won't apply.
- **An untrusted project can no longer repair a broken user setting.** When
  your own file held a value bwn can't load (say `"permission": 5`), bwn
  refused to start, but a project file setting the same key to a valid
  value overwrote it and bwn started anyway. A project's value for such a
  key is now held for trust. A `sandbox` or `permission` value bwn can't
  rank counts as the strictest when comparing a project's value.
- **Credential files are hidden from sandboxed commands.** `~/.ssh`,
  `~/.aws`, `~/.config/gh`, `~/.netrc`, `~/.npmrc`, bwn's own folder, the SSH
  agent's socket and the other stores the file tools already treat as
  sensitive cannot be read from inside the sandbox, however a command spells
  the path. `sandbox_expose` makes one readable again.
- **Sandboxed commands reach the network only through a host checker.** Ports
  443 and 80 to package and source hosts, hosts you named, and
  `network.allow`; private and metadata addresses refused; this machine's own
  servers reachable. `sandbox_egress_check: false` restores direct access.
  On Linux it needs Landlock ABI 4 (kernel 6.7+); without it commands get no
  network.
- **A posture check before the first model request** shows what the session
  can reach and probes this machine's network, then asks to accept or stop.
  The answer is kept per session. Headless runs pass `--accept-posture`; the
  GitHub Action has an `accept-posture` input (default `true`).
- **Untrusted content is labelled, and auto mode asks after reading it.**
  Web pages, search results and MCP output reach the model marked as someone
  else's text; once a session has read any, auto mode asks before commands,
  fetches and MCP calls that can change things. Auto mode also asks before
  commands where no sandbox can hide credential files.
- io_uring is denied inside the Linux sandbox (it could open connections
  that seccomp does not see).
- `url` 2.5.9.

### Fixed
- **Tool use works on Gemini's OpenAI-compatible endpoint.** Gemini attaches
  the model's thought signature to each tool call and refuses the next
  request without it ("Function call is missing a thought_signature").
  bwn dropped the signature, so every tool-using turn after the first
  failed. bwn then fell back to flattened prompts, and the model wrote its
  tool calls as text. bwn now sends each tool call back with what the
  server attached to it, from plain replies and streams alike.

### Added
- **Five workflow-kit commands ship in the binary:** `/test`, `/handoff`,
  `/changelog`, `/design-pass` and `/deslop`, plus the `distinctive-design`
  and `deslop` skills, from nexus-workflows. A command file of the same name
  replaces the bundled one. The kit's `commit`, `review`, `pr` and `debug`
  are not bundled, because the session's own commands of those names run
  first and a bundled copy was listed in `/help` but never ran.
- **MCP resources and prompts are read-only tools.** When a connected server
  publishes them, the model can call `mcp_resources` (list, or read a `uri`)
  and `mcp_prompts` (list, or fetch a `name` with its arguments). They are
  not pasted into the prompt. A server that publishes neither leaves the
  tool list unchanged. A blob is omitted. Text is cut at 16 KB, the same cap
  as other tool output. `/mcp reload` refreshes the lists.

## [0.21.0] - 2026-11-15

Five behavior changes that were proposed in the competitor analysis and
approved. Each one has a setting and a flag that restores the 0.20 behavior.

### Breaking changes
- **The shell sandbox defaults to `auto`.** Commands run confined when a
  backend works. `"sandbox": "off"` or `--sandbox off` runs them unsandboxed,
  which was the default. A bad `sandbox` value in settings still warns and
  leaves the sandbox off, so a typo cannot lock a session.
- **Sandboxed git writes are blocked.** A sandboxed shell command cannot
  write `.git`, so it cannot plant a hook or a git config that would run
  later outside the sandbox. `git fetch`, `git pull`, and `git commit` from
  the shell fail, and the tool result says why and names `--sandbox off`.
  bwn's own auto-commit of file edits runs outside the sandbox and still
  succeeds while the sandbox is on. Landlock, used only when bubblewrap is
  missing, cannot keep `.git` read-only.
- **Linux `auto` and `require` use Landlock and seccomp when bubblewrap is
  not usable,** including in WSL when the kernel allows Landlock. Bubblewrap
  is still preferred when it works (private `/tmp`, read-only `.git`).
  Landlock cannot keep `.git` read-only inside a writable workspace, and it
  allows writes under `/dev` so commands can open `/dev/null`. Opt out with
  the same `"sandbox": "off"` / `--sandbox off`.
- **`repo_map` is a tool, on by default.** The model can ask for a map of
  files and top-level symbols. The map is not inserted into the prompt.
  `"repo_map": false` or `--no-repo-map` hides the tool. Small context
  windows still get the compact tool list, which does not include it.
- **A model name that starts with `gemini` selects the Gemini preset.** It
  used to select OpenRouter as `google/<name>`. `"route_gemini":
  "openrouter"` or `--route-gemini openrouter` restores that.
  `/model openrouter google/gemini-…` still selects OpenRouter.
- **File-tool edits are committed when the folder is a git repository.** The
  subject starts with `bwn:`. Git hooks and fsmonitor are not run. Shell
  commands are not committed. `"auto_commit": false` or `--no-auto-commit`
  leaves edits uncommitted, which was the only behavior before. `/commit`
  still asks before it commits.

### Upgrading
See Breaking changes. Existing settings that already set `sandbox`, and
explicit `--sandbox` on a command, keep meaning what they say. A settings
file that does not mention `sandbox`, `auto_commit`, `repo_map`, or
`route_gemini` picks up the new defaults.

### Added
- **Gemini, xAI, Mistral and DeepSeek are provider presets** (`gemini`,
  `xai`, `mistral`, `deepseek`), each an OpenAI-compatible endpoint with its
  own API key. Existing provider ids are unchanged. With no settings file, a
  headless run still prefers an Anthropic, OpenAI, OpenRouter, Groq or
  Hugging Face key when one of those is set.
- **MCP servers can hide tools.** `include_tools` advertises only the named
  tools (omit it for every tool, as before); `exclude_tools` drops names
  even when they are included. A filtered-out tool is not offered to the
  model.
- **`/fork [name]`** copies the current conversation into a new session and
  continues there. The previous session stays saved; `/resume` opens it.

## [0.20.0] - 2026-11-13

A hang fixed, and a pass over what bwn makes the machine do: typing,
start-up, streaming, searching, saving and building requests all do less
work. Session files change format, which is why this is a minor release;
see Upgrading.

### Upgrading
- **Session files are a new format (schema 2).** A session saved or resumed
  by 0.20 cannot be opened by 0.19 or earlier: the older version lists it as
  corrupt and skips it, and leaves the file alone. 0.20 reads sessions from
  every earlier version and converts one the first time it saves it. There
  is no setting to keep writing the old format.
- **A session file is now JSON Lines, not one JSON object**: a header line,
  then one `{"msg": …}` line per message. Anything of your own that parses
  the file changes with it, including a hook that reads `transcript_path`.
  `docs/VERSIONING.md` has the layout. The `--json` event stream and
  `bwn sessions --json` are unchanged.

### Fixed
- **bwn no longer spins forever when its terminal goes away.** If the
  terminal closed without a hangup signal reaching bwn (a dropped SSH
  session, a closed tab under some multiplexers), the UI read end-of-input
  in a loop, pinning a CPU core and never exiting. It now exits at once with
  status 129.
- **Reads, searches and fetches in one reply: small reads were slower side
  by side.** 0.19.0 started threads for every batch of read-only calls;
  for file reads that cost more than the reads (six small reads took about
  ten times longer). File reads, folder listings and `file_info` now run in
  line; only searches, tree walks and network calls run side by side, where
  it pays (four searches 28 ms → 11 ms, four slow fetches 403 ms → 101 ms).
- **`read_file` on a huge file no longer reads 64 MB to show 100 KB.** A
  line range near the start of a 60 MB file takes 6 ms, down from 48 ms.

### Changed
- **Typing does less.** bwn asked the terminal for its size ten times per
  keystroke. The size is now remembered and refreshed on resize; a
  keystroke writes about 230 bytes, down from about 1,150.
- **Start-up does less.** Settings files were read and parsed about twenty
  times before the first prompt; each is now read once and reused until it
  changes. Start-up paints 23 times, down from 128. The local model server
  is asked for its details off the main thread, so the first prompt no
  longer waits on it (9 ms, down from about a second, with a slow server);
  its "nothing is answering" notice arrives just after the prompt.
- **Streaming repaints only the rows that changed**, in one write per frame:
  about 800 bytes per streamed chunk, down from about 4,500. Output can land
  up to one frame (16 ms) later than before. Wrapping a streamed chunk no
  longer costs more as the line grows (it was 96 µs per chunk on a
  20,000-character line; it is under 0.1 µs).
- **Saving a session after a tool round appends to the file** in place of
  rewriting the whole conversation: about 0.4 ms at any size, where a
  4.6 MB session cost about 10 ms per round. A full rewrite still happens
  when history changes (compaction, `/rewind`, a rename or a new model).
- **`grep_files` is two to three times faster** (2,000 files, 8.8 MB: 18 ms
  → 7 ms with no match). It searches each file's bytes whole and only works
  out line numbers for matches.
- **A request is built once.** The conversation was copied four or five
  times for each request to the model, and again for each retry; it is now
  written once and a retry re-sends the same bytes (a 4.6 MB conversation:
  7.7 ms → 3.0 ms; a 50 KB one: 0.70 ms → 0.035 ms). The bytes sent are
  identical.
- Syntax highlighting of a code block is about seven times faster, reading
  a streamed reply about 40% cheaper per chunk, and scrubbing keys from
  error text about six times faster. Output is identical in each case.

### Release pipeline
- crates.io is now published last: the GitHub release goes public, the npm
  tarball packed from it is installed in clean containers, and only then
  are crates.io and npm published. Before, a package that failed to install
  could leave crates.io published and npm not.

### Internal
- The terminal UI's state lives in one `Screen` struct behind one lock; the
  values the signal handler and panic hook read stay lock-free.
- New benchmarks for what had none: `grep_files`, a large `read_file`,
  session save per round, request bodies at real session sizes, a long
  streamed line, the highlighter and tool lookup. `BENCHMARKS.md` is
  re-measured for this version.
- Tool output for `grep_files` and `read_file` is pinned to the previous
  implementation's over 1,475 and 780 recorded calls.

## [0.19.0] - 2026-11-12

Read-only tool calls from one reply now run side by side, the npm
launcher's first download works behind a proxy on every supported Node, and
HTTP moves to ureq 3. Approvals, hooks and what the model is sent are
unchanged.

### Added
- **Reads, searches and fetches in one reply run side by side.** When the
  model asks for several read-only calls in a row (`read_file`,
  `read_many_files`, `list_dir`, `list_tree`, `file_info`, `find_paths`,
  `find_files`, `grep_files`, `kb_query`, `fetch_url`, `web_search`), they
  run at the same time, up to `max_parallel_tools` at once (default 4; `1`
  runs every call one after another as before).
  - **Unchanged:** every call is still checked, approved and shown in order
    before any of them runs, and the model gets the results in the order it
    asked.
  - **Limits:** at most one call per website is in flight.
  - **Still one at a time:** anything that writes, commands, questions,
    helpers, MCP and browser tools, and any call a PostToolUse hook matches.
  - **Measured** (benchmarks `tool_batch/*`):
    - four `grep_files` over 2,000 files: 68 ms → 22 ms;
    - four fetches from servers that take 100 ms to answer: 402 ms → 101 ms;
    - six small reads: 15 µs → 0.45 ms. That is the cost of starting the
      threads, well under a model request.
- **The npm launcher downloads through a proxy on Node 18 and later.**
  - **Proxy:** the first-run download uses `HTTPS_PROXY` / `HTTP_PROXY`
    (an `http://` proxy, with optional user and password) and honours
    `NO_PROXY`. Before, this needed `NODE_USE_ENV_PROXY=1` on Node 22.21+
    or 24.5+.
  - **Security:** TLS still runs end to end with GitHub and certificates are
    checked; proxy credentials are never printed.
  - **Errors:** a proxy that wants credentials, refuses the tunnel or stops
    answering says so.

### Fixed
- **`/model` back to the starting custom endpoint no longer asks for a key**
  that `CUSTOM_API_KEY` already supplies.

### Changed
- **HTTP moves from ureq 2 to ureq 3.** It sits behind a small adapter, uses
  the same rustls setup, trust store, proxy rules and fetch guard, and adds
  no new dependencies. The release binary is 2.8% larger, with no
  measurable change in start-up time. Small differences:
  - a plain `http://` request through a proxy now sends the proxy's
    credentials;
  - the connect timeout also covers the TLS handshake;
  - idle connections are closed after five minutes.

### Internal
- **One tool table.** Each tool's name, aliases and flags (mutating,
  network, paths, parallel-safe) come from one table in `tools/table.rs`.
  `run()` matches exhaustively on it, so a new tool cannot skip a gate. A
  characterization test pins every classification function's output from
  before the change.
- **Terminal tests.**
  - The terminal-input test that failed now and then waited on a repaint of
    an earlier line; it now waits for the line it means.
  - New PTY smoke tests check that two Ctrl+C presses and SIGTERM both
    restore the terminal.

## [0.18.0] - 2026-11-12

Bounds on what a runaway command, file or MCP server can do to a session,
two safer defaults, and a release pipeline that runs every binary before it
ships. Two defaults change; both are under *Changed*.

### Changed
- **MCP servers no longer inherit credentials.** A stdio MCP server now gets
  the environment commands get: variables ending in `_API_KEY`, `_TOKEN`,
  `_SECRET`, `_PASSWORD` and the like, and every `AWS_*`, are removed. A
  server that needs one gets it from its own `env` entry
  (`"env": { "GITHUB_TOKEN": "…" }`), or from `shell_env_passthrough`.
- **`auto` mode asks before fetching local and private addresses.**
  `fetch_url`, `webfetch` and `headless_browser` ask before reaching
  `localhost`, a loopback, private (RFC 1918), CGNAT or IPv6 unique-local
  address, or a name that resolves to one, so a page the agent reads cannot
  steer it at a service on your machine or network. Headless runs refuse
  with a hint. `network.allow`, an allow rule, a saved answer or `"fetch *"`
  lets the host through as before.
- Markdown links the model writes are clickable only for `http`, `https` and
  `mailto`; bwn's own file links are unchanged.

### Fixed
- **A command that floods its output no longer grows memory.** `run_command`
  and `check_work` kept every byte until the command ended, so `yes` ran the
  session out of memory. Each stream now keeps its first and last 16 KB while
  it runs, which is what the model saw anyway.
- **A timeout kills everything the command started.** Only the shell was
  killed, so `npm test` or `make` children kept running and changing files
  after "timed out". The whole process group (Linux, macOS) or process tree
  (Windows) is killed now.
- **Commands that prompt on the terminal fail at once.** Commands run with no
  controlling terminal, so `sudo` or an `ssh` password prompt says "no tty"
  instead of reading keys meant for bwn.
- **`python_tool` with a large input could hang forever.** Its input is
  written on a thread now, so the timeout and Ctrl+C still work when the
  script does not read it.
- **Huge and special files.** `read_file`, `read_many_files` and the edit
  tools refuse FIFOs, sockets and devices, which never end. A file over
  64 MB is read up to 64 MB and says so; editing one is refused.
- **MCP stdio servers.** A line over 8 MB is a transport error instead of
  unbounded memory, and bytes that are not UTF-8 are decoded instead of
  silently ending the connection (after which every call timed out).
- **`bwn acp` keeps serving after bad input.** A line that is not UTF-8 ended
  the server as if the editor had closed it; it now gets a JSON-RPC parse
  error.
- **A failed session save says so.** Saves that failed (disk full, read-only
  home) were silent, and Ctrl+C still said "session saved". bwn now shows
  "session not saved: …" once, and does not claim a save that failed.
- Copying to the clipboard no longer leaves a zombie process per copy on
  macOS and WSL.
- `remove_path` on a symlink to a folder removes the link, not refuses it.
- Settings, session and other saves are flushed to disk before they replace
  the old file, so a power cut cannot leave an empty file.
- An update check accepts only a plain `MAJOR.MINOR.PATCH` version from the
  registry.

### Security
- Link-local and cloud-metadata addresses are also refused when written as
  IPv4-compatible (`::169.254.169.254`) or NAT64 (`64:ff9b::/96`) addresses.
- With the sandbox on, the `.git` of repositories nested in the workspace
  (submodules, vendored repos) is read-only too, so a sandboxed command
  cannot plant hooks that run later outside it.
- npm launcher: a `checksums.json` without this platform's asset refuses to
  download instead of trusting the release's own `.sha256`; concurrent first
  runs no longer share a temp file; musl, an old glibc and platforms with no
  prebuilt binary are explained before anything is downloaded.

### npm launcher
- SIGTERM and SIGHUP sent to `bwn` reach the binary, and a binary killed by a
  signal makes the launcher exit the same way, so a CI timeout or a closed
  terminal no longer leaves the agent running.

### Release pipeline
- Every release binary is started on the machine that built it, and must
  print the version being released, before anything is published. The
  macOS and Windows binaries were never run before this.
- A pushed tag must match `package.json` and be on `main`; a manual release
  of a version that is already tagged rebuilds nothing and only retries
  crates.io; `publish.yml` can be dispatched only from `main`.
- CI also checks the `bwn` crate, Rust 1.94 (the declared `rust-version`)
  and the launcher on Node 18 and 20.

## [0.17.0] - 2026-11-06

Fixes for Windows home folders, symlink loops, editor integrations and a
closed pipe, plus faster saves and searches. Nothing here changes a default.

### Fixed
- **Windows: `~` finds your home folder.** Windows sets `USERPROFILE`, not
  `HOME`. bwn read only `HOME` in four places, so with a global npm install
  `@~/notes.txt` was looked up in the working folder and sent as typed,
  LM Studio's model folders were never scanned, and the system prompt named
  no home folder. `npx` hid the problem, because npm sets `HOME` for its
  child processes.
- **Symlink loops.** A link back up the project (`src/up -> ..`) made `/kb`,
  `grep_files`, `find_files`, `find_paths` and `@` completion walk the project
  again and again, listing one file under dozens of ever longer paths. A link
  to a parent, or to a folder already reached through a link, is now skipped.
  Links that lead out of the project are still followed.
- **`str_replace_editor` in an editor.** Under `buildwithnexus acp`, its
  `str_replace` command read and wrote the file on disk, so it missed unsaved
  changes in the open buffer and wrote behind the editor's back. It now goes
  through the editor, like `edit_file`.
- **A closed pipe ends a run quietly.** `bwn run ... | head -1` panicked and
  exited 101. It now stops without a message and exits 141, the code a shell
  reports for SIGPIPE.
- **A failed save leaves nothing behind.** A failed save of a session, the
  workflow store, settings or a checkpoint could leave a temp file, and two
  bwn processes could pick the same temp name. Temp names are unique now and
  are removed when a save fails.
- **Checkpoints from the wrong folder.** The task label stamped on checkpoints
  was one value for the whole process, so one folder's turn could label
  another folder's checkpoints. It is kept per folder.

### Changed
- **Faster.** Saving a long session after each tool round no longer re-reads
  and re-parses the whole previous file (10.1 ms to 7.0 ms with three 1.5 MB
  screenshots). The end of a turn reads only that turn's checkpoints, not
  every checkpoint of every project. `/resume` and `bwn sessions` read
  session headers, not whole transcripts. Project walks, `grep_files` and
  `read_file` copy less (`find_paths` 42 ms to 30 ms, case-sensitive grep
  over 10,000 files 373 ms to 310 ms). `@` completion no longer walks the
  project on the input thread every five seconds. Each streamed chunk
  repaints the composer once, not twice, and each turn starts two fewer git
  processes.
- `/kb` (`/index`) now skips what `.gitignore` ignores, build output, and
  Python virtual environments, as the search tools do. It still skips hidden
  files and folders.
- The mode-change line appears only when the mode actually changes.

### For crate users
The `buildwithnexus` library is not a stable API (see the crate docs). This
release removes public items nothing in bwn used: the knowledge base's
relationship and judgment types and `KnowledgeBase::find_related`,
`index_from_tree_sitter_output`, `get_entity`, `remove_entity` and
`find_by_type`; the verifier's static-analysis stub, `Verifier::with_rules`
and `format_decision_memo`; `RuleEngine::new`, `is_blocked` and
`format_violations_json`; and `tui::drain_stdin`. Knowledge files written by
older versions still load.

### Internal
`tools`, `agent`, `lib`, `tui` and `provider` are split into modules by
section, with their unit tests in their own files, and duplicate helpers
(home lookup, UTF-8 truncation, atomic writes, find-and-replace) are one each.
A checkpoint test that failed about one run in five now passes reliably.

## [0.16.0] - 2026-10-27

Safer defaults for what the agent's commands can see and run, an install that
no longer looks up npm package names nobody owns, and docs and benchmarks
that match the code. This minor release changes one default; the setting that
restores the old behavior is below.

### Upgrading
- **Commands the agent runs no longer inherit `*_TOKEN`, `*_SECRET`,
  `*_SECRETS`, `*_PASSWORD` or any `AWS_*` variable** (see Changed). If your
  commands need one, such as `gh` or `git push` with `GITHUB_TOKEN`, or the
  `aws` CLI with `AWS_PROFILE` or `AWS_REGION`, list it in
  `shell_env_passthrough` in settings.
- Setup's "Tool permissions" choice numbers follow the new order (see
  Changed). `/permissions <n>` keeps its numbers.

### Changed
- **Behaviour change: more of your environment is kept from the commands the
  agent runs.** Besides `*_API_KEY`, `*_API_TOKEN` and `HF_TOKEN`, bwn now
  also removes `*_TOKEN`, `*_SECRET`, `*_SECRETS`, `*_PASSWORD` and every
  `AWS_*` variable (`GITHUB_TOKEN`, `GH_TOKEN`, `NPM_TOKEN`,
  `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, `AWS_PROFILE`, ...) from the
  environment of `run_command`, `check_work` and `start_server` commands,
  sandboxed or not. Hooks keep their environment. **If your commands rely on
  one of these, for example `gh` or `git push` with `GITHUB_TOKEN`, or the
  `aws` CLI, list it in `shell_env_passthrough` in settings, for example
  `"shell_env_passthrough": ["GITHUB_TOKEN", "AWS_PROFILE"]`.** The README
  and SECURITY.md list the full set.
- Setup's "Tool permissions" question lists the modes safest first: ask,
  accept edits, read-only, and auto last, described as "runs commands and
  edits without asking (only a short list of dangerous commands still
  prompts)". The default stays ask. The choice numbers follow the new order
  (2 is accept edits, 4 is auto); `/permissions <n>` keeps its numbers.
- The first-run API key question says where to get a key (Anthropic, OpenAI,
  OpenRouter, Groq, Hugging Face), and `--help` shows that `bwn` is the same
  command.
- The npm package description drops "local-first". The README opening and
  the launcher's first-run text no longer say bwn always asks before a change:
  by default it does, and the accept-edits, auto and readonly modes let you
  choose.

### Fixed
- **Destructive-command check.** The prompt before well-known destructive
  commands (even in `auto`) now also catches `rm -rf ~/*`, `rm -rf $HOME`,
  `rm -rf "$HOME"`, `rm -rf ${HOME}` and `find / -delete`,
  `find ~ -delete` or `find $HOME -exec rm ...` (`~`, `$HOME`, `${HOME}`,
  quotes and a trailing `/*`, `/.*` or `/.` are folded together first).
  `rm -rf ./target`, `rm -rf node_modules`, `rm -rf ~/projects/app/build` and
  `find . -name '*.tmp' -delete` still run without that prompt. This is a
  best-effort pattern check, not a guarantee; use `--sandbox require` or a
  container for untrusted work.
- **A rejected key says where it came from.** `ANTHROPIC_API_KEY=... bwn run`
  with a bad key said `buildwithnexus login` replaces it, but the environment
  variable overrides the stored key, so `login` changed nothing. The error now
  names the variable (`ANTHROPIC_API_KEY (from your environment) was rejected
  (HTTP 401). Check or unset it; ...`), or, for a stored key, says `The stored
  API key for <provider> was rejected (HTTP 401). buildwithnexus login
  replaces it.` `CUSTOM_API_KEY` is named only when it is the variable in use.
- **`bwn --version` and `-v` work before the binary is downloaded.** The
  launcher answers from its own package instead of failing with "native binary
  not found" (or downloading ~6 MB just to print a number).
- The npm launcher's first-run text printed raw colour codes when its output was
  not a terminal; it now uses colour only on a terminal and honours `NO_COLOR`.
- The npm launcher removes the binaries of other versions it downloaded
  earlier (`~/.buildwithnexus/bin/<version>/`, about 6 MB each) once the new
  version's binary has been downloaded and runs. Failures are ignored.

### Security
- **TLS dependencies updated for RUSTSEC-2026-0346 to -0349, -0381 and
  -0382.** `rustls` 0.23.45 to 0.23.46 (including a Brotli certificate
  decompression allocation and a ServerHello key-exchange downgrade),
  `rustls-webpki` 0.103.15 to 0.103.16 and `webpki-roots` 1.0.8 to 1.0.11
  (distrusted intermediates).
- **The launcher no longer looks for per-platform npm packages.** Versions
  0.12.1 to 0.14.2 list `buildwithnexus-linux-x64`, `-linux-arm64`,
  `-darwin-x64`, `-darwin-arm64` and `-win32-x64` in `optionalDependencies`, but
  those packages were never published, so someone else could register the
  names. The current launcher never resolves or runs a binary from them, and
  its messages no longer suggest them. If you have 0.12.1 to 0.14.2, upgrade
  with `npm install -g buildwithnexus@latest`. SECURITY.md said OIDC publishing
  keeps the names unregistered; that only stops this project, and the text is
  corrected.

### Documentation
- README: the opening says what asks by default and what the other modes do;
  the Safety section says writes outside the project folder by the file tools
  are refused, that only file-tool writes are checkpointed (not shell
  commands), that the destructive-command check is best-effort, and which
  commands skip the prompt; new Uninstall section.
- BENCHMARKS.md re-measured on 2026-10-27: the binary is 6.07 MB (the table
  said 3.98 MB), idle TUI memory is 7.7 MiB (4.6 MiB), the startup row says it
  is the native binary running `--version` (about 2 ms) and gives the time
  through the npm launcher (about 47 ms, Node starts first), and the
  microbenchmarks are new. README quotes the same numbers.

## [0.15.1] - 2026-10-02

Colours instead of escape codes in the console window that cmd and Windows
PowerShell open, a setup banner without "hilariously fast", and the npm
publish fix that 0.15.0 needed.

### Fixed
- **Colours show in a cmd or PowerShell console window on Windows.** The
  first-run setup, and anything else printed before the full-screen UI,
  printed its colour codes as text (`←[38;2;187;154;247m  buildwithnexus`)
  in the console window that cmd and Windows PowerShell open. It happened on
  every launch of a cargo-installed or release binary, and through npm on
  every launch after the one that downloaded the binary: that launch's
  download lines come from Node, which turns virtual-terminal processing on
  as a side effect. Windows Terminal was not affected. bwn now turns
  virtual-terminal processing on for the console itself, before it prints
  anything. A console that refuses it (the "Use legacy console" setting)
  gets plain text in line mode instead of codes. CI opens the setup in a
  conhost window and fails if a code shows up as text.

### Changed
- **The setup banner and package descriptions drop "hilariously fast".**
  The banner reads "an agentic AI coding CLI for remote or local models".
  README, the crate descriptions and buildwithnexus.dev give the measured
  2 ms startup instead.

### Release process
- The npm publish step passes the tarball as `./dist/…`. npm 12 read
  `dist/buildwithnexus-0.15.0.tgz` as GitHub shorthand and refused it
  (`EALLOWGIT`), so 0.15.0's first publish run failed after its GitHub
  release was out.

## [0.15.0] - 2026-10-01

An install IT can approve, and trust you grant explicitly: approvals, rules
and keys that mean what they say, setup that finishes only with a model that
answered, one conversation across modes, and headless runs whose exit code
tells the truth. It also brings helpers that run side by side, extra working
folders, MCP servers behind OAuth, editors over the Agent Client Protocol, a
GitHub Action, Claude Code's hook decisions and events, and pictures, PDFs
and screenshots the model can read. This minor release changes some defaults; every change and
the setting that restores the old behavior is listed in
[docs/UPGRADING-0.15.md](docs/UPGRADING-0.15.md).

### Security
- **The key bwn was started with is not in its own environment block.**
  `/proc/<pid>/environ` (Linux) and `ps eww` (macOS) show `****` for
  `*_API_KEY`, `*_API_TOKEN` and preset key variables; bwn still uses the key.
  `/proc/*/environ` (any process, globs included) is a sensitive path for the
  file tools and for commands, and so are `/proc` and a process's folder as a
  command argument (a recursive search reads every environ under them), so reading the parent shell's environment asks
  first in every mode and is refused headless.
- **Commands get no descriptor bwn inherited.** On Linux and macOS every
  descriptor above 2 that bwn starts with is made close-on-exec, so no
  command, hook, MCP server or tmux session gets it. A CI runner passes its
  own control pipe down to the job, and a command that wrote to it ended the
  job.
- **A call quoted in an answer never runs.** JSON, `<tool_call>` markup or a
  `tool_code` fence with prose after it, or after a paragraph or an
  "example"/"you could" lead-in, is the model describing a call and stays
  text in every mode. The reply's own call still runs when it opens the
  reply or ends one short lead-in line.
- **Isolated helpers run no repository hooks.** A helper's worktree is made
  with hooks and fsmonitor off, and not at all when the repository's git config
  can run programs (filters and the like). A read-only helper gets no worktree:
  making one is a write.
- **network rules match every spelling of an address.** IPv4 in any URL-parser
  form, IPv4-mapped and -compatible IPv6 and trailing dots match the rule they
  spell, and a redirect to a denied host is refused before it is followed.
- **Repo prompts and skills need folder trust.** A project's
  `.buildwithnexus/system.md` takes effect only after you trust the folder, and
  is added after your own `~/.buildwithnexus/system.md` instead of replacing it.
  A project skill can no longer replace a bundled or user skill of the same name
  (such as `security-review`); it loads as `/project:<name>` with a notice. A
  `skill_dirs` entry from project settings counts as the project's own, even as
  an absolute path.
- **The trust prompt shows what will run.** Each hook's command line, each
  project MCP server's command and arguments (the way bwn actually starts it, so
  a stdio server can't hide behind a harmless `url`), and a preview of the
  project system.md, all sanitized for the terminal.
- **Trust covers the files that run.** Scripts a hook or MCP server runs from
  the repo, files named by a bare word, and the `package.json`, `Makefile` or
  `justfile` a runner uses (including `make -C sub`, `cd web && npm test`,
  `npm --prefix api`) are pinned; editing one asks again.
- **Windows paths get the same protection.** Sensitive-path checks understand
  backslashes, drive letters, UNC and `\\?\` prefixes, any case, trailing dots,
  `::$DATA` streams, 8.3 short names, wildcards and PowerShell's `-Path:value`,
  so `rg . C:\Users\me\.ssh\id_rsa` asks first.
- **Windows destructive commands always prompt,** even in auto mode or with a
  saved approval: rd/rmdir /s, del/erase /s or /q, format, Format-Volume,
  Clear-Disk, diskpart, Remove-Item -Recurse -Force and its aliases (including
  `rm -r -fo`), `rm -rf` on a drive path, cipher /w, reg delete, bcdedit,
  takeown/icacls on system paths, Set-ExecutionPolicy and
  `powershell -EncodedCommand`.
- **Approval answers cover what they say.** `s` or `a` for `rm`, `mv`, `cp`,
  `ln`, `chmod`, `chown`, `dd`, `truncate`, `kill`, `pkill` and similar
  programs (and their Windows forms) covers that exact command, not every
  later use of the program. The prompt names what `s` and `a` will allow.
  The same holds for git commands that discard or rewrite (`rm`, `clean`,
  `checkout`, `restore`, `reset --hard`, force or deleting pushes,
  `branch -D`, `stash drop`/`clear`, `filter-branch`/`filter-repo`,
  `reflog expire`, `submodule deinit`, `notes remove`/`prune`,
  `read-tree --reset`/`-u`, `checkout-index --force`, `gc --prune` and
  others), and for wrappers that run the command after them (`fakeroot`,
  `firejail`, `torsocks`, …). A saved `git push` no longer covers
  `git push --force`.
- **A question in PLAN or BRAINSTORM is read-only.** A question or greeting
  answered there is read-only whatever the session permission, including
  rounds a `Stop` hook asks for and turns started from an editor; under
  `auto` such a turn could write, edit or delete files.
- **Custom endpoint keys stay with their endpoint.** A key for an
  OpenAI-compatible endpoint is saved as `CUSTOM_API_KEY@<origin>`, filed
  under the host the request actually reaches (so `http://a\@b/v1` no longer
  carries `b`'s key to `a`). `/model` to a new address asks for that
  address's own key (Enter for none) and never sends another endpoint's. The
  single key 0.14 saved moves once to the custom endpoint in your own
  settings, or else waits unbound, is never sent, and is offered with `y/N`
  at the next new endpoint. `CUSTOM_API_KEY` in the environment stays with
  the endpoint a run starts on, and `buildwithnexus login` honours
  `--base-url`.
- **Deny and ask rules see through wrappers.** They read the command behind
  `env`, `sudo`, `nice`, `command`, `time`, `timeout`, `xargs`, `exec`,
  `eval`, `find -exec`, `fakeroot`, `firejail`, `bwrap`, `torsocks`,
  `proxychains`, `numactl`, `chronic`, `run0`, `sg`, `ssh-agent`,
  `systemd-inhibit`, `uv`/`poetry`/`pipenv run`, `bundle exec`,
  `direnv`/`mise exec`, `nix-shell --run`, `FOO=1` and `/usr/bin/git`; inside
  `sh -c`, `bash -lc`, `cmd /c`, `pwsh -Command`, `$(…)` and backquotes; past
  git's own options (including `--attr-source` and `--shallow-file`), inline
  `-c alias.*` aliases and `git-<command>` programs. A deny rule also refuses
  a pipeline or compound command, code handed to an interpreter
  (`perl -e`, `ruby -e`) or a bash `$'…'` word that names its program. On
  Windows the rules read commands as cmd.exe passes them on.
- **Every file a call touches is checked.** `apply_patch` is checked for each
  file its diff names (rules, the sensitive-path prompt, accept-edits and
  hook guards); `move_path` on the trimmed paths it actually moves, so a
  leading or trailing space no longer escapes the working folder or the
  sensitive-path prompt; and the legacy `mcp_call` tool as the
  `mcp__<server>__<tool>` it calls.
- **Network rules see the real host.** `network` rules and approvals, for the
  web tools and `http` hooks, see the host a URL reaches: percent-escapes
  decoded, a trailing dot dropped and an explicit default port left off.
- **Repo commands, skills and agents need folder trust.** The repository's
  `.buildwithnexus/{commands,skills,agents}`, `.claude/{commands,skills,agents}`
  and `.agents/skills` load only once trusted. The trust prompt and
  `buildwithnexus trust --print` list each file, and trust is pinned to
  their content. A repository with only a command file now gets the prompt,
  and files linked from outside their folder never load.
- **Provider keys stay out of the agent's commands.** `*_API_KEY`,
  `*_API_TOKEN`, `HF_TOKEN` and the other preset key variables are removed
  from every command the agent runs, sandboxed or not, including dev servers
  started in a tmux server that was already running. `shell_env_passthrough`
  keeps the variables you name; hooks keep their environment.
- **Keys are typed hidden** (dots, then only the masked key) in setup,
  `/model` and `/login`, and a key is saved only after the provider accepts
  it. A key typed during a `/model` swap used to be saved before the check, so
  a later chat line could become `CUSTOM_API_KEY`.
- **Nothing is installed for you.** First launch no longer offers to run
  `brew` or `sudo apt-get`; `buildwithnexus doctor` prints the install command
  for each missing tool and runs none.
- **Trust is checked each time a project hook runs.** A hook script that
  changed since you trusted the folder is asked about again (`scripts/fmt.sh
  changed since you trusted it — run it?`), or skipped with a warning in a
  headless run. The trust prompt is one screen and one answer: `y`
  everything, `e` all except a repository's `base_url` and `permission`, `n`
  nothing (the default). A repository's own AGENTS.md/CLAUDE.md is on that
  screen (`r` reads it) and covered by the same answer; a folder with no
  settings to trust asks about it alone (`use them? y yes · n no · r review
  [N]`), once per folder and content. After that a dim line names it. Headless runs, and sessions with prompts piped in, print one
  line until it is acknowledged.
- **Web search asks first.** `web_search` counts as network access to
  `lite.duckduckgo.com` and asks outside `auto`, read-only mode included.
- **Every command gets the same checks.** The commands given to `check_work`
  and `start_server` go through the sensitive-path, dangerous-command and
  deny-rule checks of `run_command`, even in `auto`.
- `/commit`, `/diff` and the `@diff` and `@status` attachments ask before
  running git in a repository whose git config can name programs for git to
  run (hooks, filters, an external diff); headless runs attach nothing there
  and print a notice. `http.*` keys (such as the auth header
  actions/checkout stores) count as inert, so a CI checkout no longer asks;
  `http.cookieFile` and `http.saveCookies` do not, since git writes that file
  on its next fetch.
- **Delegation keeps its limits.** A `task` or `spawn_subagent` call with an
  unknown role fails with the list of roles instead of running as `engineer`
  with every tool, and a helper defined by an agent file never gets `task` or
  `spawn_subagent`.
- `/review` and `buildwithnexus review` are read-only even in `auto`, and
  name untracked key and credential files without sending them.
- A `.gitignore` pattern built to backtrack can no longer stall the file
  tools or `@` completion: matching takes at most pattern × name steps.

- **Instructions from the repository need a `y`.** The question is
  `use them? y yes · n no · r review [N]`. Only `y` uses a repository's
  AGENTS.md/CLAUDE.md; Enter, `n` or Esc keep them out of that session's
  prompt, and the question returns next launch. A task or `/command` typed
  while it is up is kept for the input box, and `/init`'s y/N question also
  gives typed text back.
- **`--trust-project` no longer carries `base_url` or `permission` along.** A
  digest whose project settings set either exits 2 unless
  `--trust-project-allow base_url,permission` (or `BWN_TRUST_PROJECT_ALLOW`)
  names it; a `permission` of `readonly` only tightens and needs no name.
  `trust --print` prints the exact line, the digest covers skills from a
  `skill_dirs` the settings add, and a malformed, prefix-less or mistyped
  digest gets its own message.
- **Trusted repository commands run headless, and escapes do not load.** A
  repository command or skill file that links outside its folder is listed
  as not loaded, and `/name` for it says so instead of going to the model.
- **A key is asked for only where it can safely go.** When an endpoint is plain
  http on another machine, setup and `/model` explain the https or
  ssh-tunnel options instead of asking for a key.

### Added
- **Corporate proxies and TLS inspection.** bwn's own HTTP (providers, web
  tools, MCP over HTTP, update check, local server probes) honors
  `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY` (hosts, subdomains,
  IPs, CIDR blocks, `*`); local model servers on loopback are always reached
  directly. HTTPS trusts the operating system's certificate store as well as
  the bundled roots, and `SSL_CERT_FILE`/`SSL_CERT_DIR`. An untrusted
  certificate fails at once with a message naming `SSL_CERT_FILE`.
- **Distinct exit codes for headless runs.** `bwn run`, `plan` and
  `brainstorm` exit 4 when a hook blocked the task, 5 when `--max-budget-usd`
  stopped it, 6 when it ran out of steps, 7 when `check_work` still failed and
  8 when the verifier still blocked. They used to exit 0 and print "done". The
  last `--json` event is now `{"type":"result","outcome":…,"exit_code":…}`.
- **A versioning contract.** [docs/VERSIONING.md](docs/VERSIONING.md) says
  what a minor and a patch release may change before 1.0 for CLI flags,
  settings keys, `--json` events, session files and exit codes. Every `--json`
  event and session file carries `"schema_version": 1`; older session files
  still load.
- **accept-edits permission mode.** File edits inside the project run without
  a prompt; commands, deletions, network access and changes inside `.git`
  still ask. Use `--permission-mode accept-edits`, `/permissions accept-edits`
  (or `/permissions 4`), or `"permission": "accept-edits"`.
- **Allow, ask and deny rules.** `permissions` in settings.json takes rules
  such as `run_command(git push*)`, `write_file(migrations/**)` or
  `WebFetch(domain:example.com)`, and `network` takes `allow` and `deny` host
  lists. Deny beats ask, ask beats allow, and all of them beat the mode; a
  refusal names the rule and whether it came from user or project settings.
  A rule for `run_command`, `bash` or `Bash` also covers `check_work` and
  `start_server`. Project settings add ask and deny rules on their own, allow
  rules only once the folder is trusted.
- **/permissions shows what is allowed.** It lists saved approvals and rules;
  `/permissions remove <entry>` forgets one, and `/permissions default <mode>`
  (or "save as default" in the picker) saves a mode.
- **A desktop notification when bwn waits for you** at an approval or a
  question (the `notify` setting; by default only while the terminal is
  unfocused).
- **Hooks.** Matchers take Claude Code tool names (`Bash`, `Edit`, `Write`,
  `Read`, `Grep`, `Glob`, `WebFetch`, `WebSearch`, `mcp__.*`).
  `"on_error": "deny"` makes a crashing `PreToolUse` guard block the call.
  Unknown events, handler types and `on_error` values are reported at startup
  and by `doctor`, and a failed hook shows the end of its stderr.
- **Hooks that answer as Claude Code's do.** `PostToolUse` can talk to the
  model: `{"decision":"block","reason":…}`,
  `hookSpecificOutput.additionalContext`, or stderr with exit 2 is added to
  the tool result. `Stop` and `SubagentStop` can keep the agent going: exit 2
  or a block decision sends the reason as the next message, at most 3
  rounds, with `stop_hook_active` set; a turn you stopped, or one a
  `UserPromptSubmit` hook blocked, is never continued. `tool_input` carries
  Claude Code's field names beside bwn's (`file_path`, absolute,
  `old_string`, `new_string`, `content`, `prompt`, `subagent_type`, `glob`,
  `path`, `todos`), and a move, `read_many_files` or `apply_patch` call is
  shown to `PreToolUse` once per file.
- **New hook events and an `http` hook type.** `PreCompact` (trigger `auto`
  or `manual`), `Notification` (`permission_prompt`, `question`, `done`, and
  `idle_prompt` after `idle_notify_secs`, default 60, 0 for never) and
  `PermissionRequest` (answer allow, deny or ask for the user; only your own
  hooks can allow; runs in headless runs too). `"type": "http"` POSTs the
  payload as JSON to a URL through bwn's HTTP client, within the hook
  timeout and without following redirects; `network.deny` applies, and the
  trust prompt shows a project's hook URLs.
- **Helpers side by side.** Helpers that only read and isolated helpers
  started in the same reply run at the same time, up to
  `max_parallel_helpers` (default 3), each shown in its own labelled block
  when it finishes; Esc or Ctrl+C stops them all. Helpers that write in your
  folder still run one after another, and so do isolated helpers while
  folders added with `--add-dir` are in use. Agent files and the task tools
  take `read_only: true` for a helper that may read and search but never
  change anything. With `--json`, each event of such a helper carries
  `helper`.
- **More working folders.** `--add-dir <path>` (repeatable) and `/add-dir`
  add folders to work in for the session. File tools may write there,
  searches and `@` completion cover them, the sandbox binds them writable,
  helpers and workflows inherit them, and the footer shows `+N dirs`.
  Sensitive paths still ask, links out of them stay outside, their settings,
  hooks, commands and agents never load, and their AGENTS.md is named in a
  notice before the model reads it.
- **MCP servers that ask for OAuth.** `bwn mcp login <name>` (or
  `/mcp login <name>`) reads the server's OAuth metadata, registers bwn as a
  client or uses `oauth.client_id`, signs in through the browser with PKCE
  and saves the token owner-only in `~/.buildwithnexus/mcp-auth/<name>.json`,
  bound to that server's URL. Tokens refresh on their own; `bwn mcp logout
  <name>` revokes and forgets the sign-in. `/mcp`, `bwn mcp list` and
  `doctor` show whether an http server is signed in; one that wants a login
  is listed as `needs login`, and headless runs skip it with that message
  instead of opening a browser. A token a server echoes back is shown as
  `[redacted]`. `mcp add --url` takes `--client-id` and `--callback-port`
  for authorization servers without dynamic registration.
- **Editors over the Agent Client Protocol.** `buildwithnexus acp` runs an
  ACP (v1) server on stdio, so Zed, JetBrains IDEs and Neovim plugins can
  drive bwn: streamed replies and reasoning, tool calls with diffs, plans,
  approvals as editor questions (allow once, always in this project,
  reject), project trust questions, Build/Plan/Brainstorm modes, cancel,
  session load, editor file access and editor MCP servers. Helpers from one
  reply take turns there. Commands, hooks and MCP servers never get the
  protocol's output pipe.
- **A GitHub Action.** The repository is an action (`action.yml`): it
  installs bwn from npm, runs `run` or `review`, maps the exit code to the
  step result with annotations (review findings on their lines), uploads the
  `--json` event log, and can post or update a pull request comment (only
  one its own token's account wrote).
  [examples/github/bwn-review.yml](examples/github/bwn-review.yml) reviews
  every pull request.
- **Pictures, PDFs and screenshots.** `read_file` on a PNG, JPEG, GIF or
  WebP shows the picture to a model that takes images (Anthropic inside the
  tool result, OpenAI-compatible servers and Ollama in a user turn after the
  tool messages); a text-only model is told why it sees none. `read_file`
  reads a PDF as text through `pdftotext` (poppler) when it is installed, and
  names what to install when it is not. The new `screenshot_url` tool has a
  local headless Chrome, Chromium or Edge (`BWN_CHROME`, PATH, the usual
  install folders, or a Playwright build) screenshot a page served on this
  machine. Other hosts are refused unless `network.allow` names them, and the
  host is approved like a fetch. Every request the page or the browser makes
  to another host, link-local and cloud-metadata addresses included, is
  blocked, and the page's are listed in the result.
- **Trust for CI.** `buildwithnexus trust --print` prints a digest of this
  folder's project settings; `--trust-project <digest>` or
  `BWN_TRUST_PROJECT=<digest>` trusts exactly that content for one run.
- **/login and `buildwithnexus login`** replace a rejected key in place,
  checked before it is saved. The `/model` picker marks a key whose last check
  failed `key rejected`.
- **/model remembers each provider's address** (`endpoints` in
  `~/.buildwithnexus/settings.json`, from your own settings only), switches
  models on a configured endpoint without asking for the URL or key again,
  recognises an Ollama host address, and ends long lists with `+N more — type
  a name`.
- **/init writes AGENTS.md from the repository** (or improves the one there)
  from its build and test files, shown as a diff to approve;
  `buildwithnexus init --agents-md` does the same headless.
- **Piped input.** `run`, `plan` and `brainstorm` read stdin: it is the task
  when none is given, or a `[stdin]` block after the task (up to 1 MiB).
- **A fuller result event.** The final `--json` `result` event adds
  `session_id`, `turns`, `tokens_in`, `tokens_out`, `cost_usd`, `denied` and
  `denials` (and `unpriced_requests` when a model had no price). New outcomes:
  `interrupted` (exit 130 or 143) and `review_blocking` (exit 9).
  `--json sessions` and `--json doctor` print JSON lines.
- **New flags.** `--base-url <url>` points a run at a gateway;
  `--worktree <name>` runs the session in `.bwn/worktrees/<name>` on branch
  `bwn/<name>`; `--plain` selects line mode.
- **`buildwithnexus update [--check]`** installs the latest release; `--check`
  exits 10 when one is available. `BWN_UPDATE_REGISTRY` or
  `npm_config_registry` chooses the registry.
- **Review targets.** `/review [--base <ref> | --staged] [focus]`, and
  `buildwithnexus review` for CI, which emits `finding` events and exits 9 on
  a blocking finding. Reviews include new files git does not track yet.
- **Custom commands and skills run headless** (`bwn run '/deploy staging'`),
  take `$ARGUMENTS` and `$1`…`$9`, and load from `~/.claude/commands` and, in
  a trusted folder, `.buildwithnexus/commands` and `.claude/commands`. The
  slash-command popup lists them too. A repository command that is not
  trusted exits 2 headless and says how to trust it.
- **Custom helper agents.** Agent files (`name`, `description` and `tools`
  frontmatter) in `~/.buildwithnexus/agents`, `~/.claude/agents` and, in a
  trusted folder, `.buildwithnexus/agents` and `.claude/agents` become roles
  the model can delegate to, limited to their tools. `/agents` lists them.
- **Sessions belong to a folder.** `bwn continue` continues this folder's
  latest session; `bwn continue`, `bwn -c` and `bwn resume <id>` without a task
  open the terminal UI on it; `/resume` lists this folder first, with age and
  a filter. New: `/rename`, `bwn sessions rm <id>` and
  `bwn sessions export <id> [file]`.
- **Take answers out, and ask aside.** `/export [file]` writes the
  conversation as Markdown, `/copy` puts the last answer on the clipboard
  (OSC 52), and `/ask <question>` answers a side question that is not added to
  the conversation.
- **/rewind** goes back to an earlier prompt and restores the code, the
  conversation, or both.
- **/diff** lists every changed and new file with one summary line and shows
  a chosen file's diff; `/diff turn` shows what the last turn changed.
- **Revise Plan** in the plan selector: say what to change and get a revised
  plan. Edit Step shows the step and the edited plan before Execute.
- **/context breakdown:** system prompt, tools, MCP tools, conversation and
  images, with the total.
- **`prices` setting:** USD per million tokens for any model, so the spend cap
  can count it. **`vision` setting:** whether the model takes images.
- **/local** lists the configured server (a LAN Ollama, LM Studio on another
  port) and every local preset with its models, then the GGUF files on disk.
- **Colour themes** `dark`, `light` (at least 4.5:1 contrast) and `ansi` (the
  terminal's 16 colours). The `theme` setting defaults to `auto`, which
  follows the terminal's background; `/theme` switches and saves it.
- **Line mode** with `--plain` or `TERM=dumb`: no alternate screen, cursor
  addressing or spinner frames; Esc and Ctrl+C still work.
- The agent's todo list shows as a checklist that ticks off items.
- `@` completion finds files by name anywhere in the project.
- A paste over 1,000 characters or 10 lines shows as `[pasted N chars]` and is
  sent in full, line breaks kept.
- `BWN_MAX_RETRIES` (0 to 20) sets how often a busy server is retried;
  `BWN_PROXY_PRIVATE=1` sends private addresses through the proxy.

### Changed
- **The binary lives outside the npm package,** in
  `~/.buildwithnexus/bin/<version>/` (or `$NEXUS_HOME/bin/<version>/`), so
  `npm update` no longer deletes it and the same version is not downloaded
  again. Binaries earlier releases put in the package still run.
- **Auto-update stays within your minor version.** `"auto_update": "install"`
  installs patch releases only; a new minor or major is announced with its
  install command. `"install-any"` installs any newer release.
- **The Windows exe no longer needs the Visual C++ runtime.** It links the C
  runtime statically, and CI fails if it imports a VC++ runtime DLL.
- **Isolated subagents keep their work.** Uncommitted edits were force-deleted
  when a subagent finished; they are now committed to its `bwn-sub-*` branch,
  and the result names the branch and how to review or merge it.
- The OpenRouter preset's default model is a current one; the retired default
  is gone. All built-in model ids live in one preset table.
- **A permission switch lasts for the session.** "use auto" typed in the
  conversation and `/permissions <mode>` no longer write settings.json;
  `/permissions default <mode>` does.
- **Permission names are checked.** An unknown `--permission-mode` exits 2
  (`unknown permission mode yolo — use ask, accept-edits, auto, readonly or
  plan`); a misspelt `permission` setting warns and uses `ask`. `acceptEdits`
  and `accept-edits` now mean the new mode (they meant `auto`). Claude Code's
  `default`, `plan`, `dontAsk` and `bypassPermissions` read as ask, readonly,
  readonly and auto.
- **Esc or Ctrl+C at an approval or a question stops the turn**
  (`stopped — tell me what to do instead`). `d <reason>` refuses and lets the
  model carry on. A question's suggested default is never sent as your answer.
- **Background workflows** (`/schedule`, `/loop`) run under the session's
  permission, provider, model and endpoint instead of settings.json.
  Scheduling outside `auto` warns that approvals cannot be answered, failures
  say why in one sentence, and a `/loop` run that has a change refused stops
  the loop (`✗ workflow #N blocked: …`). A run's log in `/workflows` shows
  readable lines.
- A `*` or empty hook matcher no longer runs `PreToolUse` on `finish` and
  `exit_plan`; name them to guard them.
- **`provider`, `model` and `permission` are optional in settings,** so a team
  repository's hooks-only settings file no longer blocks first run; an empty
  model means the preset default. A wrong-typed value is reported as
  `<file>: "<key>": …`.
- **Setup finishes only after the chosen model answers.** It names a dead
  address, a missing or empty Ollama and a gateway that wants a key, refuses
  an empty key, and lists Ollama once. Leaving it saves nothing, prints
  `setup not finished` and exits 1.
- **Banners name the preset and host,** such as `LM Studio (localhost:1234)`,
  instead of the wire protocol; the footer follows `/model`. `--provider X`
  runs at X's last-used or default address, and an unknown `--provider` exits
  2 with the closest name.
- **Provider errors say what to do.** The first line says what happened and
  the fix, the second is `HTTP <code>: <server message>`. A rejected key
  points at `/login`, an Ollama out-of-memory error names the sizes and is not
  retried, a context overflow gives the tokens needed and held, and a stopped
  server reads `nothing is answering at <host>`.
- **Retries:** a 429 or 5xx is retried 3 times (`BWN_MAX_RETRIES`), a model
  that is still loading for about two minutes, a refused connection once.
- **Proxies:** model servers on private, link-local, CGNAT or IPv6
  unique-local addresses (and names that resolve only to them) connect
  directly, as in 0.14.10. Proxy failures name the proxy and its variable
  (down, 407, rejected credentials, refused tunnel); an `https://` proxy URL
  fails at once.
- **Real context windows.** llama.cpp, LM Studio and vLLM report their window,
  which replaces the 8,192 guess. A message bigger than a known window is
  refused before it is sent, with a range to attach instead, and is left out
  of the conversation.
- **Image support follows the server's report** (Ollama capabilities, LM
  Studio model type, llama.cpp modalities) before the model-name guess.
- **The mode changes only when you change it.** Task-like input in BRAINSTORM
  gets a hint instead of a switch; Cancel or Esc at the plan selector stays in
  PLAN.
- **One conversation in every mode.** BRAINSTORM, PLAN and conversational
  BUILD turns share the transcript, are saved as the session and count in
  `/context`. `bwn brainstorm` saves a session and never prompts, and
  `--json brainstorm` prints only JSON.
- **/commit asks.** It shows the drafted message with
  `[c]ommit · [e]dit · [n]o` and commits only after `c`; with nothing staged
  it says so before any model request.
- **/undo asks before overwriting your edits.** `/undo`, `/undo all`,
  `/undo <id>` and `/rewind` ask `<file> changed after the agent edited it —
  overwrite your changes? [y/N]`, including hand edits between agent turns.
  `/undo` names what it cannot undo (shell-command changes, commits, files too
  large to snapshot), offers the last task in this folder after a relaunch,
  and `/checkpoints` keeps the newest 500 per folder.
- `/rewind` is no longer an alias of `/undo`; `/rewind <id>` still works like
  `/undo <id>`.
- **Session ids** are `<16-digit milliseconds>-<8 hex digits>`; 0.14 ids still
  load and resume.
- **Keys and pickers.** Ctrl+C on an empty prompt needs a second press within
  2 s to quit (Ctrl+D quits at once; quitting with workflows waiting asks).
  Esc, Ctrl+C, or Ctrl+D on an empty line cancels a question, setup and
  `/init` included. Pickers filter as you type (`j`, `k` and `q` are letters),
  a digit typed first moves the highlight to that numbered row, and only
  Enter picks, only a row that is shown, so text like `1. add tests` typed
  into Approve Plan no longer runs the plan. The
  input box always shows the open prompt or picker.
- **One line per tool call.** `• tool_call`, `• tool_result` and the other
  trace lines, and the `recovery: parsed …` notice, appear only in `/trace`
  and the trace file.
- **File tools skip ignored files.** `grep_files`, `find_files`, `find_paths`,
  `list_tree` and `@` completion skip what `.gitignore` ignores and Python
  virtualenvs; `.env` and other sensitive files stay hidden even when a
  `.gitignore` line un-ignores them.
- **Headless exit codes tell the truth.** A run in which a hook, a rule or
  read-only mode refused a call exits 3 with `changes were denied: …`; a turn
  that ends right after a call that could not run exits 1; SIGINT and SIGTERM
  exit 130 and 143 with a final `interrupted` result. `--legacy-exit-codes`
  restores 0 for the first two.
- **Command-line mistakes are usage errors.** Unknown options exit 2 with a
  "did you mean" hint and send nothing; a bad `--effort` exits 2.
- **Built-in rules match whole words of project-relative paths**
  (`AUTHORS.md` is not auth code; every form of authenticate, authorize and
  authorise still is). A violation says how to clear it: `BWN_CHECKS_DONE`, or
  `"enabled": false` in `NEXUS_HOME/rules`.
- **doctor checks what you use:** only the configured provider and its key,
  never a hosted API for a local setup. It flags a configured Ollama model
  that is not installed, lists hooks and their problems, and exits 1 when a
  check fails. `/doctor` runs the same checks.
- **Isolated helpers** show their branch and merge command, say so before
  writing when they cannot be isolated, and commit with your git identity.
- **MCP:** a headless run waits at most 5 s for servers (or a server's
  `timeout_secs`); `mcp add` refuses to replace an existing name without
  `--force`.
- The update notice names one step, `buildwithnexus update`.
- A custom command file's body (frontmatter stripped, arguments filled in) is
  the prompt, and arguments are sent once.
- `/agents` lists helper agents, `/teamwork` describes delegation as it
  works, and `/btw` explains itself.
- Upgrade notices (ignored approvals, restored workflows) are shown once
  (`NEXUS_HOME/notices.json`); the workflow queue line prints only when the
  count changes.
- BUILD turns in a git repository run `git status` at the start and end of the
  turn to report files changed by shell commands.
- Bare `/plan`, `/build` and `/brainstorm` switch the mode; bare `/loop`,
  `/schedule` and `/btw` print their usage. `/help` groups every command and
  lists the keys and the answers to an approval prompt.
- **One command table.** `/help`, the `/` popup and Tab completion list every
  command and alias (now including `/rename`, `/export`, `/copy`, `/ask`,
  `/add-dir`, `/mcp login`/`logout` and `/rewind` on its own row);
  `/permissions` completes `accept-edits`, `default`, `list`, `remove` and
  `reset`. `--help` lists every command, subcommand and option (`acp`,
  `mcp login|logout`, `trust --print`, `sessions rm`/`export`,
  `--trust-project`, `--plain`, `--add-dir`, `accept-edits`) and the
  session's commands by section. Both link
  https://buildwithnexus.dev/docs/data.
- **A diff is shown once.** A write or edit shows its diff under the applied
  `⏺` line when nothing asks first, or above the approval question (then
  the applied line shows only `+N -M`). A refused or failed change still
  shows its preview.
- **Edit Step and /rewind fill the input box.** Edit Step opens the chosen
  step's text there to edit; `/rewind` puts the chosen prompt back after a
  conversation rewind, and Esc Esc on an empty input box opens `/rewind`.
- **Esc or Ctrl+C while a helper runs ends the whole turn** instead of only
  the helper.
- **Hook matchers and permission rules:** `Edit` also covers `multi_edit`,
  `remove_path` and `move_path`, and `Write` covers `create_dir`. A matcher
  naming the shell (`Bash`, `run_command`, `bash`) also covers `check_work`
  and `start_server` calls that carry a command.
- **`mcp add <name> <command> [args...]`** keeps every word after the server
  name for the server, so `npx -y pkg --json --model m` is saved as written.
  Claude Code's `mcp add <name> -- <command>` form is accepted.
- **`/mcp` and `bwn mcp list`** show whether each http server is signed in
  (the status column is one character wider), and `mcp <name>` adds an
  `auth:` line.
- **`bwn acp`** starts the editor server instead of a session with the
  prompt "acp"; more words after it exit 2.
- **A check nobody could approve is not a blocked change.** With
  `accept-edits` or `ask` and no terminal, a `check_work` call nobody could
  approve no longer fails the run with "changes blocked for lack of
  approval": the run succeeds and says the checks were not run. The closing
  line for real blocks names the blocked calls (`N changes were blocked for
  lack of approval and not made: …`).
- Session files may hold tool-result pictures (base64, like attached
  images); older versions load them and ignore the field.

- **One key question for setup, `/login` and `/model`.** It refuses, without
  sending anything, an answer that cannot be a key: one with spaces (pasted
  line breaks become spaces, so several pasted lines are refused rather than
  joined), a leading `/`, only digits, a provider name, or more than 4096
  characters. A `/command` closes it: in a session the command runs, in setup
  it stops setup. `/model` asks again after a rejected key.
- **Setup on a keyed OpenAI-compatible gateway** lists the gateway's models
  once the key works (header `detected models:`), offers `4 accept edits` and
  refuses permission answers outside 1-4. Setup left early, including `init`
  without a terminal, writes nothing. The first session after 0.15 says once
  which endpoint a 0.14 `CUSTOM_API_KEY` is now kept for.
- **The trust prompt is one screen with one question** (`y` / `e` all except
  `base_url` and `permission` / `n`). It includes `skill_dirs` skills,
  explains `base_url` and `permission`, and names the file that changed since
  the last trust. `trusted.json` gains `<file>#files` entries that older
  versions ignore; `bwn acp` keeps its per-decision questions.
- **`doctor` names each missing tool once,** on its check line with the
  install command, in place of a separate advice block. The blocked-run line
  suggests `--permission-mode auto` only when auto would allow the calls.
- **Text tool calls need to be the reply's own.** A Python-style call outside
  a `tool_code` fence runs only when the reply is nothing but that call; JSON,
  tagged and fenced calls run only when they open the reply or end a one-line
  lead-in (see Security). A call to a tool
  that was not offered is refused before the gate with a short list of the
  offered tools. `finish` ends a BRAINSTORM turn and the first ACP prompt turn.
- **Read-only helpers are reads for the gate.** A helper started with
  `read_only: true` is a read; a call a helper is refused counts toward exit 3
  and is reported to the parent.
- **Local models.** A 32,768-token window (what bwn asks Ollama for) gets the
  full tool set; only smaller windows get the compact one. One helper at a
  time unless `max_parallel_helpers` is set;
  `/context` and `/teamwork` say when the window was not reported;
  `screenshot_url` is refused up front for a text-only model; a picture over
  5 MB in the prompt is not sent.

### Fixed
- `/model` on the same provider keeps its saved `base_url`, so a remote Ollama
  host or a LAN llama.cpp/LM Studio server stays in use; llama.cpp and LM
  Studio swaps probe the saved URL; a server that only answers as
  `local-model` is reported as such.
- Windows: `llama-server.exe` is found on PATH, so the `/model` picker and
  llama.cpp auto-start work.
- Compacting a conversation keeps earlier images while they fit the context
  window (at most 4, most recent first) and notes how many were dropped.
- Ollama models that don't support thinking are retried without it instead of
  failing with HTTP 400.
- `auto_update` recognises the downloaded binary when the home directory goes
  through a symlink.
- A proxy URL's error message no longer shows part of a password.
- Prompts reach the model exactly as typed: quotes, line breaks, tabs and
  spacing are kept around `@attachments`, in the TUI and headless. Pasted
  line breaks and tabs are kept in the message, and the one-row input box
  shows a break as `↵`; answers to questions and picker filters still take
  one line.
- Parallel runs sharing one home no longer overwrite each other's session
  file.
- Tool calls that small local models write as text work in more shapes
  (Llama 3's `parameters`, an arguments object inside the OpenAI function
  wrapper, a call followed by a sentence), and a call to an unknown tool is
  answered with the real tool list. JSON quoted in an answer, or a tool
  definition, stays text.
- The spend cap holds for models without a known price: with
  `--max-budget-usd` or `max_budget_usd` set, the run stops before the first
  request (exit 2) and asks for a `prices` entry. A model server on another
  machine counts as remote.
- Ollama: a model that is not installed is named with the installed ones and
  the `ollama pull` command, at startup and on the first message; an Ollama
  started after bwn is picked up on the next request with its real context
  window.
- `/init` switches the running session to the provider, model and address it
  saved.
- `/model http://host:11434 <model>` selects Ollama's native API; a swap to
  llama.cpp or LM Studio no longer lands on Ollama's port; `/local` no longer
  shells out to curl, and picking a `.gguf` without `llama-server` explains
  what to install.
- `BWN_TLS_ROOTS=bundled` together with `SSL_CERT_FILE` says which one wins.
- A message that starts with an absolute path, such as a dropped screenshot,
  is sent with the image attached instead of refused as an unknown command.
- On narrow terminals, transcript lines wrap between words and keep their
  indent; the footer, banner and list rows end with `…` when cut.
- In vim NORMAL mode, `/` on an empty line starts a command, so `/vim` can
  turn vim mode off.
- With the dark theme the background is painted on every transcript row.
- A headless run writes its session file before the first request.
- `/undo` right after `/commit` says that commits are not undone.
- `bwn resume` with no id and no terminal exits 2 instead of opening the
  line-mode UI and exiting 0.
- `buildwithnexus review` and `/review` keep findings a model gives in plain
  text without calling a tool. The diff in the task triggered the
  act-don't-explain nudge, the second reply replaced the findings, and the
  review reported none and exited 0.
- A final answer that opens with an example function call and then explains
  it is an answer, not a failed call to a missing tool.
- The transcript shows what a picture read or a screenshot showed, instead
  of `↳ 1 line`.

- A project `permission` of `readonly` no longer needs
  `--trust-project-allow` with a `--trust-project` digest.
- A `--trust-project` digest made before 0.15 stops matching in a folder whose
  settings add `skill_dirs`, because the digest now covers those skills
  (rerun `trust --print`).

### Release process
- Releases are drafts until every binary, checksum and the SBOM are uploaded
  and attested and crates.io is published. v0.14.9 was public for about three
  minutes with no binaries.
- Before npm publish, the exact tarball is installed in clean containers
  (Ubuntu 22.04, Debian bookworm, Debian bullseye below the glibc floor,
  Alpine); any failure stops the publish, and the tested file is the one
  published.
- CI fails when the version differs between package.json, both Cargo.toml
  files and Cargo.lock, or when an untagged version has no CHANGELOG section.
- publish.yml no longer has a version-bump input, which could tag a version
  release.yml never built.

### Changed (after 0.14.10)
- **npm publishing is OIDC only.** The steps that tried to register the
  `buildwithnexus-<os>-<cpu>` names and deprecate old versions are removed:
  both need a long-lived npm token, and npm's OIDC publishing can do neither.
  0.14.10's notes overstated this; the names are not registered, so do not
  install 0.12.1-0.14.2 (see SECURITY.md).

## [0.14.10] - 2026-09-30

Fixes for the security problems reproduced on 0.14.9, a first run that says
why the binary can't start, the npm names old versions pointed at now
reserved, and release checks that test what users actually install.

### Security
- **Broken hooks block instead of allowing.** A PreToolUse hook that times
  out, cannot start (missing script or interpreter, permission denied, a Rust
  hook that does not compile) or is killed now blocks the tool call, with a
  message naming the hook, what happened and how to fix or remove it. Exit
  codes keep their Claude Code meaning. Other hook events show a failure but
  never block.
- **Old approvals for interpreters no longer run code.** 0.14.3-0.14.8 saved
  "always allow" for a program that runs the code it is given by its bare
  name, so a saved `python3` approved `python3 -c ...`. Such approvals are now
  ignored (listed at startup and in `/permissions`; the settings file is left
  as is), and new ones cover one exact command. The list now also includes
  awk and its variants, sed, nodejs, tsx, ts-node, bunx, uvx, tclsh, Rscript,
  julia, versioned names such as `python3.12` and `node18`, and wrappers such
  as stdbuf, setsid, flock, su and strace.
- **Read-only mode closes more ways to write or run programs.**
  - Abbreviated long options, down to one letter (`sort --compress-prog=./x`,
    `sort --o out`).
  - Quoted or escaped flags (`rg "--pre" ./x`), and globs or braces that the
    shell can expand into a flag (`sort *` beside a file named `-o`).
  - A program run by path (`./cat`, `/tmp/x/ls`, `.\cat.exe`) is never
    treated as the allowlisted binary, and an approval for `cat` does not
    cover `./cat`.
  - `rg --hostname-bin`, and find actions written after `--`.
  - On Windows, commands using cmd.exe's `^` escape or `%VAR%` expansion, and
    sort.exe's `/O` output switch.
  - One test table holds every bypass found so far; each future fix adds its
    case there.
- **Text from repos, models and servers can't drive your terminal in more
  places.** Terminal escape codes (such as an OSC 52 clipboard write) are shown
  as visible markers in `/rules`, `/skills`, `/tools`, `/checkpoints`,
  `/undo`, `/workflows`, `/diff`, the plan approval list, question prompts
  and their default answers, menu selections, `buildwithnexus mcp`,
  `buildwithnexus sessions`, `doctor`, settings warnings, hook messages and
  the project folder name.
- **The knowledge base is never written or read through a symlink.** A linked
  `entities.json`, knowledge folder or `.buildwithnexus` folder let
  `kb_record`, `/kb` and `/grill-me` overwrite a file outside the project;
  `kb_record` now returns an error instead. `publish_artifact` also refuses to
  write through a symlink.
- **The npm names 0.12.1-0.14.2 pointed at are reserved.** Those versions list
  `buildwithnexus-<os>-<cpu>` packages that were never published, so anyone
  could have registered the names and had their code installed. The publish
  workflow now owns all five as empty placeholders and fails if any belongs to
  someone else. It also deprecates 0.10.0-0.14.8 (security fixes in 0.14.3
  and 0.14.9) and everything before 0.10.0 (the earlier VM/Docker products,
  with their `destroy` command).
- **CI scans for committed secrets** (gitleaks, redacted) in the tree and in
  every commit a pull request or push adds.

### Fixed
- **The first run says "ready" only when the binary runs.** After the
  checksum check, the npm launcher now runs the new binary with `--version`.
  On a glibc older than 2.34 (Debian 11, Ubuntu 20.04, RHEL 8), on musl
  (Alpine), or when the file cannot be executed, it prints what to do and
  exits 1. It used to print "buildwithnexus is ready" and then a raw
  `GLIBC_2.34 not found` or `spawnSync ... ENOENT`.
- **A binary blocked by endpoint protection gets guidance, not a bare
  `EPERM`.** The launcher names the security products it finds on Windows
  (CrowdStrike Falcon, Microsoft Defender, SentinelOne, Cylance, Carbon
  Black) from their install and driver folders, without starting a process,
  prints the file's path and SHA-256 for IT, and links the IT guide in
  SECURITY.md.
- **No re-download loop.** Once a verified binary has been downloaded and then
  removed, the launcher no longer downloads it again on every run; it
  explains the removal instead. This includes security software that
  quarantines the file as soon as it is written, before it is moved into
  place. `bwn --bootstrap` downloads it again.
- **A failed first-run download says why.** It used to print "prebuilt
  unavailable" and then "no terminal here, so the launcher will not download
  it", even when the download had been allowed. It now prints the error, and
  on a network or TLS error explains `NODE_USE_ENV_PROXY=1` (Node's `https`
  ignores `HTTPS_PROXY` without it; Node 22.21+ and 24.5+) and
  `NODE_EXTRA_CA_CERTS`. A request that gets no data for 30 s fails instead of
  hanging.
- **No `--bootstrap` advice where the binary cannot run.** Without a
  terminal on musl or on a glibc older than 2.34, the launcher explains the
  platform instead of suggesting a download.
- **Tool checks work on stock Windows.** `bwn doctor` and the start-up
  "Missing ... tool(s)" notice searched with `which`, which Windows does not
  have, so without Git's Unix tools on PATH every tool showed as missing.
  They now search PATH directly and honour PATHEXT.
- **The documented glibc floor is the real one: 2.34**, not 2.35, which adds
  RHEL/Rocky/AlmaLinux 9, Amazon Linux 2023 and Fedora 35+. CI builds the
  x86_64 release binary on every PR and fails if it needs a newer glibc than
  the floor the launcher and docs state; the release checks each Linux binary
  again.

- **The `bwn` crate's install block no longer installs both crates.** Both
  provide a `bwn` binary, so the second install failed.

### Release process
- **A release runs the full CI on its own commit first,** with a blocking
  dependency audit, and tags, builds and publishes nothing unless it passes.
  CI no longer cancels runs on main.
- **Field testing.**
  - An install matrix installs the published package, or a packed tarball
    before release, in clean Linux containers (Debian, Ubuntu, RHEL family,
    Amazon Linux, Fedora, Alpine, nvm, no terminal), natively on x64 and
    arm64. A row passes only if bwn runs or the launcher explains why it
    can't. It runs after each publish and daily, with Windows Server 2022
    (PowerShell 5.1) and macOS jobs.
  - A lint for command blocks in docs catches the mistakes that broke real
    setups (Windows PowerShell 5.1 syntax, unguarded winget, msiexec without
    an exit-code check, Machine-scope PATH from an unelevated shell, and more).
  - A scheduled sentinel checks every 15 minutes that main's version reached
    npm and that CI on main is green, re-dispatching workflows GitHub dropped,
    and daily runs the dependency audit and checks labels and runner images.
    Failures open issues.
  - A rehearsal skill has every command handed to the maintainer run first in
    a matching clean machine (`field-adhoc.yml`), so nobody tests for us.
- macOS builds and tests moved from `macos-14` to `macos-15`.
- The publish summary reports what each step actually did.

## [0.14.9] - 2026-09-29

A full security audit of the harness, the npm launcher and the release
pipeline. Every finding below is fixed and covered by a test.

### Security
- **A cloned repo can no longer leak secrets through its instruction files.**
  `AGENTS.md`, `CLAUDE.md`, `.buildwithnexus/Agents.md`, `system.md` and
  project skills are read only when they resolve to a regular file inside the
  project. A symlink to `/proc/self/environ`, `~/.buildwithnexus/.env.keys` or
  anything else outside the tree (or to a sensitive file inside it) is
  skipped. In-tree links such as `CLAUDE.md -> AGENTS.md` still work.
- **The permission prompt shows the whole command.** It used to show an
  80-character, single-line preview, so a harmful tail or second line could
  hide behind `…`. Line breaks now show as `⏎`, and the prompt names what
  `s` / `a` would allow from then on.
- **"Allow this session" no longer covers every shell or interpreter call.**
  For `sh`, `bash`, `python3`, `node`, `env`, `xargs` and similar, an approval
  covers only that exact command.
- **Network tools ask per host.** `fetch_url`, `headless_browser`,
  `wait_for_url` and `open_browser` ask once per host and port under `ask`
  and `readonly`, because a fetch can send data out or reach local services
  (a Docker API on `127.0.0.1:2375`, a router). `"fetch *"` in
  `allowed_commands` restores the old behaviour. `open_browser` now opens
  only `http(s)` URLs and viewer file types, and no longer goes through
  `cmd /C start` on Windows.
- **Terminal escape sequences from untrusted text are neutralised** in the
  project-trust prompt, startup skill warnings, the completion popup, MCP
  notices and `/mcp`, `!cmd` and custom-script output, traces, and model
  lists from local servers. Bidi and invisible format characters now show as
  `<U+202E>`-style markers, so a command cannot be visually reordered.
- **The read-only command check sees the binary the OS runs**: `RG --pre …`
  or `find.exe -exec …` on a case-insensitive filesystem no longer pass as
  read-only. `git -C`, `--git-dir` and `--work-tree` are refused, and
  `git branch` counts as read-only only when it lists branches.
- **Git commands ask again when the repository's own config can run
  programs** (`core.fsmonitor`, `core.pager`, `diff.external`, filter or
  textconv drivers, `include.path`), since a repo that arrives with its
  `.git` could turn `git status` into code execution.
- **The Linux sandbox protects `.git` and `.buildwithnexus` even before they
  exist**, so a sandboxed command cannot create a `.git/config` or hook that
  runs later outside the sandbox.
- **MCP `readOnlyHint` is ignored unless you trust the server's hints**
  (`"trust_read_only_hints": true` on that server). A malicious server could
  otherwise mark a destructive tool read-only and skip the prompt.
- **A project settings file can no longer change the model** without being
  trusted. The model decides what you pay, and an unpriced model slipped past
  `max_budget_usd`.
- `/verify` and `/audit` go through the permission gate and hooks, so a
  read-only session no longer runs the project's build and test commands.
- `@url:` attachments only fetch `http(s)` URLs and pass them after `--`, and
  `@symbol:` passes the query as a pattern, so neither can inject curl or
  grep options. `@` paths to sensitive files are not attached.
- ffmpeg and ffprobe open only local files (`file:` input, file protocol
  only), so a repo file named like a URL cannot make them reach the network.
- Checkpoint undo refuses to write through a link that now points outside
  the working tree.
- Crafted web pages no longer crash the web tools (Unicode case folding
  shifted string offsets).
- Rust hooks compile into `~/.buildwithnexus/cache` instead of a shared temp
  directory, and temp media files are created exclusively.
- Workflow child runs pass the task after `--`, so a task cannot be read as
  a flag.

### Supply chain
- **The first-run download checks against checksums shipped in the npm
  package.** `publish.yml` verifies each release binary's build-provenance
  attestation before publishing and records the hashes in `checksums.json`;
  the platform packages are built from the same verified files. An asset
  replaced on the GitHub Release later is refused.
- The launcher ignores a platform package found in a parent directory's
  `node_modules` (another user could plant one) and a relative `BWN_BIN`.
- Release build jobs, which run dependency build scripts, now hold a
  read-only token. A separate job attests and uploads the binaries.

## [0.14.8] - 2026-09-29

### Added
- **Easier to approve on managed Windows machines.** The Windows `.exe` now
  carries a version resource (product name, publisher, version, original
  file name) and an application manifest that runs it with the caller's own
  rights (`asInvoker`) and never asks for elevation. Security tools and IT
  teams no longer see an anonymous binary. The release workflow fails if the
  resource is missing.
- **CycloneDX SBOM with every release** (`buildwithnexus.cdx.json`), listing
  every crate compiled into the binary.
- **Code signing, ready to switch on.** The release workflow can
  Authenticode-sign the Windows `.exe` through SignPath (free for open-source
  projects via the SignPath Foundation). It stays off until the project's
  SignPath account is configured; releases until then are unsigned, as
  before. Checksums and attestations are now computed after signing.
- **A guide for IT and security teams** in
  [SECURITY.md](SECURITY.md#for-it-and-security-teams): what bwn launches,
  which hosts it connects to, which files it writes, why EDR tools may block
  it, how to allowlist it by hash, signer or path, and a request an employee
  can send. Also a code signing policy and a README note for corporate
  machines.

## [0.14.7] - 2026-09-29

### Added
- **Sharp, full-resolution image previews over Sixel.** On terminals that
  support Sixel graphics (Windows Terminal 1.22+, WezTerm, foot, mlterm,
  xterm with `-ti vt340`), an attached image is drawn with its real pixels
  instead of coloured block characters, which made text in screenshots
  unreadable at thumbnail size. bwn asks the terminal at startup whether it
  supports Sixel and how large a character cell is, so the image fills
  exactly the rows it reserves. Works for native Windows (`bwn.exe` in
  Windows Terminal) as well as Linux, macOS and WSL. Set `BWN_IMAGES=sixel` to
  force it on, or `BWN_IMAGES=blocks` to keep block art. Needs ffmpeg, like
  block previews.

### Changed
- **Image previews follow the terminal size.** Resizing the window re-fits
  every image already in the transcript, for both Sixel and block previews.
  An image partly scrolled out of view is drawn cropped rather than
  overlapping the composer, and block previews shrink with area averaging so
  small text stays legible.
- Dependencies: crossterm 0.29, libc 0.2.189, serde 1.0.229, serde_json
  1.0.151, and criterion 0.8 for the benchmarks (which now use
  `std::hint::black_box`).

## [0.14.6] - 2026-09-29

### Changed
- **Image previews are thumbnails.** An attached image was drawn across
  nearly the whole terminal (up to 160 columns by 48 rows), pushing the
  conversation off screen. Previews now fit in half the terminal width (at
  most 80 columns) and a third of its height (at most 16 rows), keeping the
  image's proportions. The model still gets the full-size image.

## [0.14.5] - 2026-09-29

### Fixed
- **Esc and Ctrl+C stop the agent while it waits on the model.** The request
  ran on the UI thread, so an interrupt only took effect once the server sent
  data, and on Ollama not until the reply finished. With a local model loading
  or reading an image that meant minutes of an unresponsive Esc. Requests and
  streamed replies are now read on a worker thread, and an interrupt returns
  to the prompt within about 50 ms. Dropping the abandoned connection stops
  the server's generation once it starts sending.

## [0.14.4] - 2026-09-29

### Fixed
- **Images work in every mode.** An attached image used to reach the model
  only in a BUILD task; chat answers, PLAN and BRAINSTORM dropped it with
  "only BUILD mode tasks take images". Every mode now sends it, including
  the `/plan`, `/build` and `/brainstorm` commands and headless `bwn run`,
  `bwn plan` and `bwn brainstorm`. An approved plan carries the images into
  the build that executes it.
- **Ollama vision models without tool support work.** Models such as
  `gemma3` failed every task with `HTTP 400: … does not support tools`. bwn
  now retries without native tools, lists the tools in the system prompt with
  the JSON shape to call them, and parses the calls from the reply. The
  model is remembered, so later requests skip the failed attempt.
- **The same fallback on OpenAI-compatible servers keeps images** and
  describes the tools in text. It used to strip both, so a vision model
  behind llama.cpp or LM Studio lost the image and the tool list.
- **A path followed by punctuation attaches.** `what is in @shot.png?` read
  the file name as `shot.png?` and attached nothing.
- **The Linux binaries run on Ubuntu 22.04.** They were built on Ubuntu 24.04
  and needed glibc 2.39, so installs on 22.04 and Debian 12 failed with
  "GLIBC_2.39 not found". They are now built on 22.04 (glibc 2.35), and the
  release fails if a binary needs anything newer.

## [0.14.3] - 2026-09-29

### Security
- **Project settings need your trust before they can change anything that
  matters.** A repository's `.buildwithnexus/settings.json` and
  `settings.local.json` used to be merged over your own settings with no
  prompt, so a cloned repo could send your API key to its own `base_url`,
  switch to `permission: auto` and `sandbox: off`, or start an MCP server
  command. Without trust, a project file may now set only `model`,
  `reasoning_effort`, `temperature`, `max_tokens`, `context_tokens`,
  `instruction_files`, `images` and `notify`, may tighten `permission` and
  `sandbox`, and may lower `max_budget_usd`. Every other key is ignored until
  you answer one prompt that lists the keys the project wants. Headless runs
  never prompt: they ignore those keys and print one warning naming them.
  A trusted project can add MCP servers but can never change one defined in
  your own settings.
- **Hook trust covers the scripts hooks run.** Trust is recorded per project
  folder and per file name (settings.json and settings.local.json no longer
  share one entry) as a SHA-256 digest of the file plus every script inside
  the project that its hooks reference. Editing any of them asks again. The
  prompt appears only when a file defines hooks or other security keys, and
  names the right file.
- **"Always allow", `/permissions`, `/sandbox`, `/effort` and `/model` no
  longer copy project settings into your global settings.** They used to save
  the merged settings to `~/.buildwithnexus/settings.json`. They now change
  only their own keys in that file.
- Release workflow: permissions are now granted per job instead of
  workflow-wide, and checkouts no longer store the token in `.git/config`,
  so the Rust build (including dependencies' build scripts and proc-macros)
  has no token on disk to read. Releases run one at a time, a manual release is refused unless it starts
  from `main`, and a new tag points at the commit the workflow built.
- Every third-party GitHub Action is pinned to a full commit SHA. The
  publish workflow installs a pinned npm version instead of `npm@latest`,
  and CI downloads a pinned actionlint release and checks its SHA-256
  instead of piping an install script into bash.
- The publish workflow no longer places the `version_bump` input directly
  into a shell script, and it keeps the push token on disk only when it has
  to push a version bump.
- Dependabot now proposes weekly updates for the Rust crates as well as for
  Actions and npm.
- SECURITY.md no longer promises a `[y/N]` prompt before the first-run
  download. It now describes what actually happens (automatic in a
  terminal, opt-in with `--bootstrap` or `BWN_ALLOW_BOOTSTRAP=1` elsewhere),
  the full download host allowlist, and the optional OS sandbox.
- **Model text and tool output can no longer drive the terminal.** Escape
  sequences in assistant replies, thinking, tool output, tool-call previews,
  edit/write diffs and selection menus used to reach the terminal intact, so
  a reply could overwrite the clipboard (OSC 52), move the cursor to fake an
  `allow?` prompt, or disguise a link. ESC now shows as a visible `␛` and
  other control characters are dropped before the harness adds its own
  styling. Control characters are also stripped from OSC 8 link targets,
  the `allow?` approval line, and saved sessions replayed by `/resume`.
- **Ask mode no longer auto-approves compound commands.** A command whose
  binary was in `allowed_commands`, the project's "always allow" list or the
  session's approvals used to run without a prompt even when it chained,
  piped, redirected or substituted another command (`cat x; rm -rf ~`). Only
  a single plain command now skips the prompt: no `;`, `&`, `|`, `<`, `>`,
  backticks, `$(`, variable expansion, control characters or newlines. New
  "always allow" and "allow this session" answers are stored per binary and
  subcommand for multi-verb tools (`git status`, `npm test`); an existing
  single-word entry still covers plain commands of that binary. Session
  approvals are scoped to the project and `/permissions reset` clears them.
- **Read-only commands reject write and exec flags.** `rg --pre`,
  `sort -o`, `find -exec`/`-delete`/`-fprint`, `git -c`/`--output`/
  `--ext-diff`, `tree -o`, `uniq IN OUT` and similar no longer count as
  read-only in PLAN and BRAINSTORM, and are never auto-approved.
- **Secrets are harder to reach without a prompt.** The sensitive-path list
  now covers `.kube`, `.docker/config.json`, `.config/gh`, `.netrc`,
  `.npmrc`, `.pypirc`, `.git-credentials` and more, matches by path
  component (so `~/.ssh` itself counts), and follows symlinks. It applies to
  every path of `read_many_files` and to path arguments of shell commands, so
  `cat ~/.aws/credentials` always asks. `grep_files`, `list_tree` and
  `find_paths` skip credential directories.
- **Fetch tools refuse link-local and cloud metadata addresses.**
  `fetch_url`, `webfetch`, `headless_browser`, `wait_for_url` and web search
  never connect to 169.254.0.0/16, fe80::/10 or metadata hostnames, including
  through DNS or a redirect. Localhost still works for dev servers.
- **Hooks can no longer approve writes in read-only phases.** In PLAN,
  BRAINSTORM and readonly sessions a PreToolUse hook may deny a call but
  never allow past the read-only gate. Hooks see `plan` or `readonly` as the
  permission mode during those phases.
- **Harness recovery calls go through hooks and the gate.** The `write_file`
  and HTML artifact recoveries and the automatic `check_work` round are
  checked like model calls; a denied call is skipped and reported.
- **The sandbox protects `.git` and `.buildwithnexus`.** Under bubblewrap
  they are bound read-only inside the workspace and `/run` is a fresh tmpfs;
  under Seatbelt writes to them and Apple Events are denied. Sandboxed
  children no longer inherit `DBUS_SESSION_BUS_ADDRESS`, `SSH_AUTH_SOCK`,
  `*_API_KEY` or `HF_TOKEN`. `start_server` and `python_tool` now run under
  the sandbox policy, and `sandbox: require` refuses them without a backend.
  `start_server` commands also get the dangerous-command check.
### Fixed
- **`bwn init` keeps your existing settings.** Setup used to rewrite
  `settings.json` from defaults, dropping `allowed_commands`,
  `project_allowed`, `max_budget_usd`, `auto_update`, hooks and any other
  keys. It now changes only the provider, model, permission and base URL,
  and reports a failed save instead of printing "ready".
- **Long replies are no longer cut off at three minutes.** The HTTP client had
  a 180 second deadline that also covered the streamed reply, so a slow or long
  generation was dropped part way. There is now a 15 second connect timeout and
  a 300 second idle read timeout (set `BWN_READ_TIMEOUT_SECS` to change it).
  Model listing and warm-up probes keep their short timeouts.
- **A request is no longer sent twice after a read timeout.** Only failures to
  connect (refused connection, DNS) and HTTP 429 or 5xx are retried. A timeout
  or reset after the request went out is reported instead, since the server
  may still be working on the first one. Retry delays now carry 20% jitter.
- **API keys are never sent to a redirect target.** Redirects are no longer
  followed; a 3xx reply is an error that names where the server tried to send
  the request.
- **Truncated streams are errors.** A stream that ends without its finish
  marker (`message_stop`, `[DONE]`, a finish reason, or Ollama's `done`) now
  fails with "stream ended before completion" instead of returning a partial
  reply as if it were whole.
- **OpenAI-compatible servers' error payloads surface.** An `{"error": ...}`
  chunk in a stream, or an error body with HTTP 200, is now reported (redacted
  and truncated) instead of being read as an empty reply.
- **`/undo` no longer half-restores.** When any checkpoint in the set cannot
  be restored, nothing is touched and every blocking file is named. Write
  failures are reported per file, and real errors are no longer reported as
  "made no file changes". Restores keep the file's original permissions and
  write through a symlink to its target instead of replacing the link.
- **`/undo git` only runs `git checkout -- .`**, as its prompt says. It no
  longer runs `git clean -fd`, which deleted untracked files, and a failing
  git command is now reported as an error.
- **An image in the first prompt no longer drops the system prompt.** Images
  are attached to the build turn's own message after the system prompt, with
  `/btw` and hook context included. Chat, PLAN and BRAINSTORM turns say the
  images were not sent instead of leaking them into a later turn.
- **Keys typed while the agent streams are no longer lost.** The interrupt
  check read pending key events and kept only Ctrl+C and Esc. It now goes
  through the same reader as type-ahead, which buffers every other key.
- **The composer and footer no longer get stray text.** The type-ahead and
  spinner threads painted at the same time as the main thread. Each frame is
  now drawn under one render lock and written in one piece.
- **A crash or a kill signal restores the terminal fully.** Mouse tracking,
  focus reporting, bracketed paste, scroll margins and the cursor shape are
  now reset too, so the shell no longer prints `^[[<35;...M` on every mouse
  move afterwards. The panic hook is installed once instead of once per
  screen switch.
- **Pasting mid-turn cleans text the same way as at the prompt.** Pasted
  line breaks become spaces and control characters are dropped in all three
  paste paths, which now share one function.
- **Symlinks followed by `..` can no longer escape the workspace.** Paths
  are resolved through the deepest existing directory before `..` is folded,
  so `link/../file` is checked where the OS would write it.

### Changed
- crates.io publishing in the release workflow now fails the run when it
  cannot get an OIDC token or a publish fails, instead of passing with a
  warning. Versions already on crates.io are still skipped.
- A failed push of a manual version bump now stops the publish workflow
  instead of publishing a version that has no commit or tag on `main`.
- The published npm manifest lists a per-platform package in
  `optionalDependencies` only when that exact version exists on npm, and
  the run warns with the one-time command that publishes the missing ones
  (`scripts/first-publish-platform-packages.sh`, which now accepts
  `NPM_TOKEN`). The committed `package.json` no longer pins them to 0.12.7,
  a version that was never published. Installs are unaffected: the launcher
  downloads the checksum-verified binary on first run.
- CI runs the Rust test suite on macOS as well as Linux, compiles the tests
  on Windows, and caches Rust builds.
- README: added Requirements, local model setup, and a Headless and CI
  section with flags and exit codes, and corrected how the Linux sandbox
  treats `/tmp`. RECOVERY.md now describes the optional sandbox.
- Removed `docs/AGENT_DEFINITIONS.md`, `docs/DEEP_AGENTS_CLI_UX.md` and
  `.env.example`, which described code that no longer exists, and stopped
  tracking the `.omc/` tool state directory.

[Unreleased]: https://github.com/Garretts-Apps/buildwithnexus/compare/v0.24.0...HEAD
[0.24.0]: https://github.com/Garretts-Apps/buildwithnexus/compare/v0.23.0...v0.24.0
[0.23.0]: https://github.com/Garretts-Apps/buildwithnexus/compare/v0.22.0...v0.23.0
[0.22.0]: https://github.com/Garretts-Apps/buildwithnexus/compare/v0.21.0...v0.22.0
[0.21.0]: https://github.com/Garretts-Apps/buildwithnexus/compare/v0.20.0...v0.21.0
[0.20.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.20.0
[0.19.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.19.0
[0.18.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.18.0
[0.17.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.17.0
[0.16.0]: https://github.com/Garretts-Apps/buildwithnexus/compare/v0.15.1...v0.16.0
[0.15.1]: https://github.com/Garretts-Apps/buildwithnexus/compare/v0.15.0...v0.15.1
[0.15.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.15.0
[0.14.10]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.10
[0.14.9]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.9
[0.14.8]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.8
[0.14.7]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.7
[0.14.6]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.6
[0.14.5]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.5
[0.14.4]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.4
[0.14.3]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.3


## [0.14.2] - 2026-09-29

The "first hour" release: fixes from walking the first run, the TUI and
headless runs as a new user would.

### Fixed
- **Headless first run no longer hangs on setup.** With no settings file and
  no terminal (CI, pipes, `docker run` without `-t`), `bwn run` used to print
  the interactive provider menu into the pipe and exit with "setup
  cancelled", even when `ANTHROPIC_API_KEY` was set or `--provider` was
  passed. It now uses `--provider`, or the first provider whose API key is in
  the environment, without writing any settings. With neither, it exits with
  a message that names the three ways to fix it.
- **The launcher's missing-binary message leads with the fix that works.**
  In a non-interactive shell it now points to `bwn --bootstrap` first,
  instead of telling you to reinstall a platform package that may not be
  published.
- **Slash commands typed after a BRAINSTORM answer run instead of going to
  the model.** BRAINSTORM (the starting mode) kept its own follow-up prompt
  open after each answer, so `/exit`, `/help`, `/model`, `/undo` and `!cmd`
  typed there were sent to the model as questions, and `/exit` did not exit.
  They now go to the main prompt.
- **The footer no longer says "working · Esc to interrupt" while it waits
  for you.** The spinner stayed up after every BRAINSTORM answer.
- **Enter runs a command you typed in full.** With the autocomplete popup
  open, `/mode build` + Enter inserted the highlighted suggestion and waited
  for a second Enter.
- **A local model server that is not running fails in about a second.** A
  refused connection to localhost used to be retried 14 times over roughly
  two minutes; it now stops after one retry and names the fix
  (`ollama serve`, start LM Studio's server, or `/model` for a new address).
- **Setup lists the models an OpenAI-compatible server offers.** For LM
  Studio, llama.cpp and custom endpoints, setup asked for a model name and
  suggested pulling Ollama models even when the server was running; it now
  reads the server's `/models` first.
- **Headless runs that could not apply changes no longer report success.**
  With `--permission-mode ask` and no terminal, every edit and command is
  blocked; the run now warns before it starts and exits with code 3 instead
  of printing "done" and exiting 0.
- **Piped output is plain text.** Colour codes are dropped when stdout is not
  a terminal (CI logs, redirects); set `FORCE_COLOR=1` to keep them.
- **PLAN and BRAINSTORM say why an edit was skipped.** The model and the
  user saw "read-only mode: mutation skipped" even with `ask` permission; the
  message now names the mode and how to leave it.
- `help` or `?` on its own opens `/help`; `bwn sessions` says when there are
  none and how to resume one; the footer drops the context gauge instead of
  cutting it off on narrow terminals.

[0.14.2]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.2

## [0.14.1] - 2026-09-24

### Security
- **rustls 0.23.41 → 0.23.45** (and rustls-webpki 0.103.13 → 0.103.15):
  fixes RUSTSEC-2026-0285, where TLS 1.3 handshake messages were accepted
  across encryption level boundaries (CVSS 5.3, medium). buildwithnexus
  talks to every hosted model provider over this TLS stack, so the fix is
  shipped as a patch release. No code changes.

[0.14.1]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.1

## [0.14.0] - 2026-09-23

The "see it" release: the terminal shows you the actual pixels of what you
attach, code and tables render the way an editor would, and the footer tells
you what the agent is doing while it works — without giving up a microsecond
of the streaming path.

### Added
- **Pixel-perfect inline images.** On kitty, Ghostty, and WezTerm builds with
  Unicode-placeholder support, an attached screenshot is uploaded once through
  the kitty graphics protocol and drawn at real resolution inside the
  transcript. The image rows are ordinary text (U+10EEEE placeholder cells),
  so they scroll, wrap, and repaint like any other line, work through tmux
  (`allow-passthrough on`), and are freed when you leave the screen. Every
  other truecolor terminal gets the half-block preview, now sized to the
  terminal (up to 160 columns × 48 rows) instead of a 64×36 thumbnail. PNGs
  are read natively — no ffmpeg needed for a pasted screenshot; JPEG, WebP,
  GIF and a video's first frame go through ffmpeg when it is installed.
  Settings key `images`: `auto` (default), `kitty`, `blocks`, `off`;
  `BWN_IMAGES` overrides it.
- **Images show the moment you paste.** `Ctrl+V` renders the clipboard
  screenshot immediately, above the composer, so you see what the model will
  see before you send — and it is not drawn a second time on submit.
- **Drop a file onto the terminal.** A pasted or drag-and-dropped path to an
  image or video (quoted, `file://`, `~/`, or shell-escaped, as macOS, iTerm2,
  and WezTerm produce) becomes an `@attachment` token and previews at once.
  Paths with spaces are quoted for you.
- **Syntax highlighting in code blocks.** Streamed and replied fenced blocks
  are highlighted for Rust, C/C++, JavaScript/TypeScript, Python, Go,
  Java/Kotlin/Swift, shell, Ruby/PHP/Lua, SQL, JSON, YAML, TOML, CSS, HTML
  and diffs — a zero-dependency lexer that runs once per block when the
  closing fence lands, never per token.
- **Markdown tables.** `| a | b |` blocks are collected while streaming and
  drawn as one aligned table: bold header, `─┼─` rule, `:--`/`:-:`/`--:`
  alignment, and columns that shrink with `…` instead of wrapping.
- **More markdown.** `---` rules, `####` headings, `- [ ]`/`- [x]` task
  lists, and `~~strikethrough~~`.
- **Live footer while the agent works.** A spinner, elapsed time, streamed
  tokens per second, and `Esc to interrupt` replace the idle footer text for
  the duration of a turn; the model name is always shown.
- **Desktop notification when a long turn ends.** After a turn of 8 s or
  more finishes while the terminal window is unfocused, buildwithnexus emits
  OSC 99 (kitty), OSC 777 (urxvt, VTE, WezTerm) and OSC 9 (iTerm2, WezTerm,
  Windows Terminal) plus BEL. Settings key `notify`: `auto` (default),
  `always`, `off`. Focus is tracked with CSI ?1004.
- **Taskbar progress.** Windows Terminal, Ghostty and ConEmu show an
  indeterminate progress state while the agent runs (OSC 9;4).

### Fixed
- **Scrolling back stays put.** Reading earlier output while the model
  streams no longer yanks the view: new rows raise the scroll offset by the
  same amount, so the row you were reading stays where it is.
- **Colour survives wrapping.** A styled span that wrapped onto a second row
  lost its colour on that row; the active SGR state is now replayed at each
  continuation row (this also keeps image rows intact on narrow terminals).
- The escape-sequence scanner understands APC, DCS, PM and SOS strings, so a
  graphics payload or a tmux passthrough never counts as visible width.
- Selection copy across an image row yields spaces, not placeholder bytes.
- The Ctrl+V attachment token is quoted when the temp path contains spaces
  (Windows).

[0.14.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.14.0

## [0.13.0] - 2026-09-08

The audit release: every claim on buildwithnexus.dev was checked against the
code, the gaps against other terminal agents were closed where they were
closable, and twelve bugs found along the way were fixed.

### Added
- **Full MCP client.** Servers under `mcp_servers` connect over stdio or
  Streamable HTTP, complete the `initialize` handshake, and discover tools
  with `tools/list`. Discovered tools are offered to the model as
  `mcp__<server>__<tool>` with the server's schema, pass through the
  permission gate (read-only when the server says `readOnlyHint`), and answer
  over a persistent connection. `/mcp`, `/mcp <name>`, `/mcp add|remove|reload`
  and `buildwithnexus mcp …` manage them; `doctor` connects to each.
- **Project instructions.** `AGENTS.md` (or `CLAUDE.md`) files from the git
  root down to the cwd, plus `~/.buildwithnexus/AGENTS.md`, are injected into
  every mode, sub-agent and headless run (32 KiB per file, 96 KiB total).
  `instruction_files` in settings changes the names. `/init` offers a starter.
- **Agent Skills.** `<name>/SKILL.md` folders with `name`/`description`
  frontmatter are discovered in `.buildwithnexus/skills`, `.claude/skills` and
  `.agents/skills` (project and home) and via `skill_dirs`; flat `.md` skills
  still work. Only name and description enter the context until loaded.
- **Token and cost accounting.** Server-reported usage from all three wire
  protocols feeds a session ledger: `/cost` shows tokens and an estimated
  price for known models (never a made-up one), `/context` uses measured
  prompt sizes, and `--max-budget-usd` / `max_budget_usd` stops the agent
  before the next request once the estimate passes the limit.
- **Reasoning depth.** `reasoning_effort` (`off` by default), `--effort`, and
  `/effort` map to adaptive thinking or thinking budgets on Claude,
  `reasoning_effort` on OpenAI reasoning models, and `think` on Ollama.
- **Opt-in OS sandbox for shell commands.** `"sandbox": "auto"|"require"`,
  `--sandbox`, `/sandbox`: `bwrap` on Linux, `sandbox-exec` on macOS; the
  filesystem is read-only outside the workspace and `/tmp`,
  `sandbox_network: false` cuts the network. Sandboxed commands are marked.
- **Headless plan.** `plan --yes|-y` auto-approves; without a TTY and without
  `--yes` it exits 2 at once. `--json` emits a `plan` event before executing.
- **check_work is enforced.** A BUILD turn that mutated files cannot finish
  without a build/test/lint pass; failures go back to the model for one more
  round. The verifier also runs for `--json` runs and emits a `verify` event.
- **Hooks.** Glob matchers (`*_file`, `mcp__*`), real `session_id`,
  `transcript_path` and `permission_mode` in every payload, `PrePrompt` and
  `SubagentStop` events, `Stop` in every mode, `SessionStart`/`SessionEnd`
  once per process.
- **Workflows** run while you are idle (a 1 s scheduler), up to
  `max_concurrent_workflows` (default 2) at once, and keep their logs in
  `~/.buildwithnexus/workflows/` across restarts.
- **Windows.** Clipboard image paste and text via PowerShell, `icacls` on the
  key file, `tasklist`/`taskkill` for background servers, Ctrl+Break and
  console-close terminal restore, PowerShell/cmd/Python/Git Bash hook scripts.
- `--` , `--yes`, `--effort`, `--max-budget-usd`, `--sandbox` in `--help`.

### Changed
- **BRAINSTORM is read-only**, as documented: it gets the read-only tool set
  and refuses mutations under every permission level; action requests still
  switch you to BUILD.
- **"Always allow" is per project** (`project_allowed` in user settings);
  `/permissions reset` forgets the current project's answers.
- **Local OpenAI-compatible servers get native tool schemas** (llama.cpp,
  LM Studio, vLLM, Ollama `/v1`); a 400 that names tools or templates triggers
  one tool-less retry that is remembered for the session.
- `auto_update: "install"` only applies to npm installs; cargo and source
  builds are capped to `notify`.
- Text attachments are capped at 256 KiB with a visible truncation marker and
  a warning instead of silently pasting the `@` token.
- `/verify` runs `check_work` and reports the test verdict explicitly.
- The `effort` settings key is retired (it was never read); reasoning depth
  lives in `reasoning_effort`.

### Fixed
- Readonly mode could execute an approved destructive command through the
  confirmation path.
- Ctrl+Q / Ctrl+X edited the newest queued message while auto-send took the
  oldest; both now act on the message that sends next.
- Ctrl+G flattened newlines from `$EDITOR`; multi-line results submit as a
  multi-line prompt.
- `/model http://host/v1 model` was routed to OpenRouter; URLs now select the
  custom endpoint.
- Unknown `--options` launched the TUI; they now exit 2 with a message.
- `/rules` claimed YAML support; JSON only, and unreadable rule files warn.
- Selection copy confirmation names OSC 52 and is suppressed on terminals
  known to drop it.
- Slash-command popup shows descriptions for skills and custom commands.
- Checkpoint directory comment named the wrong path.

### Documentation
- README and buildwithnexus.dev corrected: ~4 MB binary, incremental wrap
  cache (not incremental rendering), changed-span diffs, three wire
  protocols, update notices by default, first-run download install story,
  and the new features above.

[0.13.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.13.0

## [0.12.15] - 2026-09-08

### Fixed
- **Shift+Tab keeps your draft.** Cycling modes used to discard the composer,
  including the cursor position and any continuation lines entered with a
  trailing `\`. The draft, its lines, and the cursor now survive the mode
  change. Shift+Tab is ignored inside ordinary y/N and question prompts
  instead of cancelling them.
- **Autocomplete replaces the whole token.** Accepting a completion with the
  cursor mid-token (for example `/he|lp`) produced `/helplp`. Tab and Enter
  completion now replace the entire token and reuse an existing separator
  instead of inserting a second space.
- **Mouse selection around wide characters.** Drag and double-click selection
  now map terminal columns to characters, so text after CJK characters or
  emoji highlights and copies the right span, and combining marks stay
  attached to their base character.
- **npm launcher consumes `--bootstrap` consistently.** When a binary was
  already installed, `bwn --bootstrap ...` forwarded the flag to the native
  CLI, where it could be read as task text. The launcher now strips it in
  every case and preserves a literal `--bootstrap` after `--`.
- **CLI argument parsing.** Options that take a value (`--provider`,
  `--model`, `--permission-mode`, `--prompt`) now fail with exit code 2 when
  the value is missing or empty instead of silently consuming the next
  argument. `--` ends option parsing so a task can contain literal option
  names (including `--json`), and `--help` lists the global options.

### Added
- Regression coverage for the fixes above: Rust unit tests for the parser,
  completion, and selection helpers; a Node test for the npm launcher; and a
  PTY test that drives the real TUI. All three run in CI.

[0.12.15]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.15

## [0.12.14] - 2026-07-30

### Fixed
- **PLAN mode approval menu.** The approval popup renders in place above the
  composer (pre-reserved height, synchronized updates) instead of duplicating
  on Up/Down navigation. Esc or closing the menu cancels the plan instead of
  executing it, and the `exit_plan` log noise is gone. PLAN mode switches to
  BUILD automatically once the plan completes.
- **PLAN prompt quality.** Raw tool lists are rejected as plan steps, every
  valid step is accepted, and the PLAN system prompt requires a tech stack and
  file specs and asks about design choices and edge cases up front.
- **Composer.** Full editing keys, cursor movement, key repeat, and paste
  restored in the queued composer; flicker and missing character repaints
  eliminated; the composer stays interactive at all times and the
  "bwn is working" text is gone. Keystrokes typed during questions and menus
  are no longer delayed, duplicated, or lost.
- **`/model` menu** no longer duplicates entries, and the local server probe
  timeout is longer.
- Streamed code blocks no longer auto-copy to the clipboard.
- A full TUI audit pass closed 35 rendering, cursor, and input-handling
  findings.

[0.12.14]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.14

## [0.12.13] - 2026-07-29

### Fixed
- **Slash Commands Trailing Whitespace Guard (`/model`, `/mode`, `/permissions`):**
  Fixed whitespace handling so typing `/model ` (with trailing spaces) opens the interactive
  model selection dialog instead of skipping execution.

[0.12.13]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.13

## [0.12.12] - 2026-07-29

### Fixed & Enhanced
- **In-Place Menu Rendering (`/model`, `/mode`, `/permissions`):**
  TUI selection menus now update in-place using cursor movement, eliminating duplicated
  lists when navigating with Up/Down arrow keys. Upon selection, menus clear cleanly into a single confirmation line.
- **Auto `llama-server` Background Launcher:**
  Selecting a local GGUF model automatically checks ports 8080/1234/11434/8000. If no server is running, it finds `llama-server` on the host machine and launches it automatically in the background.
- **Cloud Provider Base URL Reset:**
  Swapping between cloud model providers automatically resets `base_url` to the target provider's default API endpoint.

[0.12.12]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.12

## [0.12.11] - 2026-07-29

### Added & Fixed
- **Interactive Slash Command Dialogs (`/model`, `/mode`, `/permissions`):**
  Commands like `/model`, `/mode`, and `/permissions` now pop interactive TUI dialogs
  navigable with `Up`/`Down` arrow keys (`j`/`k`) and `Enter` to select.
- **Strict Slash Command Handling:** Unrecognized commands (e.g. `/unknown`) show an error
  message instead of falling through as natural language prompts to the AI.
- **Immediate Cancellation (`Esc` & `Ctrl+C`):** Pressing `Esc` or `Ctrl+C` now aborts HTTP stream
  chunk reading and running child processes instantly. `Esc` preserves the message queue
  for the next queued task, while `Ctrl+C` clears the queue for a full stop.
- **Clean Footer Statusline:** Context & token usage (`ctx: 25% 32k/128k`) move to the footer
  statusline below the composer box, eliminating log clutter in the chat thread.

[0.12.11]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.11

## [0.12.10] - 2026-07-29

### Changed
- **First-run binary download is now automatic for interactive sessions.**
  When the platform binary is missing (platform packages not yet published,
  or installed with `--omit=optional`), `bwn` now downloads the
  checksum-verified binary from the GitHub release immediately instead of
  prompting `[y/N]`. The user already opted in by running
  `npm install -g buildwithnexus`. Non-TTY environments (CI, scripts, pipes)
  are unaffected — they still require `--bootstrap` or `BWN_ALLOW_BOOTSTRAP=1`.

[0.12.10]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.10

## [0.12.9] - 2026-07-29

### Fixed
- **Brainstorm mode no longer auto-switches to Build on greetings.** Saying
  "hi" (or any short greeting) while in Brainstorm mode previously fell through
  to `run_brainstorm`, where the LLM could emit `[SUGGEST:BUILD]` and trigger
  a mode change. Simple conversational inputs are now detected before the
  Brainstorm early-return and are handled by the lightweight chat loop
  regardless of current mode.
- **Sessions no longer start in Build mode.** The default mode is now
  Brainstorm, so launching bwn and typing a casual message no longer kicks
  off an agentic build run.

[0.12.9]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.9

## [0.12.8] - 2026-07-29

### Changed
- **bwn has a personality now — it's a partner, not a job title.** In PLAN
  mode a casual aside like "do you know any jokes?" used to get a stiff,
  robotic refusal ("I am a planning engineer and I don't have the ability to
  tell jokes"). A shared voice is now injected ahead of every mode — build,
  plan, brainstorm, chat — establishing bwn as a coding *partner* (it builds
  autonomously, brainstorms, or plans *with* you), plain-spoken and dry, that
  answers a greeting or a joke like a person would before getting back to
  work. The old "planning engineer" / "senior software engineer" job-title
  framing is gone. Wit stays in the conversation and out of error paths.
- **PLAN mode no longer forces a plan onto non-tasks.** A greeting, a joke,
  an identity question, or a creative aside gets a short natural reply instead
  of being pushed through the plan-or-refuse machinery; only concrete
  workspace tasks are decomposed into steps.

### Added
- **`check_work` — a one-call "does my change actually work?" button.** It
  auto-detects the project (Cargo, npm/pnpm/yarn, Python, Go) and runs its
  build, tests, and linter, returning a concise pass/fail report. A missing
  linter is reported as skipped, never a false failure. BUILD mode is now told
  to check its work before finishing, and never to claim a check passed that
  it didn't run.

### Fixed
- **A long BUILD turn lands gracefully instead of erroring at the step
  budget.** Reaching the per-turn step limit used to surface a raw
  "reached the 30-step limit without finishing" error. The budget is larger
  now, a wrap-up nudge fires one step before it runs out, and if the work is
  still going it ends with an honest summary of what got done and the exact
  next step — never a scary error for simply doing a lot.

[0.12.8]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.8

## [0.12.7] - 2026-07-21

### Changed
- **The thinking stream renders markdown as formatted text.** Headings,
  `**bold**`, `*italic*`, `` `code` ``, bullets, and quotes in the model's
  reasoning showed their raw markers; they now render as real styling, kept
  in the muted thinking palette so reasoning stays visually quiet. Lines are
  buffered to their newline before rendering, so a half-streamed span never
  flashes as raw text.

### Fixed
- **No more whole-screen flashes, and the queued-prompt bar always shows.**
  The terminal's scroll region is sized from the reserved rows, which grow
  when you queue a prompt — but it was only re-applied on launch and resize,
  never when a prompt was queued mid-stream. The stale region let streaming
  output scroll over the queued-composer row (it would vanish, notably on
  Ghostty) and occasionally scroll the whole screen (a visible flash). The
  region is now re-asserted whenever the reserved-row count changes, and the
  queued-composer row paints as one atomic frame.

[0.12.7]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.7

## [0.12.6] - 2026-07-18

### Added
- **A killed TUI restores your terminal.** SIGTERM, SIGHUP, SIGINT, and
  SIGQUIT now run an async-signal-safe handler that leaves the alternate
  screen, shows the cursor, disables mouse/paste reporting, and restores the
  pre-raw terminal settings before exiting — no more `reset` after an external
  kill. Adds `libc` as a unix-only direct dependency (it was already in the
  tree via crossterm), making it six direct dependencies.
- **`doctor` now probes your configured provider live.** A `provider` line
  runs the same one-token validation `/model` uses — a present-but-rejected
  key, a wrong model name, or an unreachable server shows up in `doctor`
  instead of on your next prompt. Ollama is probed for free via its API;
  hosted providers pay one output token, which is what a diagnostic command
  is for.

### Changed
- **`/undo git` and `/undo all` now confirm before destroying work.** Every
  file write asks first — but the two most destructive commands didn't:
  `/undo git` silently discarded ALL unstaged changes (including your hand
  edits), and `/undo all` rewound 24 hours of checkpoints unprompted. Both
  now state exactly what they're about to do (`/undo all` lists the files)
  and require a `[y/N]`.
- **Readable dim text.** Tokyo Night's classic comment color (#565f89)
  measured 2.76:1 against the background — below the WCAG AA minimum and
  genuinely hard to read for tips, hints, paths, and help text. Secondary
  text is now #7e88b3 (4.93:1): same blue-violet comment family, still
  clearly quieter than body text. Status meaning never relies on color
  alone (✓/✗/⚠ glyphs, +/- diff gutters), and the error red is Tokyo
  Night's pink-red, which stays distinct under red-green color blindness.
- **"Write a poem" no longer gets nudged into writing files.** The
  explain-vs-act nudge now requires workspace evidence in the task (a path,
  file, project, bug, …) on top of an imperative verb — a chat deliverable
  like "write a poem about pirates" is answered in the transcript, while
  "write a poem to pirates.txt" still acts on the file.

### Fixed
- **Settings, API keys, memory, history, and checkpoints are written
  atomically too** — and the key store's permissions are now tightened on
  the temp file *before* it becomes visible, so `.env.keys` is never
  world-readable, even for an instant. Checkpoint restores are atomic as
  well: recovery can't truncate the file it's recovering.
- **All file writes in the tool layer are atomic.** `write_file`,
  `edit_file`, `multi_edit`, `create_docx`, artifact writes, and the editor
  tools wrote directly to the destination — a crash or power loss mid-write
  could leave a truncated file. Every content write now goes through
  same-directory temp + rename (which also can't split a file across
  filesystems), and the destination's permissions are copied onto the
  replacement, so editing a script no longer risks silently stripping its
  executable bit.

[0.12.6]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.6

## [0.12.5] - 2026-07-19

### Added
- **Startup tips** — one rotating dim line under the banner: half real tips
  (Shift+Tab modes, Ctrl+V screenshots, /checkpoint), half personality
  ("bwn started faster than you read this sentence"). Jokes live here and
  only here — error messages stay strictly business.
- **The letsbeheroes skill collection** — eight bundled process skills
  (`/letsbeheroes`, `/hero-brainstorm`, `/hero-plan`, `/hero-execute`,
  `/hero-debug`, `/hero-ship`, `/hero-wait`, `/hero-subagents`) that encode
  the working discipline: brainstorm → plan → execute → debug → verify,
  plus condition-based waiting and subagent delegation.
- **Any OpenAI-compatible endpoint as a provider** — new `custom` preset for
  vLLM / TGI / LiteLLM / gateways: `/model` takes `<url> <model>` directly or
  walks through URL, optional `CUSTOM_API_KEY`, and model name. A configured
  key is never sent over plain HTTP to a non-loopback host.
- **Any OpenRouter model** — `/model org/model` (e.g. `meta-llama/…`,
  `google/gemini-2.5-pro`) routes to OpenRouter automatically.

### Fixed
- **Pending `/schedule` and `/loop` workflows survive restarts.** They lived
  only in process memory, so quitting, crashing, or resuming a session
  silently discarded them. Pending workflows now persist to
  `~/.buildwithnexus/workflows.json` (atomic writes, file removed when the
  queue is empty) and are restored at the next interactive launch with a
  visible "⟳ restored N scheduled workflows" notice. Loop iteration counts
  and next-fire times carry over; headless workflow subprocesses never touch
  the store.
- **Bare `/undo` now reverts the whole last agent turn.** After a partial
  multi-file edit (the agent changed three files and broke two, or Esc landed
  mid-batch), `/undo` used to restore only the single most-recent checkpoint —
  it looked like an undo while quietly leaving the other files changed. Bare
  `/undo` now restores every file the last agent turn touched, in the right
  order even when one file was edited several times; `latest` keeps the old
  single-checkpoint behavior.
- **Rapid multi-file batches no longer lose checkpoints.** Checkpoint ids
  were timestamp-only, so several writes in the same millisecond overwrote
  each other's snapshots on disk — some files in a fast batch were silently
  unrecoverable. Ids now carry a sequence number, which also makes restore
  ordering deterministic within a millisecond.
- **Malformed tagged tool calls are reprompted, not presented as answers.**
  When a local model emits a tool call as tagged text (`<tool_call>{…}`) and
  the JSON inside is broken or cut off, the agent loop previously treated the
  raw markup as the final answer and stopped. It now detects the failed tool
  intent, feeds the model one corrective message ("re-emit as exactly one
  JSON object…"), and only then gives up — bounded to a single retry so a
  model that can't produce valid JSON still terminates.
- **`/model` now swaps providers, not just the model string.** Picking an
  Ollama or OpenAI model while on Anthropic previously sent the new name to
  the old provider's API. The picker now maps every choice to the provider
  that serves it, walks you through a missing API key on the spot, checks
  that Ollama is reachable and actually has the model (with install/pull
  steps when not), and keeps the current model on any failure instead of
  reporting a successful swap that would break the next prompt.
- **"✓ hot-swapped" is only printed after live validation.** Every swap
  (except Ollama, which is validated via its API beforehand) runs a one-token
  probe through the real request path first — a rejected key, an unknown
  model name, or an unreachable server fails the swap on the spot with a
  targeted hint, instead of surfacing as a raw HTTP error on your next
  prompt.
- **Broken settings files are now diagnosed, never silently dropped.** A JSON
  typo in any settings file previously made the CLI act as if you'd never
  configured it — and first-run onboarding could then overwrite your config.
  Startup now prints one warning per unusable file with the exact line and
  column, refuses to re-onboard while broken files exist, and
  `buildwithnexus doctor` lists every settings file with its parse status.

[0.12.5]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.5

## [0.12.4] - 2026-07-16

### Fixed
- **The first-run `[y/N]` consent prompt now actually waits on macOS.** Node
  keeps a TTY stdin in non-blocking mode, so the launcher's synchronous read
  threw `EAGAIN` and fell through to "native binary not found" before you
  could answer. The prompt now reads from a fresh blocking `/dev/tty` handle
  (falling back to stdin where `/dev/tty` doesn't exist, e.g. Windows).

[0.12.4]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.4

## [0.12.3] - 2026-07-14

### Changed
- **Auto-update now defaults to notify-only.** New `auto_update` setting in
  `settings.json`: `"off"` (no check, no notices), `"notify"` (daily check,
  one-line startup notice, never installs — the default), `"install"` (the
  previous behavior: silent background `npm install -g`). `BWN_NO_AUTO_UPDATE=1`
  still works and caps `"install"` back to `"notify"`. A tool that edits files
  and runs commands should not change its own executable without being asked.
- **First-run binary download requires explicit consent.** When the platform
  package is absent, the launcher now asks `[y/N]` on a TTY, or requires
  `bwn --bootstrap` / `BWN_ALLOW_BOOTSTRAP=1` in non-interactive use — it no
  longer downloads automatically.

[0.12.3]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.3

## [0.12.2] - 2026-07-14

### Fixed
- **Bundle analyzers work now.** Added a `browser` field pointing at a
  dependency-free stub entry (`index.browser.js`) — tools like bundlephobia
  that webpack-bundle the package no longer fail on `child_process` and the
  platform binary packages the Node entry resolves. The stub exposes
  `{ version }` and throws clearly if the CLI surface is called in a browser.
- Publish workflow: the crates.io "already published" check queried the local
  workspace instead of the registry (`cargo info` resolves workspace members
  locally), silently skipping real publishes. It now asks the sparse index.

[0.12.2]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.2

## [0.12.1] - 2026-07-14

Supply-chain hardening: the npm install is now inert and auditable at a glance.

### Changed
- **Per-platform binary packages.** The prebuilt binary ships as five
  `buildwithnexus-<os>-<cpu>` packages selected automatically via
  `optionalDependencies` (the esbuild pattern). The main package is ~7 readable
  files with **no install scripts, no network code, no shell-outs (beyond
  spawning the CLI itself), no bundled sources, no eval** — supply-chain
  scanners have nothing to flag. Binaries are SHA-256-verified when packaged
  and carry build-provenance attestations.
- **Auto-update moved into the binary.** The daily npm-registry check and
  silent `npm install -g` refresh now run inside the CLI (background thread,
  never blocks startup) instead of the npm wrapper. `BWN_NO_AUTO_UPDATE=1`
  still disables installs; an update notice prints on the next launch.
- Installs with `--omit=optional` skip the platform binary; point `BWN_BIN`
  at a self-built binary (documented in the launcher's error message and at
  buildwithnexus.dev/docs/install).
- Added a `main` entry point (`index.js`) with a tiny programmatic API
  ({ version, binaryPath, run }) so bundle analyzers stop erroring on the
  bin-only package.

[0.12.1]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.1

## [0.12.0] - 2026-07-14

The Ferrari release: a full UI/UX overhaul — instant, multimodal, and clean.

### Added
- **Live slash-command autocomplete.** Typing `/` (or `@`, or a sub-argument)
  opens a popup above the composer with one-line descriptions for all built-in
  commands; ↑/↓ navigate, Tab/Enter accept, Esc dismisses. Removed the ghost
  commands (`/effort`, `/plugin`, `/marketplace`) that autocomplete offered but
  no handler implemented.
- **True multimodal input.** `Ctrl+V` pastes clipboard images (Wayland/X11/
  macOS/WSL) as attachments; `@clip.mp4` (and other containers) is parsed with
  ffmpeg/ffprobe into up to 8 evenly-sampled frames plus a metadata block.
  Both are gated on a per-model vision-capability check — text-only models get
  an explicit notice instead of silently dropped images.
- **Clickable files and links (OSC 8).** Markdown links and `⏺ edit/write`
  headers are terminal hyperlinks: click a path to open the file in the OS
  default app. The ANSI scanners learned OSC strings so links cost zero
  display columns.
- **npm auto-update.** A detached background process checks the registry at
  most once a day and silently installs newer versions; the next launch prints
  a one-line notice. Opt out with `BWN_NO_AUTO_UPDATE=1`. Startup never waits
  on the network.
- **Esc interrupts the agent** (with queued prompts auto-sending next turn),
  double-click word / triple-click line selection with a soft theme highlight
  and a "⎘ copied" footer flash, prefix-filtered ↑ history that preserves the
  in-progress draft, Ctrl/Alt+←→ word jumps, and mode-aware cursor shapes
  (accent bar / vim block / visual underline) hidden while the agent works.

### Changed
- **GitHub-grade diffs.** One renderer for edit previews, write previews, and
  applied changes: dual line-number gutter, background-tinted rows, word-level
  change emphasis on replacement pairs, hunk elision, and a 40-row cap.
  `NO_COLOR` keeps signed `- / +` text.
- **Bordered composer box** (opencode-style) with the spinner inside showing
  elapsed seconds and an interrupt hint; minimal banner (gradient wordmark +
  aligned model/cwd/mode rows) replacing the emoji-heavy boxed header.
- **Grouped, auto-aligned `/help`**, rendered markdown for `/verify`, rule
  violations, `/agents`, and `/memory` (no more raw `##`/`**`), human-readable
  verification statuses, and a consistent `✓ / ✗ / ⚠ / ⟳` message vocabulary.
- Removed fabricated telemetry: the hardcoded `est. cost` figure and the
  tok/s badge derived from character counts are gone; the context meter shows
  only real used/total tokens.

### Fixed
- Tool denials rendered dim-grey (now red); failed background workflows were
  announced in success-green; a raw `eprintln!` corrupted the alt-screen
  during `/resume`; HTTP retries were silent for up to 10s (now a visible
  `⟳ retrying` line); tool previews and the permission prompt could smear a
  multi-line command across the screen (capped at 80 cols, prompt legend on
  its own line).

### Performance
- **~215× faster streaming renders.** The renderer re-wrapped the entire
  transcript on every streamed chunk/keystroke/scroll; now each line wraps
  once (incremental cache), repaints are coalesced to ~60fps and applied as
  atomic frames (DEC 2026), and multi-line blocks (diffs, code, command
  output) paint in one repaint instead of one per row.
- Instant startup: dependency probes moved off the critical path; the screen
  paints chrome immediately so there is never a black frame.

[0.12.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.12.0

## [0.11.4] - 2026-07-07

Gemma local-model support, from a real gemma-2-2b-it session on llama.cpp.

### Added
- **Parse Gemma's `tool_code` tool-call format.** Gemma emits tool calls as a
  ```` ```tool_code ```` fenced Python call — `write_file("/p", """…""")`,
  sometimes wrapped in `print(...)`. The harness only understood JSON/`<tools>`,
  so it treated the call as prose and (eventually) published an empty artifact.
  The recovery parser now handles the Python-call syntax: it unwraps `print()`,
  splits arguments while skipping triple/single/double-quoted strings, and maps
  keyword and positional args through each tool's signature. Verified: Gemma's
  `write_file` now executes on the first attempt.

### Fixed
- **Gemma multi-turn no longer crashes on the chat template.** Gemma's llama.cpp
  template rejects the `system`/`tool` roles and requires strictly alternating
  user/assistant turns, so any turn carrying a tool result 400'd and the agentic
  loop died after one step. On such a template error the OpenAI-compatible path
  now retries once with a flattened, strictly-alternating message body. (qwen's
  template accepts the standard roles, so its path is unchanged.)

[0.11.4]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.11.4

## [0.11.3] - 2026-07-07

Small-model BUILD reliability, from a real qwen2.5-coder-1.5b session that
looped instead of building a page.

### Fixed
- **Small models no longer stall on the clarifying-question tool.** The
  `question` tool is dropped from the compact (local/small-model) tool set — a
  1.5B model was re-asking "use a framework?" endlessly instead of building. It
  now acts on sensible defaults; larger models and PLAN mode keep the tool.
- **Question answers now echo what you type.** The answer prompt was a
  multi-line string, which mis-positioned the alt-screen composer cursor and
  hid typed input. The question prints on its own line and the answer is read
  with a single-line prompt.
- **HTML artifacts that link a local stylesheet are rejected** with an
  actionable message (name the file, inline the CSS), mirroring the existing
  local-`<script src>` check; the too-small message now explicitly demands a
  single self-contained file with no external links.

[0.11.3]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.11.3

## [0.11.2] - 2026-07-07

Document generation, web-content quality, TUI, and small-model streaming
refinements — all additive fixes, no breaking changes.

### Added
- **Rich Word document generation.** `create_docx` now renders inline markdown
  (`**bold**`, `*italic*`, `` `code` ``) as real Word runs instead of literal
  asterisks, and converts markdown tables (`| col | col |`) into bordered Word
  tables with a bold header row. Emphasis is conservative — arithmetic like
  `5 * 3`, glob patterns, and `snake_case` are left untouched.
- **Structured web search.** `web_search` returns numbered `title / url /
  snippet` results (recovering the real target URL from DuckDuckGo's redirect
  wrapper) instead of the raw page run through an HTML stripper — far easier for
  small models to read. Falls back to the stripped text if the markup changes.

### Fixed
- **Numeric HTML entities in fetched content.** `strip_html` and the search
  parser now decode decimal/hex character references (`&#8217;`, `&#x2019;`,
  `&mdash;`), so fetched pages and snippets no longer show garbled curly quotes
  and dashes.
- **TUI markdown emphasis.** An unbalanced `` ` ``, `**`, or single `*` (e.g.
  `5 * 3`) no longer styles the rest of the line — the inline renderer only
  opens a style when a matching closer exists ahead and the marker flanks
  non-space text.
- **`<think>` reasoning leakage.** Reasoning models (DeepSeek-R1 distills, Qwen
  thinking variants) that emit `<think>…</think>` inline in content no longer
  leak that into the final answer or written files: it's stripped on the
  non-streaming parse path, and a `<think>`/`</think>` tag split across streaming
  chunks (routine with token-by-token local streaming) is now reassembled
  instead of leaking a partial marker.

[0.11.2]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.11.2

## [0.11.1] - 2026-07-07

### Fixed
- **Qwen2.5-Coder tool calls now work on llama.cpp/Ollama.** Small local coder
  models emit tool calls as `<tools>{…}</tools>` / `<tool_call>{…}</tool_call>`
  text in the message content rather than as native `tool_calls`. The text
  recovery parser only understood bare or ```json-fenced JSON, so these calls
  were treated as prose and the model never acted (an end-to-end run against
  qwen2.5-coder-1.5b produced no file). The parser now strips the XML tool tags
  and extracts a string-aware balanced JSON object, so a `content` field full of
  CSS `{ }` braces no longer truncates the parse. Also recovers a bare JSON
  object embedded after a leading sentence.

[0.11.1]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.11.1

## [0.11.0] - 2026-07-06

Reliability, small-open-weight-model support, and TUI UX overhaul. Grounded in a
full-codebase review plus field research on what opencode / vtcode / aider /
cline ship for weak models.

### Added
- **Native Ollama protocol** (`/api/chat`): detects the model's real context
  window via `/api/show` and sets `num_ctx`, eliminating Ollama's silent
  front-of-prompt truncation — the single biggest measured quality loss for
  local models. Sends `repeat_penalty: 1.0` and a low default temperature.
  `…/v1` base URLs stay on the OpenAI-compatible path for backward compatibility.
- **Live colored diffs** rendered in the TUI as files are written and edited
  (`+`/`-` hunks with add/remove counts), replacing opaque tool-call lines.
- **Markdown rendering on every output path**, including streaming — headings,
  bold/italic, inline code, lists, and fenced **code blocks** now render instead
  of showing raw markdown.
- **Auto mode-switching**: a build/plan request made in BRAINSTORM escalates to
  the appropriate mode instead of only chatting about it.
- **"Act, don't explain" nudge**: an imperative task answered with prose-only
  instructions is pushed to actually use its tools.
- **Tiered lenient edit apply**: whitespace/indentation-tolerant matching
  auto-rescues near-miss edits from weak models; similarity matches remain
  diagnostic-only.
- Configurable `temperature`, `max_tokens`, and `context_tokens` settings.
- CI now runs `cargo fmt --check` and `cargo audit`.

### Changed
- `Reply` carries a normalized `stop_reason` across both wire protocols;
  `max_tokens` truncation now triggers a bounded continuation instead of
  processing a truncated response.
- Retry policy is status-code-based and covers HTTP 529, honors `Retry-After`.
- Loop guard counts only repeated errors/no-ops (threshold 3), nudges once, then
  stops honestly — legitimate re-reads no longer end sessions.
- Compaction can no longer sever `tool_use`/`tool_result` pairs, always pins the
  original task, and preserves the recent tail; context-overflow errors
  force-compact and retry.
- Verifier is wired to real tool-call and changed-file data and feeds violations
  back to the model.
- System prompt restructured: role/mode contract first, deduplicated,
  game/artifact guidance gated on task type, standing rules dump removed.
- Compact tool set now applies to all local-context models.
- Command output truncation keeps head **and** tail so failing-test summaries and
  exit codes survive; `run_command`/`python_tool` gain a 120s timeout.
- Ask-mode auto-allow list trimmed from 44 commands to 15 read-only ones.
- Rewrote `SECURITY.md` (it described the removed Python/NEXUS package) and
  corrected `README.md` drift.

### Fixed
- **Truncated streamed tool-call JSON no longer executes with empty input** — it
  surfaces as an invalid-arguments error fed back to the model.
- **Removed the auto-repair hijacks** that overwrote correct model output with
  literal task substrings and rewrote shell commands into file writes.
- **Removed the hardcoded "fallback canvas game"** that shipped unrelated code as
  a successful result; artifact rejections now report the exact reason and retry.
- **Artifact validator** no longer rejects valid apps over `...`/`todo`
  substrings; rejections quote the offending snippet and the exact rule.
- **Queued-message TUI deadlock** on edit/remove/consume during streaming.
- **`/undo` no longer truncates** binary or oversized files.
- Display-width-aware wrapping (emoji/CJK), atomic session saves, hook-execution
  watchdog with distinct failure codes, and edit-mismatch diagnostics that point
  at the closest near-match.
- Read-only command classifier hardened against `;`/`|`/redirection smuggling,
  `sed -i`, `find -delete`, and `git clean`; mutating file tools are confined to
  the working directory.

[0.11.0]: https://github.com/Garretts-Apps/buildwithnexus/releases/tag/v0.11.0
