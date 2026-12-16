# mdame — spec

Architecture, API, protocol and library choices signed off by the owner on 14 October 2026.

## How to use this document

This is the spec for mdame, a from-scratch rebuild of mdlive as a local markdown viewer and editor served to the browser by a Rust binary. It records what was decided, why, and what is still open. It is the source of truth: update it in the same commit as any decision change.

The owner wants to own the architecture and the design, and to use the build as a Rust learning exercise. Work goes in this order:

1. **Architecture review with the owner.** Done 14 October 2026; see the review log at the end.
2. **Design work with the owner.** The Front end and design section is a brief, not a design. Explore it together before building UI.
3. **Build milestone by milestone.** Each milestone ends with something usable and a short review.

Throughout, the owner writes or closely reviews the Rust. The session explains idioms, proposes structure and reviews code rather than producing large unreviewed changes.

| Area | Status |
| --- | --- |
| Feature scope | Decided by the owner; Later items open |
| Architecture, API, protocol | Signed off 14 October 2026 |
| Library choices | Signed off 14 October 2026 |
| Security model | Signed off 15 October 2026; security reviews continue during the build |
| Visual design and interaction | Wireframes signed off 15 October 2026, to adjust during testing; themes open |

## Context

The rebuild replaces [bearded-giant/mdlive](https://github.com/bearded-giant/mdlive) v2.3.13 with a smaller app built from specialised, well-tested libraries. mdlive is itself a fork of Jose Fernandez's [mdserve](https://github.com/jfernandez/mdserve). Both are MIT licensed: keep their copyright notices in any file that copies code from them, and credit both in the README.

**What mdlive is today.** An axum server that renders markdown to HTML, keeps every file pre-rendered in memory behind one mutex, watches the folder with `notify`, and tells browsers to reload over a WebSocket. Around 12,600 lines excluding tests:

| Part | Lines |
| --- | --- |
| Rust server, 15 files | 4,608 |
| CSS inside `templates/main.html` | about 2,600 |
| JS and markup inside `templates/main.html` | about 4,560 |
| Tauri desktop app | 810 |

**Why rebuild rather than patch.** The owner opened two issues: [#14](https://github.com/bearded-giant/mdlive/issues/14), CodeMirror 6 in the editor, and [#15](https://github.com/bearded-giant/mdlive/issues/15), user themes from a config file or `--css` flag. Neither fits the current shape:

- The whole UI is one 7,161-line MiniJinja template with no build step, so an ES-module library like CodeMirror 6 has no place to go.
- Themes are five hard-coded CSS blocks, plus a hard-coded list in JS for the Mermaid theme.
- View mode renders in Rust (`markdown` crate) while the editor preview renders with marked.js in the browser, so the preview can disagree with the view.
- Any file change sends one global Reload, and every tab does a full page load.
- Launching has up to five fallback paths across three process models (one-shot server, daemon, Tauri app with a server per window) plus a launchd service.

## Goals, non-goals and principles

The goal is a local markdown workspace in the browser that the owner fully understands, with a real editor and their own themes, at a fraction of the current size.

**Goals**

- Read and edit a folder of markdown and text files in the browser, with live updates when files change on disk, for example while an AI agent writes them.
- One markdown renderer, in Rust, so the view and the editor preview always match.
- CodeMirror 6 editor with markdown highlighting (issue #14).
- Themes as plain CSS files, including user themes from a config folder (issue #15).
- Safe by default: no other website and no other device can touch files unless the owner allows it.
- A codebase small enough to read in an afternoon.

**Non-goals for v1**

- Desktop app, menus or native windows. The browser is the app.
- Tabs for several open files.
- Multi-user editing or conflict resolution beyond a "changed on disk" notice.
- A documentation-site generator, plugins or extensions.
- Windows support is welcome but not a target. Linux and macOS are, with CI on both (macOS since 29 October 2026).

**Principles**

- **One thing, one library.** Prefer a focused, well-tested crate or package over custom code; write custom code only where a library would be heavier than the feature.
- **Server owns files, browser owns presentation.** The server reads, writes, renders and watches; the browser lays out, edits and themes.
- **Patch, don't reload.** File changes update only what changed, keeping scroll and state.
- **Every feature earns its code.** If a feature needs a new subsystem, it goes to Later.
- **What the browser or the terminal already does, mdame does not rebuild.** Browser tabs are the tabs, and browser zoom is the font size. Find and print come from the browser. Renames, moves, deletes and git happen in the terminal, and mdame follows them. Decided on 3 November 2026.
- **Learning first.** Code is idiomatic and explained; no clever abstractions the owner hasn't chosen.

## Feature scope

v1 is the owner's Keep list from the feature checklist, plus a few nearly free items promoted from Later and a few simplifications agreed afterwards.

### v1

**Launching.** `mdame <folder>` opens that folder, and `mdame <file>` opens its folder with that file shown first. `mdame` with no path opens the current folder. One workspace per launch. Flags: `-H` bind address, `-p` port with fallback to the next free one, `--no-open`, `--read-only`, `--reuse`, `-v` verbose logging. Opens the browser on start. If a running mdame serves the path, `mdame <path>` opens a new tab on that mdame instead, then exits: see Handoff to a running mdame, under Architecture. `-p`, `-H` and `--read-only` each ask for a new mdame. With `--reuse`, the command fails if no running mdame serves the path, instead of starting one. Ships as a single binary with all assets embedded.

**Viewing.** GitHub-flavoured markdown, raw HTML (sanitized), front matter hidden, highlighted code blocks with a copy button, Mermaid in fenced blocks and `.mmd` files, images from the workspace, text, JSON, YAML and TOML shown highlighted, GraphQL as plain text, CSV as a table, a 1 MB render guard, a not-found page and an empty-workspace page. Find in page uses the browser's own Cmd/Ctrl+F. An outline beside the content lists the headings of the file.

**Live updates.** Content updates in place when a file changes, new and removed files and folders show in the sidebar, editors' save-by-rename is handled, images refresh, scroll position is kept, the current view follows a rename, and the editor shows a "changed on disk" notice.

**Sidebar.** Collapsible folder tree with remembered open folders, drag to resize, hide/show with `b`, fuzzy filter with `/`, sort by name or modified in either direction, current file highlighted, file-type icons. Row hover buttons: new file in this folder, copy path.

**Status bar actions.** Edit, copy raw content, copy path, revisions.

**Editor.** CodeMirror 6 with markdown highlighting, opened with `e`. Split view with draggable divider, show/hide preview, line numbers, scroll sync, Cmd/Ctrl+S and a Save button, Esc to close, Cmd/Ctrl+B and I, Tab inserts two spaces, unsaved dot and leave-page warning, last-modified time in the status bar. The browser's spellcheck, with a toggle.

**Revisions.** Snapshot on every save that changes the file. `h` or `r` from view or editor opens the editor in diff mode: an inline diff against a revision picked from a list, then Restore, which puts its text in the editor and saves it (snapshots the current version first, so it is undoable). Automatic pruning to the last N snapshots per file.

**Look and feel.** A View options menu: the theme (built-in light and dark, plus any user theme in `~/.config/mdame/themes/`), the content width, and the toggles of the outline and of the spellcheck. A shortcut help dialog (`?`), with a footer line for the version and links. Status bar (workspace, file, edit mode, version, file actions), dialogs on the native `<dialog>` element.

**Agent workflow.** Added on 29 October 2026 so that v1 is ready for a Show HN, and settled on 3 November 2026:

- The tree shows every markdown file in hidden folders, at any depth. Agents write their plans and specs there, under `.claude`, `.kiro`, `.cursor` or `.github`. The editor edits them too. Other types in hidden folders stay hidden, and `.git` and `.mdame` stay out.
- Changes: the status bar lists the markdown files that changed on disk while the tab was open, so the file that an agent writes is one click away.
- Change bars: each block that changed since you last saw the file gets a bar in the margin, as in a git gutter. Diff mode compares the text with that version, and can restore it.
- Search: a panel searches the contents of the files, and shows the matching lines beside the list of files.

**Distribution.** Release binaries for Linux and macOS through dist (formerly cargo-dist), and a Homebrew tap. The Linux binaries are static, built with musl, so one file runs on any distribution. The binaries are stripped of their symbols, and each archive has an attestation of its build, which `gh attestation verify` checks. Each archive carries the licence texts of the Rust crates, written at the release. The release notes are the version's section of `CHANGELOG.md`. No install script: in `~/.local/bin`, the script of dist 0.33 takes over the PATH setup of other tools that dist built, such as uv. A public GitHub repository, and the crate on crates.io.

### Later, by cost

Milestone 12 takes six small items and two medium ones: arrow keys in the sidebar tree, side-by-side diff, the mono toggle, the Catppuccin and Minimal themes, the print stylesheet, word count, wide blocks, and pasting or dropping an image. Milestone 15 takes custom key bindings, new file with `n`, vim key bindings, read-only mode, copy as quote, and the handoff to a running mdame. Toasts and the launchd service wait.

| Item | Cost | Notes |
| --- | --- | --- |
| Custom key bindings | Small | A `[keys]` table in `config.toml` mapping action names to keys, sent in `/api/state`; `keys.ts` builds its map from it. Two actions on one key stop mdame at start. Done in milestone 15: the server merges the table with the defaults, since it needs them to find two actions on one key, and sends every action. See Config under On-disk formats |
| Alternative built-in themes: Catppuccin (Latte, Frappé, Macchiato, Mocha) and Minimal | Small | Extra CSS files. Catppuccin from its official palette and style guide, with `subtext1` as muted text in Latte (5.53:1; `subtext0` fails at 4.37). Minimal from its default HSL formulas, with Primer's code colours since it has none. Colours that fail the contrast checks are adjusted: see Design decisions. Both MIT |
| New file with `n`, new-file editor | Small | Reuses the folder hover action. Done in milestone 15: the dialog starts in the folder of the focused row of the tree, else in the folder of the open file |
| Arrow keys in the sidebar tree | Small | ↑↓ move between the visible rows. → opens a folder, or moves to its first row if it is open. ← closes a folder, or moves to the parent folder. Enter opens the file. As in the WAI-ARIA tree pattern. The filter's ↑↓ stay as they are |
| Side-by-side diff in diff mode | Small | `MergeView` from `@codemirror/merge`, already a dependency, as a toggle beside the inline diff, remembered in `localStorage`. It needs width: with the sidebar open, each pane gets about 370 px on a 1280 px window |
| Mono toggle | Small | Content in `--font-mono` at `--content-width-mono`; out of v1 on 29 October 2026 |
| Toasts | Small | At the bottom of the page, once a feature needs them; out of v1 on 29 October 2026 |
| Vim key bindings in the editor, as a toggle | Small | `@replit/codemirror-vim`, loaded only when the toggle is on; the choice lives in `localStorage`. `:w` saves and `:q` closes the editor. Esc belongs to vim: it goes back to normal mode. Done in milestone 15: see Vim keys under Design decisions |
| Print stylesheet | Small | Ctrl+P prints the content alone, without the sidebar and the status bar; the browser can print to PDF. See Print under Design decisions |
| Word count and reading time in the status bar | Small | For the open file: see Word count under Design decisions |
| Read-only mode, `--read-only` | Small | The write routes (save, create, image), and the source, the preview and the revisions of the editor answer 403, and `/api/state` tells the page to hide the editor. For a LAN share, or a folder that you only watch. Done in milestone 15: see Read-only mode under Design decisions |
| Copy as quote | Small | With `q`, a selection in the view copies as a markdown quote of its source lines, with `path:line`, to paste into an agent. Done in milestone 15: see Copy as quote under Design decisions |
| Handoff to a running mdame | Medium | `mdame <file>`, in a folder that a running mdame serves, opens the file in that mdame's tabs and exits. Two designs: a lock file per instance in the state folder and an `open` event to the tabs, or a check of ports 4891–4900 and a new browser tab on the running server. Either needs a flag for agents, so that a call with no mdame running fails instead of serving. Out of v1 on 3 November 2026: the list of changes covers the agent loop. Decided on 6 December 2026: a new browser tab on the running mdame, as a first start opens. Done in milestone 15: a locked file per running mdame in the state folder, and `--reuse` for agents. See Handoff to a running mdame under Architecture |
| Wide blocks | Medium | Tables, code blocks, diagrams and images grow past the text column, into the room beside it, and the text keeps its width. The outline keeps its place: see Wide blocks under Design decisions |
| launchd service (`mdame service …`) | Medium | macOS only, a plist template |
| Paste or drop an image into the editor | Medium | The image is saved beside the file and linked at the cursor: see Design decisions |

### Dropped

- Desktop app and everything in it: native windows, menus, session restore, update checks, CLI installer.
- Opening in the desktop app by default, and the `-b` flag.
- Claude Code plugin.
- The filesystem browser modal; replaced by path autocomplete.
- Sort by created date; unreliable on Linux.
- Deleting a single revision; replaced by pruning.
- The custom find bar; the browser's find and CodeMirror search cover it.
- The workspace picker, the recent workspaces, and workspace switching: mdame starts from a terminal, where `mdame` opens the current folder. Another folder needs another launch.
- The choice of history location, and the first-start dialog that asked it: revisions live in the workspace.
- Font size presets: browser zoom does it.
- Clickable task lists in the view: the editor ticks a box in a few keys.
- The `CLAUDE.md` snippet and the skill for agents: users tune their own, once they know their workflow.
- The About dialog: a footer line in the shortcut help gives the version and links.
- File operations from the page (new folder, rename, move, delete) and the right-click menu: they happen in the terminal, and mdame follows them.
- Tabs inside the page: browser tabs are the tabs.

### Inconsistencies resolved

| Checklist conflict | Resolution |
| --- | --- |
| Save shortcut marked Later, but editor, unsaved dot and snapshots kept | Cmd/Ctrl+S and a Save button are in v1 |
| "New file in folder" and copy actions kept, right-click menu Later | Hover buttons on tree rows; file actions in the status bar |
| Single binary dropped | Kept: rust-embed gives it free, and dropping it makes installing harder |
| Find bar kept | The browser's find; no custom code |
| `-H` kept | A URL token is required, on loopback too |
| "Renamed file follows open tabs" without tabs | The current view follows a rename |
| Five themes Later, theme picker kept | Picker ships with light, dark and user themes |
| Single-file and folder mode Later, daemon kept | In v1: `mdame <file>` and `mdame <folder>` are how mdame starts |

## Architecture

One Rust process serves one workspace at a time to any number of browser tabs. It owns every file operation and all rendering; the browser lays out, edits and themes.

```
browser tabs ──HTTP /api, /raw, /assets──►┌─────────────┐
     ▲                                     │ guard       │ Origin, Host, token
     │                                     ├─────────────┤
     │                                     │ handlers    │ thin: api/*.rs
     │                                     ├─────────────┤
     │                                     │ core        │ document, render, history, tree, config
     │                                     ├─────────────┤
     │                                     │ cap-std Dir │──► workspace files on disk
     │                                     └─────────────┘          │
     │                                                              │ inotify
     └──── /ws events ◄── broadcast ◄── watch.rs ◄── debouncer ◄────┘
```

Every request passes the guard before reaching a handler. Handlers stay thin and call core modules, and every file access goes through the workspace's cap-std `Dir`. File changes travel the other way: notify events go through the debouncer in `watch.rs`, then out to every tab over the WebSocket.

**Process model.** `mdame` opens its workspace at start, before it answers any request. There is no daemon, port file, launchd service or desktop app. If the port is busy, try the next ones and print the URL actually used; the browser opens on that URL once the port is bound. Before it binds a port, a command hands its path to a running mdame that serves it, if there is one.

**Handoff to a running mdame.** The two sides meet in `<state folder>/instances/`, through files. Once it has bound its port, each mdame on 127.0.0.1 or ::1 keeps a file there, named by its address, such as `127.0.0.1:4891`. The file holds the device and the inode of the root that this mdame serves, and the boot id of the machine. The mdame holds an exclusive lock on the file, which the OS drops when the process stops, however it stops. It locks and fills the file under another name, then renames it, so a command never finds half a file. A mdame on another address, such as `0.0.0.0` or `127.0.0.2`, keeps no file and takes no handoff. If a mdame cannot make its file, as on a disk with no locks or on one that ignores chmod, it warns and takes no handoff.

A command with no `-p`, no `-H` and no `--read-only` opens each file whose name is an address, with the checks of the token file: no link, a regular file of this account, and no right for a group or others. If it gets a shared lock on the file, the mdame of that file stopped. The file of another machine counts for nothing: two machines may share a home folder over NFS, with its locks. Then the command looks for that device and inode among the canonical path and the folders above it. So `mv ws ws.bak` leaves `ws.bak` served, and a new `ws` is not. A deleted root serves no path: the mdame holds it open, so no other folder gets its inode. A mdame serves its root folder, and each file in it, at any depth, except under `.git` or `.mdame`. It does not serve a subfolder, which makes a workspace of its own. If two mdames serve the path, the one with the lower address and port gets it.

The command then leaves a code for that mdame: an empty file, `<address>.<code>`, with 32 new hex digits as the code. The time of the file is when the code ends: after one minute, as for the URL that a start opens, or after ten if the command prints the URL, with `--no-open` or with no display, since a person may open it later, such as over SSH. The URL is `http://127.0.0.1:<port>/view/<path>?c=<code>`, or `/?c=<code>` for the root. Each byte of the path is percent-encoded, except letters, digits, `-._~` and the slashes. The command opens the browser on it, or prints it, then exits with 0. If the browser fails to open, it prints the URL, whose code then lasts one minute. When a request brings a code, the guard looks for its file. If the time of the file has not passed, the guard removes the file, and the code becomes one of the codes of that mdame, used, so that a second use shows a theft. The address is in the name of the file because all the mdames share one token: another mdame that took the code would not see the second use. A start drops the codes left for its address, and so does a theft. mdame logs the path of each page that it opens for a command, not the link: the code stands for the token.

If no mdame serves the path, the command starts a new mdame. With `--reuse`, it fails instead: an agent that wants to show a file must not start a server that outlives its command. The message is `start mdame in <place> first: no running mdame serves it. If a sandbox hides <instances> from this command, open <path> in mdame yourself`, where `<place>` is the folder, or `a folder that holds <file>`. The command cannot tell a hidden folder from one where no mdame ran: Claude Code's sandbox on Linux puts an empty folder in place of a folder that it denies. If the command cannot leave a code, as in a sandbox that denies writes, the message is `open <path> in mdame yourself: this command cannot write in <instances>: <reason>`. A mdame stopped with Ctrl+Z still holds its lock, so it takes the handoff, and the tab waits until it runs again.

**Two launches on one workspace.** A second `mdame <path>` hands off to the first if the first serves that path. Two launches still happen with `-p`, `-H` or `--read-only`, or when the second opens a subfolder of the first. Each runs on its own port and sees the other's saves as changes on disk, and the save check works across them because it compares content, not process state. Shared writes are made safe instead of locked: snapshots are created with `create_new`, and pruning ignores snapshots that are already gone.

**Viewing a file.** The browser asks `GET /api/file?path=…`; the server reads the file through the `Dir`, renders it with comrak, sanitizes it with ammonia and returns HTML with source positions. The browser morphs it into the content area, highlights new code blocks with Lezer and runs Mermaid on new diagrams. An update finds the blocks that changed by their HTML from the server, before the highlighting and the diagrams change them, and prepares only those blocks.

**When a file changes on disk.** The debouncer reports the path; `watch.rs` sends `changed`; tabs showing that file refetch and morph, keeping scroll. The tree refetches only on create, remove or rename, on a change to a `.gitignore` or `.ignore`, and on a change to a file of the tree while it is sorted by date.

**Saving.** The editor loads its text with `GET /api/source`, which returns the content and its `ETag` (a content hash) in one response. It saves with `PUT /api/file` and `If-Match` set to that ETag. If the content on disk changed since, the server answers 412, and the editor checks the file on disk as after a `changed` event. Otherwise `history.rs` snapshots the old content, the new content is written, and the watcher's own event updates other tabs.

After a `changed` event or a 412, the editor fetches the file again and compares it with its own text:

- If the file has the editor's version, nothing changes. After a 412, the status bar says "Save again": the file was replaced during the save, so the save did not happen.
- If the file has a new version and the editor has no unsaved edits, the editor reloads it without a notice. Only the changed lines change, so the cursor and the scroll stay. Ctrl+Z undoes the reload.
- If the file has a new version and the editor has unsaved edits, a notice says that the file changed on disk. Reload replaces the edits with the file on disk, and Ctrl+Z brings them back. Overwrite saves the editor's text over the file, and the snapshot keeps the text that was on disk.
- If the file is gone, a notice says so. Recreate creates the file again and saves the editor's text into it. A renamed file is not gone: the editor follows it (see `renamed`). On macOS, FSEvents gives a rename as `removed` and `created`: the page pairs the two by the `id` of the file (see the paragraph under the table of events in WebSocket).

## Libraries

Each part of the app maps to one focused library; custom code is limited to snapshot storage, scroll sync, toasts, port fallback, config and state paths, the keyboard map, rendered-markdown CSS, the code-highlighting glue, content search and the change bars. Versions and facts were checked on crates.io, docs.rs, the npm registry and each repo on 14 October 2026; pin whatever is current when the project starts.

### Rust

| Crate | Version | Job | Considered and rejected |
| --- | --- | --- | --- |
| axum + tokio | 0.8.9; 1.53 | HTTP and WebSocket server (`ws` feature); the guard is `middleware::from_fn_with_state` | none smaller worth the trade |
| hyper, hyper-util | 1.12; 0.1.21 | Serve each connection over HTTP/1, with a time limit for the headers of a request (`header_read_timeout`), which `axum::serve` cannot set. axum depends on both already, so they bring no new crate | `axum::serve` (no settings), a listener for axum that wraps each connection in a timer (it cannot tell a slow request from an idle WebSocket) |
| futures-util | 0.3.34 | Turn the reads of a raw file into the body of an answer (`stream::try_unfold`). axum depends on it already, so it brings no new crate | `ServeFile` of tower-http (opens a path itself, so it goes around cap-std), `ReaderStream` of tokio-util (a new crate) |
| rust-embed | 8.13 | Embed `web/dist` in release builds, read from disk on each request in debug (unless the `debug-embed` feature is on); its per-file SHA-256 gives `/assets` ETags | memory-serve (small user base), axum-embed (no release since 2023) |
| notify-debouncer-full | 0.8.0 | Debounced file events with rename pairing, without access events | raw `notify` with custom handling (what mdlive does), notify-debouncer-mini (loses rename info). Rename pairing on inotify is not explicitly documented: the ported mdlive watcher tests are the proof. Not 0.7: it took quadratic time to watch folders one by one, and dropped the events of a folder delete on macOS. |
| ignore | 0.4.33 | Parse and match the lines of the ignore files (`GitignoreBuilder`). mdame reads these files and walks the workspace itself, on 4 threads and one walk at a time, which bounds the memory that crafted ignore files can take; the walk enters no link to a folder, and filters hidden entries so that their markdown stays | its walker, which opens the ignore files with a plain open: a FIFO blocks it, and `/dev/zero` never ends (see Security) |
| cap-std | 4.0.3 | Confine every file operation to the workspace directory | `canonicalize` + `starts_with` checks |
| comrak | 0.56 | Markdown to HTML: GFM, footnotes, alerts, front matter, heading ids, `sourcepos`. About one breaking minor a month: pin it and update deliberately | `markdown` crate (fewer options), pulldown-cmark (fewer extensions) |
| ammonia | 4.2.4 | Sanitize rendered HTML: keep markup, strip scripts and handlers | none |
| csv | 1.4 | CSV to table | a hand-written split (breaks on quoted fields and newlines) |
| clap | 4.6 | CLI flags (derive) | hand parsing (teaches little, no `--help`) |
| serde, serde_json, toml | 1.0.229; 1.0.154; 1.1 | Config and JSON API | none |
| open | 5.4 | Open the browser | custom per-OS commands |
| tracing, tracing-subscriber | 0.1.44; 0.3.23 | Logging and timing spans; `-v` sets debug level | log + env_logger (no spans, while axum and tower speak tracing), println |
| thiserror | 2.0 | Typed API errors | none |
| getrandom | 0.4.3 | Secure random bytes from the OS for the token and its codes | rand (far more than the one call that mdame needs), reading `/dev/urandom` (no Windows) |
| rustix | 1.1.5 | The link count of an open file, and on macOS its path (`F_GETPATH`), for the editor's checks. The inode number and the birth time of a file, for its `id`. cap-std already depends on it | the `libc` crate (unsafe calls) |

Written ourselves instead of a crate:

- **Config and state paths.** `$XDG_CONFIG_HOME` or `~/.config`, and `$XDG_STATE_HOME` or `~/.local/state`, each joined with `mdame`. About 10 lines; replaces etcetera.
- **Errors in `main`.** `app::run` returns `Result<(), Box<dyn std::error::Error>>`; `main` prints the error and exits with a failure code. Replaces anyhow.

Dev dependencies: tempfile, [insta](https://crates.io/crates/insta) for snapshot tests of rendered HTML (`cargo-insta` comes from the mise registry), `tower::ServiceExt::oneshot` for route tests, and [tokio-tungstenite](https://crates.io/crates/tokio-tungstenite) with `futures-util` (the version axum already uses) as the WebSocket client of the `/ws` tests.

### Browser

| Package | Version | Job | Considered and rejected |
| --- | --- | --- | --- |
| Bun (package manager and bundler); esbuild as fallback bundler | 1.4.3; esbuild 0.28.2 | Install browser packages from `bun.lock`, bundle `web/src` into `web/dist` | npm and Node (Node not wanted; dependency install scripts on by default); hand-vendored ES modules (CDN builds duplicate `@codemirror/state`); no framework toolchain |
| typescript, @types/bun | 7.0.2; 1.4.3 | Check the types of the browser code (`tsc --noEmit`, in `mise run lint`) and of its tests | JSDoc types in plain JavaScript (weaker checks, noisier code) |
| codemirror, @codemirror/lang-markdown, @codemirror/language-data, @codemirror/search | 6.0.2; 6.5.2; 6.5.2; 6.7.2 | Editor, markdown and fenced-code highlighting, search; language-data loads each language on demand | textarea (current), Monaco (heavy) |
| @codemirror/merge | 6.12 | Inline diff against a revision in the editor (`unifiedMergeView`); its `diff` also finds the lines behind the change bars | diff2html, server-side diff with `similar` |
| @lezer/highlight | 1.2.5 | Code highlighting in rendered views with the editor's own parsers (`highlightCode`, `classHighlighter`) | highlight.js (a second grammar set and class names), shiki (heavier), syntect on the server (theme mapping work) |
| mermaid | 12.2 | Diagrams; an ESM entry of 31 KB plus 104 lazy chunks (about 5.4 MB, embedded), loaded only when a page has one | none exists |
| idiomorph | 0.8 | Patch new HTML into the page in place (0BSD) | morphdom (equivalent), full reload (current) |
| @leeoniya/ufuzzy | 1.0.19 | Sidebar fuzzy filter, with its `highlight` helper | fuse.js (bigger) |
| @replit/codemirror-vim | 6.4.0 | Vim keys in the editor, as a toggle; a chunk of 125 KB, loaded only when the toggle is on (MIT, with its `@replit/codemirror-vim-core`) | writing a vim mode (thousands of lines) |

Written ourselves instead of a package:

- **Keyboard map** in `keys.ts`. About 30 lines implementing the rules of the Keyboard section; replaces tinykeys.
- **`web/styles/content.css`** for rendered markdown. It uses the theme contract's variables directly; replaces github-markdown-css, whose 234 variables follow the OS colour scheme rather than the theme picker.

Icons: Lucide, copied in as SVG files, only the icons used. Lucide is ISC, and its Feather-derived icons are MIT; the README names both licences.

Theme colours: copied from `@primer/primitives` (MIT) for the built-ins, and later from Catppuccin and Minimal (both MIT). No package is installed; the README credits each.

No UI framework: plain ES modules, written in TypeScript. Revisit Preact only if the state of the page sprawls.

**TypeScript.** The browser code is TypeScript with `strict` on, plus `noUnusedLocals`, `noUnusedParameters`, `noFallthroughCasesInSwitch` and `noImplicitReturns`; `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes` stay off, as they add noise for little safety here. Bun strips the types when it bundles, so no compile step is added; `tsc --noEmit` checks them in `mise run lint`, and `@types/bun` types `bun test`. Chosen over plain JavaScript because type errors show before the code reaches the browser.

Rejected for this design: marked, markdown-it, micromark (rendering is in Rust), diff2html and `similar` (the merge view draws diffs in the browser), gray_matter, interprocess, tower-livereload (full-page reloads only), portpicker and single-instance (unmaintained).

## Repository layout and modules

One Cargo package (no Cargo workspace), one `web/` folder for the front end, and a small number of modules with one job each.

```
mdame/
  Cargo.toml
  mise.toml             tools (rust, bun, cargo-insta) and tasks: web, dev, fmt, lint, test, check-dist, licenses
  about.toml, about.hbs cargo-about: the accepted licences, and the text of THIRD-PARTY-LICENSES-RUST.txt
  package.json          browser dependencies (no scripts beyond our own)
  bun.lock              committed text lockfile
  bunfig.toml           linker = "hoisted"
  src/
    main.rs             thin: clap, tracing setup, then mdame::app::run(args)
    lib.rs              declares the modules, so tests/ can use them
    app.rs              AppState, startup, port fallback, open browser
    handoff.rs          files in the state folder: hand a path to a running mdame
    token.rs            the token of loopback: kept in the state folder, read, written
    serve.rs            accept loop: hyper's HTTP/1, with time limits for headers and writes
    server.rs           router, security guard layer, static assets
    themes.rs           theme names; list and read the user themes
    error.rs            ApiError (thiserror) → status code + JSON body
    config.rs           config.toml (settings, read only); config, state and themes dirs; private folders
    workspace.rs        Workspace: root, cap-std Dir, starting file; open; open a regular file
    tree.rs             ignore rules, walk of the workspace → tree JSON
    search.rs           content search over the files that the tree shows
    watch.rs            debouncer → relative-path events → broadcast
    render.rs           comrak, ammonia, per-type rendering, size guard
    document.rs         read, save (with snapshot), open a raw file
    history.rs          snapshots, listing, pruning
    ws.rs               WebSocket: forward events to clients
    api.rs              declares the route-group modules below
    api/                files.rs, history.rs, workspace.rs: one per route group
  web/
    index.html
    favicon.svg         copied to dist/assets/ by the web task
    notices.ts          writes the licence texts of the bundled packages
    src/                main.ts, boot.ts, api.ts, live.ts, sidebar.ts, view.ts,
                        editor.ts, revisions.ts, dialogs.ts,
                        toast.ts, theme.ts, keys.ts, codehl.ts
    styles/             base.css, layout.css, components.css, content.css
    themes/             light.css, dark.css
    dist/               bundle output, embedded by rust-embed (committed)
  node_modules/         installed by bun ci (git-ignored)
  tests/                route and watcher integration tests; fixtures/
  docs/SPEC.md          this document
  LICENSE, NOTICE, README.md, CHANGELOG.md, CLAUDE.md
```

**Library plus thin binary.** Integration tests in `tests/` are separate crates and can only use what `lib.rs` exports, so the modules live in the library and `main.rs` only parses flags, sets up tracing and calls `mdame::app::run`.

**Naming.** The core file module is `document.rs`, so it never collides with the handler file `api/files.rs`. Module folders use the `api.rs` + `api/` form, not `mod.rs`.

**Shared state.** The router holds `Arc<AppState>`, and axum hands every handler a clone of that `Arc`: one pointer copy, no data copied. `AppState` itself cannot be cloned, because `Mutex` is not `Clone`. It holds:

- `config: Config`, read at start.
- `workspace: Workspace`, opened at start. It never changes while mdame runs, so it needs no lock, and a handler reaches it through its `Arc<AppState>`.
- `events: broadcast::Sender<Event>` for WebSocket clients.
- `access: Mutex<Access>`: the token and its open codes (the opened and the printed one, and one per handoff that a browser opened), under one lock, so that a request decides from one view of them. A `None` token turns the check off for tests of other rules.
- `token_file: Option<PathBuf>`: where the token is kept, on loopback (see Token).
- `instance: Option<Instance>`: where the commands hand paths to this mdame, on 127.0.0.1 and ::1 (see Handoff to a running mdame).

**Opening a workspace.** Once per launch, at start: the path given on the command line, or the current folder. mdame builds the `Workspace` (opens the `Dir`, starts the watcher) before it answers any request.

**No render cache.** Render on each request; comrak is fast enough for files under the 1 MB guard, and this removes the old app's global mutex problem. Render time is logged at debug level (`-v`), and milestone 4 times the 1 MB fixture. The editor preview is the heavier load, and a cache cannot help it. Add a cache keyed by path and content only if the numbers ask for it.

**Watcher threading.** The debouncer calls back on its own OS thread, and passes each batch to a thread of the watcher through a bounded channel. That thread turns the batch into `Event`s with workspace-relative paths, skips `.mdame/`, and sends them on the broadcast channel. Walking the workspace blocks, so this work stays out of tokio. Each WebSocket connection subscribes its own receiver, so a slow tab never slows the watcher or the other tabs. The debounce is 200 ms. If the watcher cannot start, mdame logs a warning and runs without live updates. The debouncer releases each path's events on its own, so a file deleted and written again with a gap can arrive as `removed`, then `created`. On macOS, FSEvents reports, for each path, all the flags that the path collected, in no order, and never the side of a rename. So there, the disk gives the kind of each event. A missing path is `removed`. If the path is present, a creation, a rename or a removal gives `created`, and any other event gives `changed`. A removal of a present path means that the path was created again. A rename therefore gives `removed` and `created`, which the page pairs again (see WebSocket). Decided on 8 November 2026.

**Watched folders.** The watcher watches the folders that the tree shows. It walks the workspace as the tree does, so gitignored folders, `.git` and `.mdame` stay out. On Linux, inotify costs one watch per folder, so each shown folder gets a watch of its own. On macOS, FSEvents watches the whole root at the cost of one folder, and the watcher drops the events under the folders that the tree does not show. The debouncer keeps no cache of file ids: on macOS that cache pairs renames, but it walks the whole root, through symlinks and ignored folders. Some batches change the shown folders: those that create, remove or rename a folder, or that touch a `.gitignore` or `.ignore` file, in a shown folder. A file's creation, removal or rename does not. After such a batch, the watcher walks the workspace again and updates its watches. One walk serves every batch that waits, since a walk of 15,000 folders takes about 0.2 s. After a rescan, events were lost, so it watches every folder again. notify drops the watch of a folder that is removed or moved away, and the watches below it, so the watcher watches the folder again if its path comes back, as after a `git checkout`. A renamed folder is watched again only after the walk: what is written into it before sends nothing. A folder can change between the walk and its watch, so after a walk that added watches, the watcher walks once more. On Linux, a folder that a link replaced in between is watched as the link, not followed (see WebSocket). A new folder may hold files written before its watch, so the watcher sends `created` for its entries too, even when the folder's own event comes in a later batch. A folder that a `.gitignore` change shows counts as new; a renamed folder does not. On macOS, FSEvents never tells the side of a rename, so both sides of a renamed folder count as new, and a folder swapped for another one sends the entries of the new one. A folder that a `.gitignore` change hides keeps its inotify watch until it is deleted or mdame stops, and the watcher drops its events. notify-debouncer-full drops each watch with a pass over all the watches, even in 0.8: on 15,051 folders, dropping the 6,622 that a `.gitignore` change hid delayed the next event by 45 s, and it now comes after 0.2 s. The cost is the CPU of the events of a hidden folder: a build that writes 20,000 files there takes 2.2 s of it, until mdame restarts. A folder that mdame cannot read is skipped with a warning. One deleted during the walk is watched if it comes back. At the inotify watch limit, mdame logs a warning, and the folders that it did not reach send no events. A walk that cannot read the root, maybe for a moment, such as for a lack of file descriptors, changes no watch: the next change of a folder or an ignore file walks again. The first walk runs on the thread of the watcher, so mdame opens at once: on 15,051 folders, the walk and the watches take 0.7 s. mdame gives notify all the new watches in one call, since one call for each folder takes 0.3 s more. Then the watcher sends `resync`, since a tab may have connected during the walk. Decided on 7 November 2026.

**Bursts and lag.** The broadcast channel holds 256 events (`EVENT_CAPACITY`). When one debounced batch holds more than 100 events (`BURST_THRESHOLD`), for example after a `git checkout`, and not counting the events of the folders that the tree hides, `watch.rs` sends a single `resync` instead of the individual events. A tab whose receiver still returns `Lagged` also gets `resync`. Both numbers are named constants to tune later.

## HTTP API and WebSocket protocol

The browser is a single page that talks JSON to `/api`, gets raw workspace files from `/raw`, and listens on `/ws`. Every `path` is relative to the workspace root, uses forward slashes, and is resolved through cap-std, so `..` and absolute paths fail with 403.

### Routes

| Method and path | Purpose | Returns |
| --- | --- | --- |
| `GET /`, `/view/*`, `/edit/*` | The single page; the browser routes from the URL | `index.html` |
| `GET /assets/*` | Bundled JS and CSS, and the licences of the bundled packages | embedded files, with ETag |
| `GET /themes/{name}.css` | The user theme of that name, else the built-in | CSS |
| `GET /raw/*path` | Workspace images, and other files as plain text | images with their type, anything else as `text/plain`; always sandboxed (see Security). The file goes out in chunks as mdame reads it, with the `Content-Length` of the file at its open: a file of any size opens, and a `HEAD` opens the file and reads nothing (see Raw files under Design decisions) |
| `GET /api/state` | Workspace as `{root, start}`, version, `themes`: the built-ins, then the user themes by name, `read_only`, and `keys`: the keys of each action of the page, from `[keys]` in `config.toml` and the defaults. The themes folder is read at each request | JSON |
| `GET /api/tree` | Nested folder tree. Only viewable files (see Rendering); folders with none are left out. `.gitignore` rules apply even outside a git repository. A folder's `modified` is that of its newest file; a file has a `family` (`markdown`, `text`, `data`, `table`, `diagram`, `image`) that picks its icon and its rendering. 503 `busy` when too many requests wait to walk the folder, or when this one waited 10 s (see Security): the page keeps the tree that it shows, and asks again after 0.5 s, then after pauses that double, up to 10 s. The request of a newer tree, after an event, aborts the one before | `{name, path, kind, family, modified, children}` |
| `GET /api/file?path=` | Rendered file: `html`, `source`, `family`, `id`, `modified`, `size`, `too_large`, and `editable`, whether the page offers the editor. `id` stays the same when the file moves (see Moved files under Design decisions). `source` is the text that was rendered, for the change bars; it is `null` for an image and for a file over 1 MB. 404 `not_found` for a missing file; 404 `not_viewable` for a file that exists with no family, so the page can offer the raw file. 503 `busy` when too many requests wait to render a file, or when this one waited 10 s (see Security): the page keeps what it shows, and asks again after 0.5 s, then after pauses that double, up to 10 s | JSON |
| `GET /api/source?path=` | Editor source, in one request: text and its version together; 413 over 8 MB, and 404 `not_viewable` for a file that the editor may not open (below) or that is not UTF-8 | `{content, id, modified}` with `ETag: "<content hash>"` |
| `PUT /api/file?path=` | Save `{content}` with `If-Match: "<hash>"`; snapshots first; 404 `not_viewable` for a file that the editor may not open; 413 over 8 MB | `{modified}` and the new `ETag`; 412 if the content changed on disk since, or if `If-Match` is anything but one strong `ETag` (`*` and lists included); 428 without `If-Match` |
| `POST /api/file` | Create `{path}`, empty; 409 if it exists, 400 for a type that the editor cannot open or that the tree hides, 404 naming the folder when its folder is missing. Folders are never created | 201, `{modified}` and the `ETag` of the empty content |
| `POST /api/image?path=` | Save a pasted or dropped image: the body is its bytes. A taken name gets `-2`, `-3` before its extension: it never writes over a file. 400 for a type that is not an image that mdame shows, for a body without an `image/*` type, or for a hidden folder; 404 for a missing folder; 413 over 16 MB. Folders are never created | 201, `{path}`: the path that the image took |
| `POST /api/render` | Editor preview `{path, content}`. 503 `busy` as for `GET /api/file`: the preview keeps its last render, and the next change asks again | `{html}` |
| `GET /api/search?q=` | Content search, for the search panel. `q` is a literal phrase with smart case: the search ignores case unless `q` has an uppercase letter. It reads the files that the tree shows, except images, files over 1 MB and files that are not UTF-8. Newest files first, at most 50 files and 20 matches per file. An empty `q` gets 400. 503 `busy` as for the tree: the search panel shows the message | `{files: [{path, modified, lines: [{number, text, matched}], more}], more}`: the matching lines of each file and the 2 lines around each, merged where they overlap, as `rg -C2` prints them. A line over 200 characters is cut to 200, from 50 characters before its first match, with `…` where text was left out: a minified file can hold a line of megabytes. A file's `more` is true when the file has more than 20 matches. The last `more` is true when the list of files was cut |
| `GET /api/history?path=` | Revisions of a file that the editor may open, newest first. The `id` is the snapshot's name, and `time` is the Unix milliseconds of that name. A file that mdame never saved over gives `[]`, and the request creates no folder | `[{id, time, size}]` |
| `GET /api/history/view?path=&id=` | A revision's text, for the merge view. 404 `not_found` for an `id` that is not the name of a revision of this file; 404 `not_viewable` for a revision that is not UTF-8 | `{content}` |
| `GET /ws` | WebSocket upgrade | events |

Errors share one shape, `{"error":{"code":"not_found","message":"…"}}`, with status 400, 403, 404, 409, 412, 413, 428, 500 or 503. `ApiError` in `error.rs` maps each variant to one status.

**Save conflicts use a content version, not the modified time.** Modified times can miss two quick writes (a coarse kernel clock, FAT's 2-second resolution, seconds in JSON), and loading the source and its time in two requests could mismatch. The server hashes the content with `std::hash::DefaultHasher`. It already reads the old content to snapshot it, so the check costs nothing. The hash only has to match within one running server: `DefaultHasher` output may change between Rust releases, which at worst gives one spurious notice after an upgrade. A write in place by another program between the check and the server's own write is accepted: that text is lost, and the snapshot holds the content from before it. A new file renamed over the path in that time is seen just before the write, and the save gets 412. Saves within one mdame run one at a time, so two saves from the same version cannot both pass the check. Milestone 6 builds the check first as JSON fields (`version` and `base_version`, 409), then refactors it to `ETag`, `If-Match` and 412 as a learning step.

### WebSocket

Server to client only, JSON with a `type` field. The upgrade request passes the guard like any other: browsers always send `Origin` on a WebSocket handshake, so another site cannot connect. The server subscribes before the upgrade completes, and reads the socket only to notice a closed tab. The page sends no message, only the control frames of the protocol, of 125 bytes at most. So a frame or a message over 4 KiB closes the socket (`MESSAGE_LIMIT` in `ws.rs`): axum's limits of 16 MB for a frame and 64 MB for a message let a client make mdame hold what it sent, and 5 sockets of 56 MB each held 330 MB for as long as they stayed open. A frame over the limit closes the socket at its header, before mdame reads its payload. mdame answers each ping with a pong, as the protocol requires, and the pongs that the client does not read wait in the write buffer of the socket, up to 56 KiB (`WRITE_BUFFER_LIMIT`). Over that, mdame keeps only the last pong, and an event that does not fit closes the socket, or else the write limit closes it after 30 s (see Security). Without the limit, 4 sockets that sent pings for 10 s and read nothing held 3.8 GB. The limit leaves room for the largest event, of about 51 KiB: a rename of two paths of 4,350 bytes, the longest that inotify reports under a root, each byte a control character that JSON writes in 6 bytes. The read buffer of a socket holds 4 KiB, the limit of a frame, and mdame writes each event at once, with no buffer to fill first. Each socket keeps its buffers while it stays open, idle or not: with tungstenite's 128 KiB for each one, 2,000 idle sockets held 268 MB, and 400 sockets whose pongs had filled the write buffer held 141 MB once the client had read them. With the small buffers, they hold 13 MB and 33 MB: about 6 KiB for an idle socket, and up to about twice the write limit for one whose pongs filled its buffer, since the buffer keeps its size.

| Event | Fields | Browser reaction |
| --- | --- | --- |
| `changed` | `path` | If it is the open file or a folder holding it: refetch and morph; in the editor, compare the file with the editor's text (see Saving). If it is a `.gitignore` or `.ignore`, refetch the tree |
| `created` | `path`, `id` | Refetch the tree; if it is the open file or a folder holding it, refetch the file too: a save through a temporary file and a rename arrives as `created`. At another path, with the `id` of the open file, it is the rename of the open file: react as for `renamed` (see below) |
| `removed` | `path` | Refetch the tree; if it was the open file or a folder holding it, refetch the file, which shows not-found unless it is already back |
| `renamed` | `from`, `to` | Refetch the tree; if `from` was open, or a folder holding it, and the open file is gone, navigate to its new path (an editor that renames the file to a backup writes it again). The editor follows its file in the same way, and keeps its text, its unsaved edits and its undo history; diff mode closes, since the revisions stay under the old name. If `to` is the open file or a folder holding it, refetch the file |
| `resync` | none | Sent after a burst or when the client lagged behind the broadcast; refetch everything visible |

Events go out as the watcher reports them, with no merging. A file deleted and written again arrives as `removed` then `created`. A vim save that renames the file to a backup arrives as `removed`, `created`, then the `removed` of the backup. An Emacs save arrives as `renamed` to the backup, then `created`. These can also be a folder swapped for another, so the browser tells them apart itself: on `removed` it asks for the open file again, and it follows a rename only when the open file is gone. On macOS, FSEvents never tells the side of a rename, so a rename arrives as `removed` and `created`, in either order, maybe in two batches. So `created` carries the `id` of the file, and the browser takes the `created` of the open file at another path as its rename, on every platform (see Moved files under Design decisions). A vim save changes nothing: the open file is back when the page looks. The watcher does not follow symlinked folders: one that points out of the workspace would leak outside names in its events, and one to a hung mount would block the watcher. The walk does not enter a link. On Linux, the watch of each folder does not follow one either: notify 9 adds `IN_DONT_FOLLOW` for a watch with `with_dereference_symlinks(false)`, which the debouncer takes through `update_paths`. A link that replaced a folder between the walk and its watch is then watched as the link itself, and a change behind it sends nothing. This covers only the folder that became the link, not the folders below it: `IN_DONT_FOLLOW` covers only the last part of the path, so a folder below it that the walk found is still watched through the link, until the link is removed or mdame stops. From the next walk, mdame drops the events from there, but a mount behind the link that does not answer can still block the watcher. On macOS, notify ignores that setting: FSEvents watches the whole root, and the watcher drops each event whose folder the walk did not find, which a link never is. Events carry no folder flag: notify reports a move out of the workspace with no file or folder kind, and the browser matches the open file by path prefix instead. Decided on 18 October 2026.

A new receiver only sees events sent after it subscribed, so the client waits for the socket to open (or fail) before its first request, reconnects with backoff (500 ms, doubling up to 10 s), and refetches what is visible after each reconnection. From a lost connection until `GET /api/state` shows the same workspace again, the page sends no other request: a mdame started meanwhile on another folder would take its writes into its own files. A failed state check is tried again, with the same backoff, while the socket stays open. If mdame now runs another version, if the workspace changed, or if mdame now runs with or without `--read-only`, or with other keys, the page reloads: it reads these only at its load, so it would otherwise offer an editor that the server refuses, or hide one that it allows, and ignore the new keys. The page compares the version first, since the code of another version may ask for chunks that the new binary does not serve, and a mdame older than 0.3.0 sends no keys. The leave-page warning lets the user stay to copy unsaved edits: the page then holds its requests, and says why. After any event, the browser gives each workspace `<img>` on screen a new `?v=<time>` query, so that it reloads. Later renders keep that version, so that a morph cannot restore the old URL.

## Rendering

All rendering happens in `render.rs`: one function takes a path and its contents and returns sanitized HTML. The view, the editor preview and revision views all call it, so they cannot disagree.

### By file type

| Extensions | Output |
| --- | --- |
| `.md`, `.markdown` | comrak, then ammonia |
| `.csv` | `<table>`, first row as header; rows may have different lengths |
| `.json`, `.yaml`, `.yml`, `.toml`, `.graphql`, `.gql`, `.txt` | `<pre><code class="language-…">`, escaped, with the lowercased extension as the language; Lezer colours it in the browser, and an unknown language (`txt`, and GraphQL, which language-data lacks) stays plain text |
| `.mmd` | `<pre class="mermaid">`, escaped |
| `.png`, `.jpg`, `.jpeg`, `.gif`, `.svg`, `.webp` | `<img src="/raw/…">` |
| anything else | Not listed in the tree in v1 |

ammonia's parser slows down with the square of the nesting depth. A crafted file, such as 1 MB of `>`, can then render for hours and keep one core busy until mdame restarts. mdame accepts this risk: the file must be in a folder that you opened. The preview of the editor, `POST /api/render`, renders text that the client sends: a client with the token could write that text in a file anyway, except with `--read-only`, which refuses the preview too. A depth check was removed on 20 October 2026, to keep the code simple. Two renders run at a time, for their memory (see Security): such a file holds one of the two turns for as long as it renders, so two views of it make the views of all other files wait, then get 503, until these renders end or mdame restarts. App ids and classes (`mdame-…`) are removed from rendered content.

Files over 1 MB return `too_large: true` and a short notice instead of HTML; up to 8 MB, they can still be opened in the editor. Images are never read, so the limit does not apply to them. Measured on 18 October 2026, release build: a 1 MB file of dense markdown (headings, lists, tables, links, code, raw HTML on every few lines) renders in 0.9 s, 0.2 s in comrak and 0.7 s in ammonia; 1 MB of plain prose takes 0.09 s. A debug build is about ten times slower.

### comrak options

- Extensions: tables, strikethrough, autolinks, task lists, footnotes, GitHub alerts (`extension.alerts`), and front matter with `---` as the delimiter (`extension.front_matter_delimiter`).
- Heading ids on, with no prefix: `extension.header_id_prefix = Some("".into())`, so table-of-contents links such as `#install` work.
- TOML front matter (`+++`) is not a comrak option: strip a leading `+++` block in `render.rs` before parsing.
- `options.render.r#unsafe = true` so raw HTML passes through to ammonia, which decides what stays. The field is named `unsafe`, a Rust keyword, so it is written as a raw identifier.
- `render.sourcepos = true`: each block carries `data-sourcepos="start:col-end:col"`, used for scroll sync, the change bars, and opening a search match at its line.
- Fenced code keeps `class="language-…"`; the browser highlights it with the matching Lezer parser and turns `language-mermaid` blocks into diagrams.

### Sanitizing with ammonia

Start from `ammonia::Builder::default()` and widen it just enough:

- Allow `class` and `id` on all elements (highlighting, alerts, footnotes, heading ids) and `data-sourcepos`. Content ids stay unprefixed so footnote and heading links work. Collisions with the UI are avoided from the app's side: every app id starts with `mdame-`, and app code never reads elements through `window.<id>` named globals (DOM clobbering).
- Allow `input` with `checked` and `disabled` for task lists; `type="checkbox"` is forced, so any other input becomes a checkbox.
- Allow `section` and the `data-footnote*`, `data-heading-content` and `aria-label` attributes that comrak writes for footnotes and heading anchors.
- No `rel="noopener noreferrer"` on links (`link_rel(None)`): `target` is not allowed, and the page sends `Referrer-Policy: no-referrer`.
- Rewrite relative URLs with `UrlRelative::Custom`: resolve against the file's folder and prefix `/raw/`. Images then load from `/raw/…`; the page turns links to `/raw/…` into links to `/view/…` (ammonia cannot tell a link from an image when it rewrites URLs), so they open in the app, also in a new tab. A file of another type gets a page with a link to the raw file. A URL that starts with `/` resolves from the workspace root, as on GitHub, and `..` stops at the root. `//host/…` URLs are kept.
- Leave fragment-only links (`#install`, `#fn-1`) unchanged. ammonia passes them to the custom evaluator too, so the evaluator returns any URL starting with `#` as it is.
- Scripts, `on*` handlers, `javascript:` URLs, `<iframe>`, `<object>` and `<style>` are removed.

Insta snapshot tests pin the output of a fixture file for each type, including one for footnotes and in-page links.

### Editor preview and scroll sync

The editor posts its text to `POST /api/render` about 150 ms after typing stops. A text over 1 MB in UTF-8 gets the notice from the page itself: the request would send up to 8 MB at each pause. A tab runs one render at a time, and the newest text waits for it. The server cannot stop a render, and a crafted file can take an hour: without this rule, each typing pause could keep one more core busy. When mdame answers 503 `busy`, or is away, the preview keeps its last render, and the next change or the reconnection asks again; with no render yet, it shows the message. The preview morphs the result in with idiomorph, so scroll and Mermaid output survive.

Scroll sync maps the editor's top visible line to the rendered block whose `data-sourcepos` start line is the largest one not past it, and interpolates towards the next block. The reverse direction uses the same table. The maths of the table needs no DOM, so `bun test` covers it. The same table tells where the editor and the view open (see Where the editor opens, under Design decisions). The positions of the blocks are read once per render, and again when the preview or its article changes size, not at each scroll.

### Code highlighting in rendered views

`web/src/codehl.ts` finds `code.language-x` blocks, matches `x` with `LanguageDescription.matchLanguageName` from `@codemirror/language-data`, awaits the language's `load()`, parses the text and writes spans with `highlightCode` and `classHighlighter`. These emit the same `tok-*` classes as the editor, so one set of theme colours serves both. A block over 100 KB stays plain text: one span per token took 3.4 s for a 943 KB JSON file. Milestone 4 checks every listed type, in particular GraphQL and the languages that come through legacy modes.

### Themes in rendered content

A theme file sets the CSS variables used by `content.css` and the code colours, which apply to both the editor and rendered code. Its `color-scheme` also picks Mermaid's theme when the browser initialises Mermaid: `dark` for a dark scheme, `default` otherwise.

## Security

Only the mdame page itself, in a browser that holds the token, can reach the API; file access never leaves the workspace; workspace content never runs as script on mdame's origin. Build the guard in milestone 1, before any route that touches files.

The guard trusts origins, not code: any script running on a page at mdame's origin passes it. So the rule underneath every row below is that untrusted content never becomes a page on mdame's origin.

| Threat | Defence |
| --- | --- |
| A website in another tab calls the local API | No CORS layer at all. A middleware rejects any request whose `Origin` header is present and not mdame's own origin, and rejects WebSocket upgrades the same way. An image or a script on another page sends no `Origin`, so for `/api/` and `/raw/`, it also rejects a request whose `Sec-Fetch-Site` is present and neither `same-origin` nor `none`. `same-site` counts too: a page on another port of the same host is same-site. |
| DNS rebinding: a hostile domain resolving to 127.0.0.1 | The same middleware rejects requests whose `Host` is not `localhost`, `127.0.0.1`, `[::1]` or the bound address, with the right port. If mdame is bound to all interfaces (`0.0.0.0` or `::`), any `Host` with the right port passes, because the browser can name the machine by any address or hostname. The token is then the defence: a rebinding page has neither the token nor the cookie. |
| Another device on the network, or another program on this machine | A random token (see Token). The first request that carries it sets an HttpOnly, SameSite=Strict cookie with a Max-Age of 400 days, the most that browsers keep. Every later request needs that cookie or the token in the query. The cookie name contains the port, so that two mdame on one machine do not overwrite each other's cookie. The token is compared in constant time. mdame opens the browser at `http://127.0.0.1:<port>/?c=<code>`, and prints a URL with a second code. A code stands for the token once: other accounts can read the browser's command line with `ps`, and a click on a printed URL in a terminal may start a browser too. The opened code works within a minute, the printed one within ten. A code that works answers with the cookie and a redirect to the same page without the code, so a reload never sends it again. A code that comes back was used by someone else first. mdame then makes a new token, keeps it, prints a new URL with a new code, and closes the WebSockets of the old token. Each other mdame that runs takes the old token until its restart. Without a display, as over SSH, mdame opens no browser. Beyond loopback, other devices need the token, so mdame prints `http://<address>:<port>/?t=<token>`. Open it on another device: a click on it here puts the token on a command line. On 0.0.0.0 and ::, which name no address that another device can use, mdame prints the URL with a code for this machine. A second line, `http://<this machine>:<port>/?t=<token>`, is for other devices. On a machine with other accounts, mount `/proc` with `hidepid=invisible`, so that they cannot read command lines at all. The token opens every file of the folder, not only those that the tree shows: a holder of the link can read each regular file of the folder, of any size, through `/raw`, such as a gitignored `.env`, `.git/config` or the snapshots in `.mdame/history/`. mdame serves plain HTTP, so a device that watches the network can read the token and the files: share a folder on the network only if it holds nothing secret, and only on a network that you trust. |
| A client holds connections open, by sending the headers of a request slowly, by keeping idle connections, or by reading no answer, until mdame has no file descriptor left and the browser cannot connect | A client must send the headers of each request within 10 s (`LIMITS.header` in `serve.rs`), from the start of its connection or from the end of the answer before. Otherwise mdame closes the connection. hyper's HTTP/1 server starts that timer as soon as a kept-alive connection goes idle, so the same 10 s close idle HTTP connections. A WebSocket leaves hyper's HTTP/1 state at its upgrade, so the timer does not close it: a tab keeps its WebSocket open while idle, since the socket carries the events. hyper has no limit on writes, and its header timer does not run while it writes: a client that sends many requests and reads none of the answers would hold the connection for good. So a write that sends no byte for 30 s (`LIMITS.write`) fails, and mdame closes the connection. The limit applies to the WebSocket of a tab too, after the upgrade: a tab that reads nothing for 30 s, such as one of a stopped browser, loses its socket. An idle socket writes nothing, so the limit does not close it. The limit covers the headers, not a body: the guard answers before it reads a body, and hyper then closes a connection whose body is not all there. These limits close an HTTP connection that sends nothing, and any connection that reads nothing. They do not close an idle WebSocket, so a client can open WebSockets and keep them, up to the limit of file descriptors: each idle one holds about 6 KiB, or less than 128 KiB once the client has let pongs fill its write buffer (see WebSocket). A client that keeps sending requests keeps its connection: the header limit starts again after each answer, so a request every 10 s or less is enough, even one that gets 403 for want of the token. A client that reads its answers slowly keeps it too, if it reads a byte within each 30 s. Such clients, like a flood of new connections, can still use up the file descriptors for as long as they go on: only a limit on the number of connections would stop them. mdame also holds each answer until the client has read it, or for 30 s if it reads nothing. So many connections that read slowly hold memory in proportion to the answers that they ask for: up to about 25 MB each for the view of a crafted markdown file of 1 MB, since JSON writes a control character in up to 6 bytes. |
| A client asks for many walks of the workspace, through `/api/tree` or `/api/search`, or many renders, through `/api/file` or `/api/render`, and leaves before the answers, so that the walks hold the threads that the reads of files need, the renders hold memory, or the requests hold their connections | The walks run one at a time (`WALKING` in `tree.rs`), which bounds their memory. Each request of a client first waits for its turn in a queue (`WALKS` in `queue.rs`), with no thread, and keeps that turn until its walk ends. Without the queue, each request waited for `WALKING` on a thread of tokio's blocking pool, which also reads the files for the view, the source and `/raw`: with `--read-only` on a folder of 2,000 files, 15,251 searches in 2 s, each closed after 50 ms, held 511 threads, and the next view of a file took 108 s. With it, that view takes 0.01 s, and mdame runs 22 threads. The queue holds 16 requests that wait for their turn (`PLACES`), and each waits 10 s at most (`WAIT`): a request that finds the queue full, or that waits longer, gets 503 `busy`. When hyper sees that the client closed its connection, it drops the request, which then leaves the queue and never walks. hyper does not see it in two cases, since it stops reading the connection: the request announces a body that it does not send, or bytes follow the request in the same write. Such a request keeps its place until its turn, then walks, or until its 10 s have passed, and its connection stays open until then. With no bound on the queue, 14,306 searches that announced a body of 1 byte, each closed after 50 ms, held 14,114 file descriptors and 246 MB 0.5 s after the client left, and the next tree took 150 s. With the bound, mdame held 12 descriptors and 15 MB, and the tree took 0.01 s. A walk that never ends, such as one of a mount that does not answer, makes each request wait its 10 s, then get 503, and the requests do not pile up. A client that keeps the queue full makes the tree and the search of the tabs get 503 for as long as it goes on, but the views of files do not wait for it. The watcher takes `WALKING` only, so that it waits for one walk of a client at most. Renders take a turn in a second queue of the same kind (`RENDERS`), with two turns, 16 places and the same 10 s. A render runs to its end, even when hyper drops its request, and a crafted markdown file of 1 MB, such as a table of 500 columns, holds about 425 MB for 3 s; an ordinary one holds about 70 MB. With `--read-only`, 4 and 8 views of such a table, each closed after 50 ms, took mdame to 1.73 GB and 3.41 GB. With the queue, 0.88 GB and 0.90 GB, and 32 views that announced a body that they did not send 0.99 GB: two renders, and the views that waited never rendered. A client that keeps this queue full makes the views and the previews of the tabs wait, then get 503, for as long as it goes on, and so does a crafted file that renders for hours (see Rendering). |
| A program on this machine that is built to attack mdame | Out of scope. Such a program can take the port while mdame is stopped, and then get the cookie and the unsaved text of the open tabs. It can also serve a page on another port of 127.0.0.1: if the browser opens it, it gets the cookie, since browsers send cookies to every port of a host. If you suspect it, delete the token file: every browser then needs the URL that mdame prints. |
| Another program on this machine uses the handoff to get in | mdame listens for no command. The two sides meet through files in `<state folder>/instances/`, which mdame makes 0700, as the state folder: the rights of that folder, and the rules of a sandbox on it, decide who takes part. A program that cannot read it finds no mdame and no code, and one that cannot write in it makes no code. The command and the mdame take only a regular file of this account that nobody else can read, so another account cannot plant a file that sends the browser to a page of its own. The command sends the token to nobody: if mdame stopped, another program may hold its port now. A code stands for the token until a browser uses it, for ten minutes at most, and opens only the mdame at its address. An agent in a sandbox must get no access to the folder at all: see Programs on this machine. |
| Another account gives mdame a token that it knows, through a link to the state folder in a folder where it can write, which it swaps for a folder of its own between two uses of the path: it can then read and write the workspace through the API | mdame opens the token file once, without following a link, then checks that the open file is a regular file of the current account that no group or other account can read, and reads that same file: a check by name, then a read by name, could each find another file. A token file that another account made is its own, so the check refuses it. If a check fails, the token lasts one run, with a warning. Precondition, outside the threat model, as for OpenSSH, which refuses keys in such folders: only the user may write in the folders that lead to the state folder (the home folder, `~/.local` and `~/.local/state`, or `$XDG_STATE_HOME` and its parents). An account that can write in one can replace the state folder and get the token, as in 0.2.3. |
| Path traversal or symlink escape | All workspace file access goes through a cap-std `Dir` opened on the root. No `std::fs` call takes a path that a client of the HTTP server supplies. There are two exceptions. The handoff: the guard looks for the file of the code of a URL in `instances/`, once it knows that the code is 32 hex digits. And `GET /themes/{name}.css`: `themes::read` joins the file name of the URL to the themes folder, then checks that it is a regular file and reads it. `theme_name` first refuses a name with a `/` or a leading dot, so the request names only a file of the themes folder (see User themes under On-disk formats). |
| Symlinks inside the workspace | Symlinked files that resolve inside the root open normally; a symlink with an absolute target is always an error in cap-std, even one pointing inside. The walk of the tree does not enter symlinked directories in v1. |
| Script in a markdown file, possibly agent-written | ammonia strips scripts, handlers and `javascript:` URLs before HTML leaves the server. |
| A cloned repository holds a `.gitignore` linked to `/dev/zero` or `/proc/self/pagemap`, or an archive holds a FIFO named `.ignore`: the walker of the `ignore` crate would read it without end | mdame reads the ignore files itself, and gives their lines to the crate: `.gitignore`, `.ignore` and `.git/info/exclude` of each folder. When `.git` is a file, as in a worktree or a submodule, it names a folder, where `commondir` can name another one, which holds `info/exclude`: mdame reads these files in the same way. It opens each file as it opens the files of the workspace (see the row below), and reads 16 KiB of it at most, whatever size the file says: a link to `/proc/self/pagemap` says 0 bytes but holds gigabytes. These checks hold for the file that mdame reads, so a file or a link swapped in meanwhile passes none of them. A file that is not a regular file hides nothing, and neither do the lines of a longer file after its first 16 KiB. The terminal names the file. The tree then shows what the rules were meant to hide, which `/raw` serves anyway. Crafted patterns cost memory as the square of their number when a name is matched against them: 32 KiB of `?N` lines asked for 8 GB. The cause is in globset, which keeps the capture groups of its patterns; the largest real ignore files, in Chromium and Firefox, hold 10 KB. The walk keeps the globs of each folder above the one that it reads, so one walk reads 1 MiB of ignore files at most: the files that it reads after that hide nothing, and the terminal names the first one. The walk runs on 4 threads, so these files can change from walk to walk. mdame reads the ignore files above the root only in a repository, since they count nowhere else. These limits stop the files that never end, and the plain cases of large ones, not crafted patterns. A 15 KB `.gitignore` of `?XY` lines next to 20,000 short names still asked for 3.3 GB, and 170 nested folders with 6 KiB each took 14 s. The cause is in globset, which ripgrep shares: accepted on 9 November 2026 as a known limit, and reported upstream. |
| A file of the workspace is a FIFO, or a program swaps it for one between the check of its path and its open: a plain open waits for a writer, maybe for ever, and holds a thread. A save would also hold the lock of every save | Each open of a workspace file checks the type of the path first, so that mdame opens no FIFO or device in the normal case: the open of a FIFO frees a writer that waits for a reader, which then loses its pipe. The open itself passes `O_NONBLOCK`, which a regular file ignores, and mdame checks the type of the open file before it reads, so a FIFO swapped in after the check fails at once. This covers the view, `/raw`, the source, the save, the search and the revisions (`open_regular` in `workspace.rs`). A new file, an image and a snapshot are created with `create_new`, which never opens a file that exists. The reads of the ignore files follow the same rule. |
| A workspace `.html` or `.svg` opened through `/raw` runs script on mdame's origin, which passes the guard | Two layers. `/raw` serves images with their own type and everything else as `text/plain; charset=utf-8`, so no page exists. Every file that `/raw` serves also carries `Content-Security-Policy: sandbox; default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'` and `X-Content-Type-Options: nosniff`: a sandboxed document gets an opaque origin, so its requests carry `Origin: null` (rejected by the guard) and no cookie. |
| Mermaid diagram text, possibly agent-written | `mermaid.initialize` sets `securityLevel: 'strict'` explicitly (also Mermaid's default), never `'loose'`. |
| Further defence for the page | `Content-Security-Policy: default-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; frame-src 'none'; object-src 'none'; frame-ancestors 'none'` (Mermaid needs inline styles; `default-src` does not cover framing, so another site could otherwise load the page in an iframe and trick clicks; the page itself needs no frame and no object), `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`. Remote `https:` images are allowed so README badges show, as on GitHub; scripts, styles and connections stay `'self'`. `/api` and `/raw` answers carry `Cache-Control: no-store`: a file may be private, and the browser's cache outlives the tab. |
| JSON endpoints called by plain HTML forms | Handlers that change state accept only `application/json`, or an `image/*` type for `POST /api/image`. A form cannot send them without triggering the Origin check. |

**Programs on this machine.** Any program on the machine can reach the loopback port, even one in a sandbox that cannot write the files itself: a Flatpak app with network access, a container on the host network, a coding agent. Without the token, such a program could write any file through mdame. The token stops it only if the sandbox also keeps it from reading the token. Coding-agent sandboxes often limit writes but not reads. Deny the agent reads and writes of mdame's state folder, writes of the folders that lead to it, and reads of the browser profile, whose cookies hold the token too. Deny the whole state folder, not only the token file: `instances/` holds the codes of the handoff, and a code gives the cookie of the token. Such an agent cannot use `mdame --reuse`, which finds no mdame, and its `mdame` must run inside its sandbox: a `mdame` command that can write in the state folder gives its caller a code in any URL that it prints, with `--no-open`, with no display or when the browser fails to open. So do not run an agent's `mdame` outside its sandbox, and do not approve a retry outside it. The advice to tell an agent to run `mdame --reuse <file>`, in the README, holds only for an agent that runs without such a sandbox. Writes matter as much as reads. An agent that can write in the state folder, or in a folder above it, can leave a code of its own in `instances/`, which mdame takes. It can also put a token file of its own there, which the next start takes: such writes gave the token to an agent in 0.2.3 already. Also give it a PID namespace of its own, which hides your other processes from it. The code in the URL that mdame opens is on the browser launcher's command line for a moment, and `hidepid` hides only the processes of other accounts. The editor's routes also open, save and create only the text types that the view shows. `POST /api/image` creates only a new image file, outside hidden folders. A hidden file, or a file in a hidden folder, must be markdown, and never under `.git` or `.mdame`, in any letter case. The rules apply through a symbolic link too (a hard link is the same file under a second name, which mdame cannot tell from the first). They apply to the workspace folder's own path too: in `~/.claude`, only markdown is editable, and mdame does not open a folder in `.git` or `.mdame`. A leaked token then cannot rewrite `.git/config`, an agent's settings such as `.claude/settings.json`, a CI workflow in YAML, a `Makefile` or a snapshot. It can still rewrite a data file that runs commands, such as `package.json` or `mise.toml`. It can also rewrite an agent's instructions, such as `CLAUDE.md`, a skill, or the markdown of an agentic workflow in `.github/workflows/`, which CI runs once you push it. A skill whose front matter lists `allowed-tools` runs those tools without asking. Accepted on 3 November 2026: you amend an agent's plan in mdame, and the root `CLAUDE.md` was writable already.

Tests cover each row: a request with a foreign `Origin`, a wrong `Host`, a missing token, on loopback too, a connection that never ends its headers or stays idle after an answer, a request for a walk dropped while it waits for its turn, one that finds the queue of walks full, one that waits past its limit, a `../` path, a symlink pointing out of the workspace, an in-workspace symlinked file, and an `.html` and an `.svg` under `/raw` returning `sandbox` (and `text/plain` for the `.html`). The guard rows land in milestone 1, the rest with their routes.

## On-disk formats

mdame keeps its own files and imports nothing from mdlive, so it starts with no revisions. The layouts follow mdlive v2.3.13, checked against `handlers/api.rs` and `config.rs`, except where noted.

**Revision snapshots.** Before a save overwrites a file, its previous content is copied to `<history root>/<relative path>/<unix milliseconds>.<original extension>`. Example: saving `api/rate-limiting.md` writes `api/rate-limiting.md/1771271566123.md` under the history root. The relative path is where the file really is: a link or a `..` in the path asked does not split the revisions of one file. The snapshot is opened with `OpenOptions::create_new`, so it never overwrites one that exists; on `AlreadyExists`, add 1 ms and retry. Its mode is 0600, since the file it copies may be private. After the save writes the file, mdame keeps the newest 20 snapshots of that file (`snapshots_per_file`), by the time in their name, and deletes the rest. A name dated after now, from a clock that was ahead, counts as the oldest: the list shows it last, and pruning deletes it first. Pruning always keeps the snapshot that the save just made, unless `snapshots_per_file` is 0: after a collision, its name can be ahead of the clock. Pruning waits for the write: with `snapshots_per_file = 0`, the snapshot still covers a crash during the write. It ignores snapshots already gone, and deletes no folder, no link, and no file whose name is not a snapshot's. A link at `.mdame` or `.mdame/history` stops the save: pruning through it could delete files of the workspace. If it fails, mdame logs a warning, and the save still succeeds. A test checks that two quick saves give two snapshots. An empty file gets no snapshot: writing over it loses nothing. A save of the text already on disk writes nothing and makes no snapshot, so a habit of pressing Ctrl+S does not push the real revisions out.

**History location.** The history root is `<workspace>/.mdame/history/`. When mdame creates `.mdame/`, it makes it 0700, since its folders follow the workspace's file names. It also writes `.mdame/.gitignore` containing `*`, so git, the `ignore` walker, ripgrep and agents skip it with no change to the user's own `.gitignore`. Revisions move with the workspace when it is renamed or moved.

**Watcher and tree.** `.mdame/` is never shown in the tree and its events are ignored, so snapshots never trigger `changed`.

**Config.** `~/.config/mdame/config.toml` (or under `$XDG_CONFIG_HOME`) holds what the user chooses. mdame reads it at start and never writes it. If the file is not valid, or has an unknown key such as a misspelled one, mdame stops at start with the error, so that a misspelled setting is never ignored in silence. All fields are optional:

```toml
snapshots_per_file = 20

[keys]
edit = "e"
revisions = ["h", "r"]
new_file = "n"
quote = "q"
search = "s"
filter = "/"
sidebar = "b"
help = "?"
```

Each action of `[keys]` takes a key or a list of keys. A key is one character that a key press types, Shift included, such as `E` or `?`: not a space, and not a control character. An action that the table leaves out keeps its default keys. A misspelled action, two actions on one key, a key that one action lists twice, or a key that is not one character, stop mdame at start with the error: the page could not tell which action a key press means. A value that is neither a string nor a list of strings, such as `edit = 1`, stops it too, with "give a key, such as "e", or a list of keys, such as ["h", "r"]". The keys of the editor and of the sidebar tree, such as Esc, Ctrl+S and the arrows, stay as they are.

**Token.** On loopback, mdame keeps the token in `<state folder>/token`, mode 0600, so that the cookie of a tab or a bookmark still works after a restart. The first start makes the file. mdame opens the file once, without following a link, and checks the open file before it reads it: it must be a regular file of the current account that no group or other account can read, and hold 32 hex digits. A check by name, then a read by name, could each find another file. A token file that fails a check, such as one that others can read, a link or a FIFO, gives a warning, and the token then lasts one run: delete the file to fix it. For a file that is not a regular file, the warning says `if a sandbox did not put it in place of the token file, delete it, then start mdame again: it is not a file`. Claude Code's sandbox on Linux puts `/dev/null` in place of a token file that it denies, and the real file then still holds the token of the open tabs. A mdame whose token lasts one run still takes a handoff, which does not use the token file. Deleting the file also locks every browser out, from the next start on. Beyond loopback, the token is new at each start, since its URL goes to other devices. mdame does not check the folders that lead to the state folder: only the user may write in them (see Security). A token file that another account puts there is its own, which the check of the open file refuses. mdame makes the state folder, and each missing folder on the way, 0700 before it writes the token there. If it cannot, or if a group or others can still enter the state folder then, the token lasts one run, with a warning.

**Instances.** `<state folder>/instances/` holds a file for each running mdame on 127.0.0.1 or ::1, named by its address, such as `127.0.0.1:4891`, with one line of JSON: `{"dev": <device>, "ino": <inode>, "machine": "<boot id>"}`. On macOS, `machine` is empty. Beside it, each code that a command left and that no browser used is an empty file, such as `127.0.0.1:4891.<code>`. mdame makes the folder 0700 and each file 0600. After a crash or a Ctrl+C, the file of a mdame stays, with no lock, until the next mdame at that address replaces it. See Handoff to a running mdame.

**User themes.** Any `~/.config/mdame/themes/<name>.css` appears in the theme picker as `<name>`, after the built-ins. A user file with a built-in's name overrides it. A link there counts too, wherever it points, since dotfile managers make such links. A theme name has no `/` and no leading dot, so a request names only a file of the folder.

**Browser-only preferences** such as sidebar width and open folders live in `localStorage` (see Front end).

## Front end and design

The front end is a small single-page app in TypeScript ES modules, bundled into `web/dist` (see Tooling). This section fixes the structure and the theme contract and records the owner's design decisions. The wireframes are in [mdame wireframes](https://claude.ai/artifact/N8wsSPTuHm3gvC3PnnWxwj).

### Structure

- `main.ts` reads `/api/state`, routes on the URL (`/view/<path>`, `/edit/<path>`), and wires the WebSocket.
- `api.ts` is the only module that calls `fetch`; it turns error bodies into exceptions with a code.
- Each screen module exports `mount(el, params)` and `unmount()`; state lives in plain objects, and changes re-render or morph only the affected region.
- Preferences that belong to one browser (sidebar width, open folders, preview visibility, split position, theme, content width, outline, spellcheck) go in `localStorage`, wrapped in try/catch, with every key prefixed `mdame:` so they never meet mdlive's keys on the same port.
- App element ids start with `mdame-`; no code reads elements through `window.<id>` globals.
- Logic with no DOM access (scroll-sync mapping, key rules, error mapping) lives in its own functions so `bun test` can cover it.

### Screens and regions

| Screen | Contents |
| --- | --- |
| View | Sidebar (filter, search button, sort, tree), rendered content with its change bars and outline, status bar (path, modified time, list of changes, actions) |
| Editor | Same frame; content area splits into CodeMirror and preview, with a divider; status bar gains unsaved dot and Save |
| Revisions | Inline diff in the editor (CodeMirror merge view) against a revision picked from a list, with Restore |
| Empty and not found | One line saying what happened and one action |
| Dialogs | Native `<dialog>` for confirm, name input, the shortcut help and the search panel. Toasts are a Later item |

### Keyboard

| Key | Action |
| --- | --- |
| `e` | Edit current file, from the block at the top of the view |
| `Esc` | Close editor, panel or dialog. The view shows the editor's top line at its top |
| `Cmd/Ctrl+S` | Save, if the text has unsaved edits |
| `Cmd/Ctrl+B`, `Cmd/Ctrl+I` | Bold, italic in the editor |
| `b` | Hide or show sidebar |
| `/` | Focus the sidebar filter |
| `↑`, `↓`, `←`, `→` | Move in the sidebar tree |
| `h`, `r` | Revisions (diff in the editor) |
| `n` | New file, in the folder of the focused row of the tree, else of the open file |
| `q` | Copy the lines of the selection as a markdown quote, with their path |
| `s` | Search the contents of the files |
| `?` | Shortcut help |

The letter keys and `/` and `?` are the defaults of the `[keys]` table in `config.toml` (see On-disk formats). The shortcut help, the tooltips and the placeholder of the filter name the keys that the table sets.

Shortcuts are ignored while typing in an input or CodeMirror, while a dialog is open, and when a modifier other than the listed ones is held. `keys.ts` implements this as one `keydown` listener and a map from key to handler. Esc and Cmd/Ctrl+S have their own listeners, since they must work inside CodeMirror: CodeMirror uses Esc first, to clear a selection or to close its search panel or completion list. Otherwise Esc closes the revisions panel first, then the editor, unless a dialog, a menu or the sidebar overlay is open. Cmd/Ctrl+S saves from anywhere on the page.

### Theme contract

A theme is one CSS file that sets variables on `:root` and nothing else. The app's own CSS, including `content.css`, uses only these variables, so any theme works with any version of the layout.

- **Surfaces and text:** `--bg`, `--bg-raised`, `--bg-sunken`, `--fg`, `--fg-muted`, `--border`, `--selection`.
- **Meaning:** `--accent`, `--accent-fg`, `--danger`, `--warning`, `--success`.
- **Type:** `--font-ui`, `--font-content`, `--font-mono`, `--content-width`, `--content-width-mono`. `--content-width-mono` is the width of the column with Font: Mono and Width: Default.
- **Code colours**, for the editor and rendered code alike through Lezer's `tok-*` classes: `--code-bg`, `--hl-keyword`, `--hl-string`, `--hl-number`, `--hl-comment`, `--hl-title`, `--hl-type`, `--hl-attr`, `--hl-meta`.
- `color-scheme: light` or `dark`, a standard CSS property. mdame loads the built-in theme of that scheme first, then the theme over it, so a user theme may set only the variables that it changes. Browsers also draw scrollbars and form controls to match. `boot.js`, a classic script in `<head>`, writes the links of the stored theme. The browser waits for them before its first paint: `main.js` is a module, which runs only once the page is parsed.

The diff's added and removed lines mix `--success` and `--danger` into the background, and a hovered or focused row mixes in `--fg`, so themes set no diff, hover or focus colours. The change bars use `--success` for an added block, `--accent` for a changed one and `--danger` where text was removed, so themes set no colours for them either. Shadows and backdrops stay translucent black, outside the contract.

The list was fixed on 28 October 2026. Milestone 8 documents it in `web/themes/README.md` with a commented template, because that file is what issue #15 users will copy.

### Design decisions

- Overall feel: a mix. Compact chrome, like a quiet tool next to a terminal, around a reading-first content column (measure and type).
- Sidebar: docked on wide windows, an overlay below about 900 px (opened with `b`). Width 180–480 px, default 260 px. Details decided on 18 October 2026:
  - At first load, only the folders on the path to the current file are open. Open folders are remembered per workspace (the `localStorage` key holds the root).
  - One sort button cycles name A→Z, name Z→A, newest first, oldest first; its icon shows the current order. Folders always come first, and a folder's date is its newest file. The choice is remembered.
  - Clicking a file goes to `/view/<path>`. Icons: one per family (markdown and text, image, CSV, data files, Mermaid).
  - The filter matches file names with `@leeoniya/ufuzzy` and shows a flat list, matched letters in bold, folder in grey. It shows 100 results at most, then the number of the others: in a large repository, one letter matches thousands of names. Over 1,000 matches, uFuzzy ranks none, so the 100 come unranked, without bold letters. ↑↓ choose (no row is highlighted until then), Enter opens the chosen result or else the first one (a wrong open here costs one click), Esc clears the field and then leaves it.
  - Hover action in milestone 3: copy path. "New file in this folder" comes in milestone 6, with `POST /api/file`.
  - Arrow keys in the tree, as in the WAI-ARIA tree pattern. ↑↓ move the keyboard focus between the visible rows, and stop at the ends. → opens a closed folder, and moves into an open one, to its first row. ← closes an open folder, and moves from any other row to its parent folder. Enter opens a file, as a click does. If the filter is empty, ↓ in it focuses the row of the current file, or the first row if that row is not shown. A click on empty space in the sidebar focuses the sidebar, and an arrow key then does the same. The focused row gets a grey background, stronger than a hovered row, in place of the browser's focus ring. The row of the current file keeps its own background, and gets a ring. The rows stay links and buttons, without the roles of an ARIA tree, so Tab still reaches the copy-path and new-file buttons, and the arrow keys work from them too. Decided 10 November 2026.
  - The tree builds only the rows near the view: 10 past each edge, and the focused row, from which the arrow keys move. Each row is 26 px high, at its place in a list as high as all the rows. With `web/api` of `mdn/content` open, the page held 20,000 elements, and each drag of the sidebar laid out 1,600 rows. The list is flat, so each row gives its depth and its place among its siblings to screen readers, with `aria-level`, `aria-setsize` and `aria-posinset`. The browser's find in page does not find the rows out of view: the filter does. The filter's results, 100 at most, are all built. Decided 12 November 2026.
- File header: none. Path, modified time and the actions (edit, copy raw, copy path, revisions) live in the status bar; content starts at the top edge. Copy raw reads the whole file into the tab through `/raw`, which has no size limit, so an image and a file too large to show (`too_large`) do not offer it.
- Editor: preview on the right, 50/50 by default, draggable divider, scroll sync.
- Revisions: inline diff in the editor (CodeMirror merge view) against a revision picked from a list. `h` or `r` in view mode opens the editor in diff mode.
  - Side by side: a toggle in the header of the revisions panel shows the revision on the left and the text on the right, through `MergeView`. Both panes are read-only: to edit, switch back to inline. `MergeView` builds its own two editors, so an editable right pane would move the text out of mdame's editor and back at each switch, and lose the undo history. The editor stays behind the panes with its inline diff, so the counts, the restore, the save and the reload from disk work as before. The notice of a change on disk shows above the panes, and its buttons work there. A change to the text reaches the right pane. `localStorage` keeps the choice. Decided 10 November 2026.
- Typography: IBM Plex Sans for UI and content, IBM Plex Mono for code, content width 60ch. The mono toggle sets the content in Plex Mono at 72ch. Fonts are bundled as woff2 (OFL). Decided 28 October 2026.
- View options: the palette button in the status bar opens a menu. It holds the theme (System, Light, Dark, the built-in Catppuccin and Minimal themes, then the user themes), the font of the content (Default, Mono), the content width (Default, Wide, Full), and the toggles of the outline, of the spellcheck and of vim keys. With `--read-only`, the menu leaves out the spellcheck and vim keys, which act on the editor only. Each choice lives in `localStorage`, per browser and per port. The theme was decided on 28 October 2026, the rest on 3 November 2026.
- Content width: Default is the theme's `--content-width`, 60ch in the built-ins. Wide is 80ch, and Full is the whole pane. Wide and Full set `--content-width` on `<html>`, so they win over the theme. They apply to the view and to the editor's preview. Decided 3 November 2026.
- Font: Mono sets `--font-content` to `--font-mono`, and Default's width to `--content-width-mono`, 72ch in the built-ins: a character of Plex Mono is wider than the average one of Plex Sans. Wide and Full keep their widths. Mono is a class on `<html>`, so it wins over a theme's `:root`. It applies to the view and to the editor's preview. The menu gives it a heading of its own, Font, with Default and Mono, as for the width. Decided 10 November 2026.
- Wide blocks: a table, a code block, a Mermaid diagram or a paragraph that holds an image alone grows past the text column when its content is wider, and the text keeps its width. A block grows only as far as its content needs, centred on the text as far as the room on each side allows. The room ends 32 px from the edge of the pane, and at the edge of the article when the outline is beside it, so blocks never go under the outline. A block still wider than the room wraps or scrolls inside, as before. Blocks inside a list or a quote stay in the column. The change bar of a grown block moves with it. The view and the editor's preview both have wide blocks. With Full, the only room is the article's padding beside the outline. Decided in a design session on 10 November 2026.
- Hidden folders: the tree shows each markdown file whose path has a hidden part, at any depth, such as `.claude/plans/a.md` or `.notes.md`. Other types there stay out. The walk never enters a `.git` or `.mdame` folder, at any depth and in any letter case, since some file systems ignore case. `.gitignore` applies as elsewhere, and so do `.ignore` and `.git/info/exclude`: they hide a folder such as `.claude/worktrees/`, so mdame needs no option of its own for it. The rules look at the whole real path of a file, the workspace folder's own path included: in `~/.claude` or `~/.config/notes`, the tree shows only markdown. Decided 3 November 2026; the ignore files 6 November; the workspace folder's path 9 November.
  - How it works: `wide.ts` measures the room on each side of the text, and sets it on the article as `--room-left`, `--room-right` and `--column`. Only the wide blocks inherit them, so a resize does not restyle the whole article. CSS does the rest: `width: max-content` up to the column plus the room, and a `translate` that centres the block and clamps it to the room. So the blocks need no style of their own, and a morph that keys blocks on their HTML still finds them equal. `layout.ts` lays an article out in one order, from one `ResizeObserver` on the article and its pane: the outline moves the column, the wide blocks take the room beside it, and the change bars follow their blocks.
- List of changes: the status bar lists the markdown files that are created or changed on disk while the tab is open. It leaves out the file on screen and the files of a `resync`. With one file, the item shows its name, and a click opens it. With several, it shows the newest name and `+N`, and a click opens a menu, newest first, with Clear at the end. Opening a file, from anywhere, removes it from the list. A second change moves a file to the top. A rename keeps its entry under the new name, and a removal takes it out. The list lives in the tab's memory. Decided 3 November 2026.
  - Settled on 5 November 2026, with the code: the item sits at the right of the status bar, before the version, with a dot in `--accent`. A rename that moves no listed file counts as a change to its new path: a program that saves by renaming a new file over the old one changes that file. A rename to a type that is not markdown takes the entry out.
- Change bars: a block that changed since you last saw the file gets a bar at its left, as in a git gutter. The bar is `--success` for an added block and `--accent` for a changed one. A `--danger` mark shows where text was removed. A bar marks the innermost block with a `data-sourcepos`, so a changed list item marks the item, not the list. Per file, the tab keeps in memory the version that you last saw: the version on screen when you last left the file. After each change, the page compares that version with the current one. The bars therefore add up, and a change that is undone loses its bar. A file that the tab has never shown has no bars. A new bar glows once, then stays; under reduced motion, it does not glow. The page diffs the lines with `diff` from `@codemirror/merge`. Decided 3 November 2026.
  - Settled on 4 November 2026, with the code: a block whose lines are all new is added; any other changed block is changed. Text removed inside a block marks the block as changed, and the `--danger` mark is for text removed between blocks. A changed table row marks the row. Opening the editor on the file does not leave it, so diff mode compares with the same version as the bars. A rename keeps the version last seen. Past 100 ms of diffing, the rest of the text counts as one change; past 55,296 distinct lines in the two versions, there are no bars. The bars sit in the article's left padding, in one column, whatever the depth of the block.
- Restore: the button puts the text of the revision in the editor, then saves it, as an edit and Ctrl+S do. Ctrl+Z brings back the text from before, with its unsaved edits. The save sends `If-Match`, so if an agent wrote the file meanwhile, the notice of a change on disk shows, and Overwrite writes the restored text. A revision with mixed line breaks comes back with its more common one, as after each save. The page holds the text of the revision already, so the server has no route for it. Decided on 16 December 2026.
- Last seen: if the text of a file differs from the version that you last saw, diff mode lists that version first, as "Last seen". Its Restore works as for a revision (see Restore), so the current text becomes a revision first. mdame makes revisions of its own saves only, so after an agent rewrites a file, this is how you undo the rewrite. Decided 3 November 2026.
  - Settled on 5 November 2026, with the code: "Last seen" is the version that the change bars compare with, and a file that the tab never showed has none. Leaving a file from its editor counts as leaving it with the text that the editor held. Back in the view of the same file, the file was never left, so the bars include the edits saved in the editor. Line breaks do not count in the comparison. As the first entry, it is the one that diff mode compares with when it opens.
- Search panel: `s`, or a button beside the sidebar filter, opens a dialog. The field is at the top. The matching files are on the left, newest first, with their number of matches. On the right are the matching lines of the selected file, with 2 lines of context, line numbers and the match highlighted, as the browser's find does. The panel searches as you type, from 3 characters, 150 ms after typing stops: the server cannot stop a search, so each keystroke must not start one. A new search cancels the request in flight. ↑↓ choose a file, Enter opens it at its first match, a click on a line opens it at that line, and Esc closes the panel. In markdown, the page scrolls to the block that holds the line; other types open at the top. Below 900 px, the preview goes under the list. The `/` filter keeps matching names only. A regex toggle may come later. Decided 3 November 2026.
  - Settled on 5 November 2026, with the code: a picked line opens the file at `#L<line>`, so a reload or Back scrolls to it again; an element whose id is that name wins. A file shows `20+` when its `more` is set, and the status line shows `50+ files` when the answer's `more` is set. A click on a file chooses it; Enter or a click on a line opens it. The highlight mixes `--warning` into the background, so that each theme gives it its own yellow.
- Outline: an "On this page" list of the h2 and h3 headings, to the right of the content column. It shows in the view only, for a file with 3 headings or more. The heading of the section on screen is highlighted, and a click on a heading scrolls to it. A dot marks each section that has a change bar. The outline needs 224 px: 200 px for the list and a gap of 24 px. If the space to the right of the centred column is narrower, the column moves left to make room. With Full, the column narrows instead. If moving the column is not enough, the outline hides. Its toggle in View options hides it too. Decided 3 November 2026.
  - Settled on 5 November 2026, with the code: only h2 and h3 count for the 3 headings. The column moves left only as far as the outline needs, so it does not jump when the pane narrows. With Full, the column narrows down to 480 px, about 45 characters; below that, the outline hides. A section ends at the next h1, h2 or h3, so an h4 stays in the section above it. If text was removed just above a heading, the dot goes to the section before. A click on a heading opens `#<id>`, as the heading's own link does. A heading with no id, which the sanitizer drops when it starts with `mdame-`, opens `#L<line>`. A heading is highlighted once its top is 48 px or less from the top of the pane. At the end of the file, the last one is. Near the end of a file, a heading cannot reach the top. Therefore, after a click on an entry or a page load with `#…` in the address, that heading stays highlighted until the pane scrolls. In View options, the toggle is the Outline item, under Show.
- Spellcheck: the editor turns on the browser's spellcheck, with the browser's dictionary. It underlines words in code too. A toggle in View options turns it off, with no reload. Decided 3 November 2026.
  - Settled on 6 November 2026, with the code: the toggle is the Spellcheck item, under Show, after Outline. It applies to the open editor at once, diff mode included.
- Shortcut help: `?` opens a dialog with the keys in four groups: Outside the editor, Editor, Sidebar tree, and Filter and search. In the editor, the letter keys type text. One list in the code feeds the dialog, and a test checks that each key that the page binds is in it. It shows ⌘ on macOS and Ctrl elsewhere. One line says that the editor keeps CodeMirror's own keys, such as Ctrl+F and Ctrl+Z. A footer line gives the version and links to the repository and to the licences. Decided 3 November 2026.
  - Settled on 6 November 2026, with the code: the dialog is titled "Keyboard shortcuts". A keyboard button in the status bar, before View options, opens it too, so that a user who does not know `?` finds it. "Licences" opens `/assets/THIRD-PARTY-LICENSES.txt`, which mdame serves, so it matches the running version; the file moved into `web/dist/assets/` for this. The test covers the keys of `bindKeys` and of the editor's keymap. The keys of the filter, of the tree, of the search panel, Esc and Cmd/Ctrl+S have their own listeners, and the list holds them by hand.
  - Settled on 10 November 2026: the arrow keys show as Lucide icons, with a label for screen readers. The bundled IBM Plex Mono has only ↑ and ↓, so ← and → came from a smaller fallback font.
- Pasted and dropped images: a paste or a drop of an image in the editor of a markdown file saves it in the folder of the file, through `POST /api/image`, and inserts `![](<name>)` at the cursor once the image is saved, with the cursor then between the brackets for the alt text. A drop first puts the cursor where the file lands. A pasted image is named `pasted-<date>-<time>` in local time, such as `pasted-2026-11-10-153012.png`. A dropped file keeps its name, with the extension of its type if it has none. A taken name gets `-2`, `-3`: mdame never writes over a file. The types are PNG, JPEG, GIF, WebP and SVG, up to 16 MB; `/raw` serves an SVG sandboxed, so its scripts never run. A file in a hidden folder gets no image: the tree there shows markdown only. A paste that holds text, such as part of a web page, pastes the text, as before. Several images give one link per line, and so does a second paste with the cursor still in the empty alt text of the first. The image stays on disk if the edit is undone or not saved. Decided in a design session on 10 November 2026. The link replaces the selection that the paste had, if it is still there. If the cursor moved during the upload, the link goes in at its new place, and the text that was selected stays. A text selected during the upload stays too. An upload is short: in a debug build, the link of an image of up to 4 MB came 21 to 261 ms after the paste. One paste uploads at a time, so the links go in the order of the pastes. A failed paste or drop shows its error in the status bar of the editor until a paste or a drop saves all its images, or a save succeeds; any other error, such as that of a failed save, wins over it. Decided on 6 December 2026, and the place of the link on 16 December 2026.
- Print: Ctrl+P prints the whole file alone, in the built-in Light theme whatever the screen shows, at the width of the page. The sidebar, the status bar, the outline, the change bars and the copy buttons stay off paper. A long code line wraps, and a block that fits on a page is not cut. In the editor, the preview prints. With the preview hidden, the text prints, without the line numbers, the focus frame, the cursor or the band of the current line. A diagram keeps the theme it was drawn in: for a light diagram, pick a light theme before printing. Decided 10 November 2026.
- Word count: the status bar of the view of a markdown file shows its words and its reading time, such as "1,234 words · 6 min", at 200 words a minute and at least a minute. The rendered text counts, without code blocks, diagrams and the errors of failed diagrams, and `Intl.Segmenter` finds the words in any script. Decided 10 November 2026. The count runs after the paint, and a live update keeps the last count on screen until then. Each top-level block keeps its count, so a live update counts only the blocks that it changed: decided 12 November 2026.
- Vim keys: the Vim keys item of View options, under Show, after Spellcheck, turns vim mode on in the editor. The choice lives in `localStorage` (`mdame:vim`), and applies to the open editor at once. The code of vim mode loads at the first use. `:w` saves, `:q` closes the editor, and `:wq` and `:x` save, then close. If the save fails, the close asks first, as for unsaved edits. After "Keep editing", the editor has the focus again. With a file name, as in `:w other.md`, each of these commands does nothing and gives an error: in Vim, it would act on another file. Esc in the editor belongs to vim: the editor stays open. Esc closes the editor from outside the text, such as from the status bar, and Ctrl+S still saves. Esc belongs to vim only while vim mode runs in that editor: if its code fails to load, as when mdame stops meanwhile, Esc closes the editor. The choice is stored only once the code has loaded: if it fails to load, the choice stays off, and the status bar of the editor says to turn it on again once mdame is back. An editor that opens with the choice on, and whose vim code fails to load, says to open the editor again. Ctrl+B and Ctrl+I keep their mdame meaning, bold and italic, over vim's, in every mode of vim: the vim plugin takes each key press before the keymaps of the editor, so these two keys are in a keymap scope of their own, which a key handler of the highest precedence runs first. Tab and Shift+Tab indent and indent less in insert mode only. In normal and visual mode, no key changes the text: vim passes these two keys on, the keymap of the editor passes them on too, and they move the focus, as elsewhere on the page. The shortcut help says so with vim keys on. The side-by-side panes of diff mode are read-only, with no vim keys. With vim keys on, the shortcut help says so. Decided on 6 December 2026, for a code that fails to load on 7 December 2026, and for Tab and Shift+Tab on 10 December 2026.
- Copy as quote: `q` copies the lines of the source that the selection in the view of a markdown file covers, as `path:3-4`, then each line as a quote, then a blank line, which ends the quote. The text that you type after it is not part of the quote. The quote runs from the line of the first character of the selection to its lowest line. That is the line of the last character, except where the selection ends in a footnote: its text comes last in the article, and its source can be above. White space does not count, and an image counts as a character: a selection often holds a line break at one end, as after a triple click, a drag that ends at the left edge of a line, or a drag that starts right of the end of a line, and the line on the other side of that break is not selected. Text outside the article, such as the status bar that a triple click on the last block reaches, does not count, nor does text that no element with a `data-sourcepos` holds, such as that of an HTML block. The line of a character comes from one walk of the article, which keeps the current line of the source. Each `data-sourcepos` sets that line when the walk enters its element and when it leaves it, and comrak gives one to inline elements too, such as a link or an image. Between two known lines, each line break of the text is one of the source. The white space between two blocks can add lines to the count, but the next block corrects it. A code block that has more lines than its text starts with a fence, so its text starts one line lower. The last line of an `h1` or `h2` of several lines is the underline of a setext heading, which is not text. Some text does not keep the line breaks of the source: a code span turns them into spaces, and the labels of a drawn Mermaid diagram are not its source. A selection in one of these quotes each of its lines, so a selection in a diagram quotes its whole block, the fence lines included. ammonia rewrites a raw HTML tag and drops a comment, so their line breaks are lost too. The count then ends above the next known line, and a selection that ends there ends that much lower, so that the quote can hold a line too many. A known limit: in a paragraph with a raw tag or comment that spans lines, the quote can also miss a selected line. In a test on files full of such tags, it missed one in 16 of 9,600 random selections. The walk visits each node once. The code before it asked the browser to compare each text node with the selection, and the browser counts the siblings of the node each time: `q` at the end of a file of 1 MB took 32 s, and now takes 0.2 s. The quote ends each of its lines with LF: mdame splits the source on CRLF, CR and LF, the line ends of markdown that `data-sourcepos` counts, so that a quote of a CRLF file holds no CR. A note in the status bar says which lines it copied, such as "Copied line 9 as a quote" or "Copied lines 9–12 as a quote", or asks for a selection. A known limit: a file can write `data-sourcepos` itself in raw HTML, since comrak passes an HTML block through and ammonia keeps the attribute, so `q` can copy other lines than the selected ones, such as an HTML comment that the view does not show. The copied text is still the file's own source, the note names its lines, and the change bars and the scroll sync trust these attributes too. Decided on 6 December 2026.
- Read-only mode: with `--read-only`, each request that is not a GET or a HEAD answers 403, `POST /api/render` included. That route writes nothing, but it renders text that the client sends, and a crafted text keeps a core busy for hours (see Rendering). `GET /api/source`, `GET /api/history` and `GET /api/history/view` answer 403 too: only the editor asks for them, and an answer holds a text of up to 8 MB whole. The JSON of a text of 8 MB of control characters is 50 MB, and 10 connections that read it slowly held 642 MB. A read-only page loads no editor, so it never asks for a preview, a source or a revision. A middleware after the guard refuses each such request before its body is read. `/api/file` gives `editable: false` for each file, so the page shows no Edit or Revisions button, and `e`, `h` and `r` do nothing. The page shows no new-file button, an `/edit/` address shows the view, the shortcut help lists no key of the editor, and View options leaves out the spellcheck and vim keys. Decided on 6 December 2026, for the preview on 11 December 2026, for the revisions on 12 December 2026, and for the source on 16 December 2026.
- Handoff: `mdame <path>`, where a running mdame serves that path, opens a new tab on it through a one-use code, then exits (see Handoff to a running mdame under Architecture). Kamal chose the new tab over an `open` event to the open tabs. A new tab also works when no tab is open, and it uses the open code of a first start. A locked file in the private state folder finds the running mdame, not a scan of ports 4891–4900: the token is the same for each mdame, and a request with it could go to a program that holds one of these ports now. A subfolder is refused, so that `mdame <folder>` keeps its own workspace, tree and search. A read-only mdame takes the handoff too: the command asks to see a file, and a second mdame that can write would go around the choice of `--read-only`. Decided on 6 December 2026.
- Handoff through files: until 16 December 2026, each mdame listened on a Unix socket in `instances/`, and the command asked it for a code. A socket is a second way into mdame, and the rights of a folder, or the rules of a sandbox on it, do not fully control a connection to it. So it needed defences of its own: a check of the user at each end, from the kernel, the token in each request, a check of the URL in the answer, three time limits and a limit on the line. They control a file, so the files need none of these. The files also work when the token file is gone or the token lasts one run, with a state folder whose path is too long for a socket, and with a mdame on each of 127.0.0.1 and ::1 at one port. The costs: a tab that a mdame stopped with Ctrl+Z gets waits for it, where the command skipped that mdame after a second, and a disk that ignores chmod has no handoff, as it keeps no token. A lock tells a running mdame from one that crashed, where a process id may belong to another program by now. Rejected: the port in a file, and an HTTP request with the token, which needs a route, a client and a time limit. Decided by Kamal on 16 December 2026.
- Moved files: the page follows its file by identity, not by its text. The server gives each file an `id`, its inode number and its birth time, in `/api/file`, in `/api/source` and in each `created` event. A rename on one file system keeps both. If a `created` event at another path has the `id` of the open file, the page takes it as the `renamed` that FSEvents cannot tell, whatever the order of the two events and the time between them. The file can be an image or a file over 1 MB, and its text can have changed. The rule of `renamed` applies: the page first asks whether the old path still exists, and stays on it if it does. So a hard link to the open file, or the backup of a save, moves nothing. The birth time is there because ext4 gives the inode number of a removed file to the next new file. A link has an `id` of its own, since it moves without its target. The page does not follow a copy that replaces the file (`cp a.md b.md && rm a.md`), or a move to another file system: the new file has an `id` of its own. Where the file system has no birth time, there is no `id`, and the page follows only what arrives as `renamed`. If the creation comes after the removal, the view shows "Not found", and the editor its notice, until the page follows the file. The `id` comes from `statx` on Linux and `fstatat` on macOS, since the metadata of cap-std gives no birth time in a static build for a file in a subfolder. Decided on 16 December 2026.
- Where the editor opens: `e`, Edit and Revisions open the editor with the source line at the top of the view at its top, and the cursor at the start of that line. Closing the editor, by Esc, `:q` of vim mode or Back, shows the line at the top of the editor at the top of the view. Both use the table of the scroll sync (see Editor preview and scroll sync), which maps a source line to a height and back, inside a block too. So the place holds in a code block or an image taller than the view, and in a file with no block, such as a CSV table or a text file. The line of the view is a fraction: the editor opens at the nearest whole line, which can be the blank line between two blocks. If the editor's top line is in a closed `<details>`, which shows no block, the view shows what is around the `<details>`. At the top of the view or of the editor, the other side starts at its top too, so that front matter shows. The line wins over the `#…` of the address, which stays as it is. The line goes to the lazy editor through an argument of `mount`. The side-by-side layout of diff mode hides the editor with `visibility`, not with `display`, so the editor keeps its scroll and its line. Decided on 16 December 2026.
- Hidden blocks: the scroll sync, the outline and the change bars skip each block that `checkVisibility()` calls hidden, such as the content of a closed `<details>`. Chrome 156 keeps a box for that content, laid out as if the block were open, so a test of `getClientRects()` took it as shown: the outline highlighted a heading inside, a changed block inside got a bar over the text below, and the preview took its top as an anchor. `checkVisibility()` also costs less: 38 ms against 200 ms for the 64,000 elements of the dense 1 MB file. Safari has it from 17.4 only, and the page worked in Safari 17.0 before: `isShown` in `shown.ts` calls it where the browser has it, and else tests `getClientRects()`, as before, so there a closed `<details>` hides its content only if the browser gives that content no box. Decided on 6 December 2026.
- A bad ignore file hides nothing: an ignore file that is not a regular file gives no rules, and one over 16 KiB gives those of its first 16 KiB (see Security). mdame left out the folder of such a file before, since its walker would have read the file, and an empty tree then named the file. Now mdame reads the file itself, and the tree shows the notes. The cost: if the line for `node_modules/` comes after 16 KiB, mdame walks and watches that folder. The terminal names the file, and the page does not. Decided by Kamal on 16 December 2026.
- Connections: a client must send the headers of each request within 10 s, from the start of its connection or from the end of the answer before, or mdame closes the connection. One limit serves for the headers and for idle HTTP connections: hyper's HTTP/1 server starts its header timer as soon as a kept-alive connection goes idle, so a separate idle limit, such as 60 s, would need a timer of mdame's own around each connection. A browser opens a new connection when it needs one, which costs little on loopback or a LAN. mdame serves each connection with hyper's HTTP/1 builder instead of `axum::serve`, which takes no settings. A write that sends no byte for 30 s closes the connection, through a wrapper of the connection whose writes fail with `TimedOut`: hyper has no limit on writes. 30 s is three times the header limit, so that a slow network or a busy browser keeps its connection, and the limit holds for the WebSocket too, where a tab that reads nothing for that long is gone. It speaks HTTP/1 only, as before: axum's `http2` feature is off, and browsers speak HTTP/2 only over TLS. Decided on 6 December 2026.
- Raw files: `/raw` sends a file in chunks of 64 KiB as it reads them, so a client that reads slowly makes mdame hold a few chunks, not the file. Before, mdame read the file whole and refused one over 64 MB: 30 connections that each asked for a file of 60 MB and read nothing held 2 GB of memory for the 30 s of the write limit. The answer has the `Content-Length` of the file at its open, and sends that many bytes at most: if the file grows, the rest stays unsent, and if it gets shorter, mdame closes the connection, so the client sees a cut answer. A program that writes the file in place during the answer, as mdame's own save does, can give a mix of old and new bytes. The read of the whole file could give such a mix too, but only during the read, not during the whole answer. A program that saves by a rename leaves the answer whole: the open file stays the old one. Decided on 12 December 2026.
- Walks and renders of clients: a request for `/api/tree` or `/api/search` waits for its turn in a queue, a tokio `Semaphore` of one permit (`WALKS` in `queue.rs`), then walks on a thread of the blocking pool. It keeps its turn until that thread ends its work, even if hyper drops the request meanwhile: a turn given back at the drop would let the next request take a thread while the walk of the dropped one still holds `WALKING`, and the threads would pile up again. The turn covers the whole search, its reads of files too, not only the walk: two searches no longer read their files at the same time, which costs a tab little, and the clients hold one thread of the pool at most. The queue is bounded, so that one client cannot make it hold more, whatever hyper sees: hyper drops a request whose client left only when it still reads the connection (see Security). A second `Semaphore` gives 16 places to the requests that wait: a request takes one with `try_acquire`, and gives it back when it gets its turn or when hyper drops it. A tab has at most one tree and one search that wait for a walk: the request of a newer tree or search aborts the one before, whose connection closes, so hyper drops it. Without the abort, a tab under steady writes in a folder of 20,000 files filled the 16 places with its own trees, and its newest tree got 503. A browser also sends at most 6 requests at a time to one host, shared by its tabs, so one browser takes 6 places at most, and 16 places hold the requests of two browsers. A request also waits 10 s at most, so that a walk that never ends cannot hold the places for good: 10 s is about 50 walks of 15,000 folders. Past either limit, the request gets 503 `busy`, with a message that says to try again in a moment. A search that takes longer than 10 s makes a tree that waits behind it get 503: the page keeps the tree that it shows, and asks again after 0.5 s, then after pauses that double, up to 10 s, until a newer tree replaces it. The search panel shows the message. The watcher takes `WALKING` without a turn, so that a queue of requests cannot hold back the events. A request for `/api/file` or `/api/render` waits the same way in a second queue, `RENDERS`, with two turns, 16 places and the same 10 s, then renders on a thread of the blocking pool, and keeps its turn until the render ends: the server cannot stop a render, and a crafted file of 1 MB holds hundreds of megabytes while it renders. Two turns, so that a long render, such as that of a dense file of 1 MB, leaves one turn to the other views. A view that gets 503 keeps what it shows, and asks again after 0.5 s, then after pauses that double, up to 10 s. A newer view of the tab aborts the request of the one before, as for the tree, and a tab runs one preview at a time: a tab has at most one view and one preview that wait for a render. A preview that gets 503 keeps its last render, and the next change asks again. Decided on 12 December 2026.
- Opens that a FIFO cannot block: each open of a workspace file passes `O_NONBLOCK`, then checks that the open file is a regular file. The check of the path before the open stays, at the cost of one more system call, so that mdame opens no FIFO unless a program swaps one in: the open of a FIFO frees a writer that waits for a reader, and that writer loses its pipe when mdame closes it. Decided on 6 December 2026.
- Watches that follow no link: on Linux, each folder is watched with `with_dereference_symlinks(false)`. `update_paths` takes all the new watches in one call, and stops at the first one that fails: mdame handles the error of a vanished or a denied folder, then passes the rest again. The setting adds `IN_DONT_FOLLOW`, which covers only the last part of the path. A link that replaced a folder since the walk gets a watch on the link itself, which costs one inotify watch. A folder below such a link is still watched through it, and a change behind the link sends its events. The next walk finds neither folder, and the watcher then drops their events. macOS keeps its watch of the whole root, since notify reads the setting on inotify only. Decided on 6 December 2026.
- Kept token: the token file goes through one open without a link, then the checks of the open file: a regular file of the current account that no group or other account can read. That stops a token that another account chose, since that account cannot make a private file of the current account. The folders above the state folder are not checked: only the user may write in them, a precondition, as for OpenSSH, which mdame does not enforce. An account that can write in one can replace the state folder and get the token, as in 0.2.3: on macOS, an inheritable ACL of its folder goes onto the token file, which `st_mode` does not show; on Linux, a FUSE mount with `allow_other` does the same; and anywhere, a link can send the token into a synced folder. So a umask of 002 or 000 keeps the token, as in 0.2.3. A token file that fails a check gets no new token after a theft either: the token lasts one run, as the warning says. Decided on 7 December 2026.
- Icons: Lucide, only the icons used, bundled as SVG; tooltips give the label and shortcut. The favicon is Lucide's `file-text`, in the accent of the built-in light theme, or of the dark theme when the system is dark. It cannot follow the theme picked in View options. Decided 9 November 2026.
- Built-in themes besides Light and Dark: Catppuccin Latte, Frappé, Macchiato and Mocha, from the palette and the style guide of catppuccin/catppuccin, and Minimal Light and Minimal Dark, from the default HSL formulas of kepano/obsidian-minimal with Primer's code colours. Each is a CSS file of `web/themes`, which loads over Light or Dark as a user theme does. A user theme of the same name replaces it. Each pair of the theme's own colours that the screens use passes: 4.5:1 for text, links and code, 3:1 for the change bars. The backgrounds that mdame mixes from them, for search matches, the diff and the focused row, are not checked: some dark themes give text under 4.5:1 there, and they stay as they are. Decided 10 November 2026. Where an original colour fails, the theme keeps its hue and saturation, and darkens or lightens it until it passes; a comment gives the original. Latte changes most: its green, peach, yellow and rosewater are pale on its base. `contrast.test.ts` checks every file of `web/themes`. Decided in a design session on 10 November 2026.
- Motion: one transition. Panels and the sidebar overlay slide in over 150 ms; nothing moves under `prefers-reduced-motion`.
- Default theme: follow the system. Until the user picks a theme, the page uses the built-in light or dark theme according to `prefers-color-scheme`, and switches live when the OS does; a picked theme is stored and wins. Decided 15 October 2026.
- Built-in themes: GitHub Primer light and dark, from `@primer/primitives` (11.10.0 checked), copied into `web/themes/light.css` and `dark.css`. Chosen for the highest text and muted contrast of the families compared (body text 15.8:1 light, 17.4:1 dark; muted 6.1 and 6.5) and for the look most people know from rendered markdown. Primer has no number, type or attribute syntax colours, so mdame maps them: number uses constant, type and meta use variable, attribute uses entityTag. Decided 15 October 2026.
- Alternative themes come later (see Later): Catppuccin and Minimal, the latter with Primer's code colours.

Process: the low-fidelity wireframes of the picker, view and editor were signed off on 15 October 2026 and are adjusted during testing if needed; the theme pass comes in milestone 8, when every screen exists.

## Tooling

mise manages the repo. `mise.toml` pins the tools (Rust toolchain, Bun) and defines the tasks:

| Task | Does |
| --- | --- |
| `web` | `bun ci` (frozen lockfile), then bundle `web/src` into `web/dist`. `web/notices.ts` then writes `web/dist/assets/THIRD-PARTY-LICENSES.txt` from the bundle's metafile: for each npm package in the bundle, its licence files, its NOTICE file, and its source URL. A package with no licence file stops the task |
| `dev` | The bundler in watch mode in the background, plus `cargo run`. The Rust server is restarted by hand and the browser refreshed by hand; in debug builds rust-embed reads `web/dist` from disk on each request |
| `fmt` | `cargo fmt` |
| `lint` | `cargo clippy -- -D warnings` |
| `test` | `cargo test` and `bun test` |
| `check-dist` | `mise run web`, then fails if `git status --porcelain -- web/dist` lists anything: a stale committed bundle. `git diff` alone misses new, untracked chunk files |
| `licenses` | cargo-about writes `THIRD-PARTY-LICENSES-RUST.txt`, git-ignored: the licence texts of the Rust crates in the binary, for each target of the release. It stops on a licence that `about.toml` does not accept. CI runs it, and so does each build of the release, through `.github/build-setup.yml` |

**No Node.** Bun is the package manager: `package.json`, a committed text `bun.lock`, and `bunfig.toml` with `linker = "hoisted"`, so there is one flat `node_modules/` (git-ignored) and a single copy of `@codemirror/state`, checked with `bun pm ls` (and `bun dedupe` if needed). Dependency install scripts stay off, which is Bun's default. `bun audit` and `bun outdated` cover maintenance; Renovate understands `bun.lock`.

**Bundler.** Bun's own bundler (`bun build`, ESM output, `--splitting` for Mermaid's and language-data's lazy chunks, and for the editor, which loads on the first edit: with the editor, the first page load took 758 KB of JavaScript, and without it 439 KB, `--minify`). Its output is reproducible, which `check-dist` depends on. Checked on 17 October 2026 with Bun 1.4.3: a test entry that imports codemirror, lang-markdown, language-data and Mermaid built 203 identical files (7.1 MB) in three directories, one of them installed fresh with `bun ci`. The output held no absolute paths, and `node_modules/` held one copy of `@codemirror/state`. If a later Bun breaks this, esbuild, installed through Bun as a devDependency, becomes the bundler, and only the `web` and `dev` tasks change.

**Users need only Rust.** `web/dist` is committed, so `cargo install mdame` never runs Bun or esbuild.

**Updates.** Renovate opens a PR for each update, as `renovate.json5` sets. The browser packages and Bun come in one PR a month. CI checks `web/dist`, and Renovate cannot rebuild it, so that PR needs `mise run web` on its branch, then a push. dist and cargo-about stay out: their versions are also in the release workflow, which `dist generate` writes.

## What to reuse from mdlive

Reuse mdlive's tests, formats and a few small functions; replace everything else. Clone v2.3.13 next to the new repo for reference. Any copied code keeps the MIT notice of mdlive and mdserve.

| From mdlive | Use it as | Where it goes |
| --- | --- | --- |
| `tests/websocket_test.rs` | Specification for the watcher: vim-style rename saves, delete-then-create, folder moves | `tests/watch.rs`, ported to the new events |
| `tests/api_test.rs`, `tests/workspace_test.rs` | Cases for path validation, create and save | route tests |
| `.mdlive/history` layout, prune-to-20 | Same layout under the history root, millisecond names, same default | `history.rs` |
| `csv_to_html` in `state.rs` | Starting point for CSV tables | `render.rs` |
| The 1 MB guard and its message | Same limit | `render.rs` |
| Catppuccin and light/dark variables in `templates/main.html` | Not needed: the built-ins come from current Primer and Catppuccin from its official palette. mdlive's light and dark were an earlier Primer palette | — |
| Mermaid theme mapping in `templates/main.html` | Which themes need `dark` | theme files |
| `docs/images/*.png` | Visual reference of the old UI during design | not shipped |

**Not reused:** `templates/main.html` as code, the launcher and handoff logic in `main.rs` and `lib.rs`, `state.rs`'s pre-rendered cache and global mutex, path checks in `handlers/api.rs` (cap-std replaces them), `watcher.rs`'s event handling (the debouncer replaces it, its tests stay), and all of `src-tauri/`.

## Testing

Rust tests carry the weight. The front end gets `bun test` unit tests for its pure modules, plus a short manual checklist per milestone rather than a browser test suite in v1.

Each test states one rule, and its name is that rule. The rules are:

- **One home per rule.** A rule is tested at the lowest layer that sees it with the real parts: real files in a tempdir, the real router. No mocks. Higher layers test only the wiring: that a route calls the logic, and that each kind of error gets its status, once.
- **Overlap needs a reason.** Two tests of one rule are allowed only if they check different things, and a comment says what. Example: unit tests own the mapping of notify events; watcher tests prove that the OS sends those events.
- **A rule that holds for every route is one matrix test.** Routes × inputs → status. A new route adds a row, not new tests.
- **The oracle follows the input space.** Few inputs: a table of examples. Many inputs (paths, URLs, encodings): a property test, with `proptest` or `fast-check`. Large output: an insta snapshot, but never as the only check of a security rule.
- **Decisions live in pure functions.** The code that touches the DOM, the files or the network stays thin. Integration tests or the manual checklist cover it.
- **A test stays only if it can fail for a reason that no other test catches.** A bug fix adds a regression test only if no test caught the bug. Libraries are not tested, except for a non-obvious behaviour that mdame relies on.
- **Mutation testing measures the suite.** At the end of each milestone, `cargo mutants` runs. A surviving mutant is a rule with no test, or dead code.
- **The suite stays under 10 s.** Only the watcher and WebSocket tests depend on time.

| Layer | How | Covers |
| --- | --- | --- |
| Unit | `#[cfg(test)]` modules | tree building, pruning, front matter stripping, port fallback |
| Rendering | insta snapshots of fixture files in `tests/fixtures/`, plus explicit checks for sanitizing | every file type, alerts, footnotes and in-page links, heading ids, task lists, sanitizing (a fixture full of hostile HTML), relative URL rewriting |
| Routes | build the router with a tempdir workspace, call it with `tower::ServiceExt::oneshot` | every route's success and error codes, the security rows as matrix tests, 412 on a stale save and 428 without `If-Match`, `/raw` headers |
| History | tempdir workspace | two quick saves give two snapshots, pruning, `.mdame/.gitignore` |
| Watcher | real files in a tempdir, wait for events with a timeout | the cases ported from mdlive's `websocket_test.rs`, the burst rule |
| WebSocket | a test client against a bound server | events arrive with relative paths; `resync` after lag |
| Handoff | a state folder in a tempdir, then the real router | the URL of a file and of the root, whose code the guard takes once, and whose second use is a theft, which drops the other codes; the refused paths; a root that was moved or deleted, with a new folder at its old path; the codes that open nothing: expired, for another mdame, or not a code; the life of a printed URL; a mdame that stopped, and the next one at its address; a mdame on another machine; the private folder and files; `--reuse` with no mdame that serves the path, and with a folder that the command cannot write in |
| Front-end unit | `bun test` on modules with no DOM | scroll-sync line-to-block mapping and interpolation, the key-map rules (ignore while typing, modifiers), API error mapping, what the page does for each live event |

Watcher tests are timing-sensitive: use generous timeouts (2 s) and assert on the set of events, not their exact order. CI on Linux and macOS runs `cargo fmt --check`, then `mise run lint`, `test` and `check-dist`, and on Linux `mise run licenses`. After each release, a job installs it with Homebrew, on Linux and on macOS, and checks that mdame starts and answers `/api/state`.

## Build order

Ten milestones for v1, released as 0.1.0, then two more before the Show HN, and two after it. Each ends in something the owner can run, with a review before the next starts. The wireframes were signed off on 15 October 2026.

1. **Skeleton.** clap flags, tracing, `AppState`, port fallback, security guard, rust-embed serving `web/dist`, `mise.toml` with tools and tasks, Bun install and the bundler reproducibility check (Bun, else esbuild), `open` on start, a page that shows `/api/state`.
   - Done when: guard tests pass (foreign Origin, wrong Host, missing token on 0.0.0.0), the bundler choice is settled, and `mdame` opens a page.
   - Rust focus: axum extractors and middleware, `Arc` state, `thiserror`.
2. **Workspaces.** Config read and write (atomic), recents, `POST /api/workspace`, `/api/complete`, `mdame <file>` and `<folder>`, picker screen, first-start history dialog (`needs_setup`, `PUT /api/settings`).
   - Done when: a folder opens from the picker and from the command line, recents persist, and the history choice is asked once.
   - Rust focus: cap-std `Dir`, shared state behind `RwLock`, serde.
3. **Sidebar.** `/api/tree` via the ignore walker; tree UI with open-folder memory, resize, hide, fuzzy filter, sort, icons, the copy-path hover action.
   - Done when: a repo with `node_modules` shows only tracked content and the filter finds files by fuzzy name.
4. **Viewing.** `render.rs` for every file type, ammonia rules, `/raw` with its headers, `/api/file`, Lezer highlighting with a fixture per listed type (check GraphQL and legacy-mode languages), Mermaid, copy buttons, not-found and empty pages, copy content and path. Time the 1 MB fixture.
   - Done when: insta snapshots cover each fixture and the hostile-HTML fixture renders inert.
5. **Live updates.** Debouncer, event mapping, burst rule, `/ws`, idiomorph patching, tree refresh, rename following, image refresh, `resync`.
   - Done when: the ported mdlive watcher cases pass and editing in vim updates the page without losing scroll.
   - Rust focus: threads to tokio channels, `broadcast` and lag handling.
6. **Editor.** CodeMirror setup, split and divider, `/api/source`, preview through `/api/render`, scroll sync, save with snapshot and the content-version check, keyboard map, unsaved guard, changed-on-disk notice, new file in folder.
   - Done when: a save made while the file changed on disk shows the notice instead of overwriting, first with JSON version fields and 409, then refactored to `ETag`, `If-Match` and 412.
7. **Revisions.** History list, merge view against a snapshot, restore, pruning; opened from view and editor.
   - Done when: restore is undoable from the panel.
8. **Themes and polish.** Theme contract fixed, light and dark built-ins, user themes folder, theme picker, status bar, dialogs, `--no-open`, a first README with attribution and licence notes, CI on GitHub Actions. The workspace picker and the choice of history location go.
   - Done when: a user theme dropped into `~/.config/mdame/themes/` appears in the theme picker without a restart.
9. **Agent workflow.** Markdown in hidden folders, shown and editable; the list of changes in the status bar; the change bars and "Last seen" in diff mode; the search panel; the content width; the outline; spellcheck in the editor; the shortcut help with its footer line.
   - Done when: Claude Code, with `plansDirectory` set to `.claude/plans`, writes a plan. The plan shows in the tree and in the list of changes, and one click opens it. When the agent rewrites it, the changed blocks get bars and the outline gets dots. In diff mode, "Last seen" shows what changed and restores it.
10. **Release.** Editing on macOS, CI on a macOS runner, release binaries through dist, and release 0.1.0 of the crate on crates.io. The watcher stops watching gitignored folders. With no Mac at hand, a CI job checks the release on macOS. The memory of mdame and of its tab is measured against VS Code, idle and on a large repository. The open points of milestone 8 close: CI actions pinned by SHA, a warning to use only themes that you trust, and the notice of `@primer/primitives`. The README leads with the reason for mdame: a markdown viewer and editor in the browser, beside the terminal, lighter than VS Code. Its comparison starts with VS Code, and its demo of the agent loop sets `plansDirectory`.
   - Done when: `brew install` gives a working mdame on Linux and macOS.
11. **Fixes for 0.1.1.** Live updates on macOS, through a check of the disk for each event, and the watcher tests on macOS. Security: the rules of hidden folders apply to the root too, `/api/*` refuses cross-site requests, the walker skips an ignore file that is not a regular file, and search answers cut long lines. Release: a licence that GitHub detects, the licence texts of the Rust dependencies in the archives, a changelog, `rust-version`, stripped binaries with attestations. A favicon. Then release 0.1.1.
   - Done when: the watcher tests pass on the macOS runner of CI, except the cases that the README lists as known issues. `brew install` gives a working 0.1.1 on Linux and macOS.
12. **Later items for 0.2.0.** Arrow keys in the sidebar tree, side-by-side diff, the mono toggle, wide blocks, the Catppuccin and Minimal themes, pasting or dropping an image into the editor, a print stylesheet, word count. Then release 0.2.0, and the Show HN.
13. **Fixes for 0.2.1.** notify-debouncer-full 0.8.0-rc.3, which fixes the folder delete on macOS and starts live updates at once on a large workspace. The watcher tests run on macOS as on Linux. The watcher follows no symlink. A write to an ignore file reloads the tree. The editor writes nothing on Ctrl+S with no edit, keeps a change made during its mount, and follows a rename of its file. A failed state check after a reconnection is tried again. The stored theme shows from the first paint. Copy content works in Safari. Then release 0.2.1.
   - Done when: the watcher tests pass on the macOS runner of CI in each run of the branch, with no rerun. `brew upgrade` gives a working 0.2.1 on Linux and macOS.
14. **Performance.** The open points of medium and large impact on performance: the preview of a text over 1 MB, the word count, the outline's highlight, the scroll sync, the morph of the view, a virtual tree, the tree's refetch, and the opening of a search result.
   - Then release 0.2.2.
   - Done when: each fix has its measure before and after, and the manual checklist on `mdn/content` and on the test files confirms them.
15. **Handoff and keys.** Read-only mode, custom key bindings, new file with `n`, vim key bindings, copy as quote, the handoff to a running mdame, and a tab that follows a renamed file on macOS, a known issue of live updates. Open points of the view and the editor: `e` opens the editor where the view is, the content of a closed `<details>` counts as hidden, a bad ignore file no longer empties the tree, and the nits of the image paste. Open points of security, for LAN shares: a timeout for idle connections and slow headers, opens that a FIFO cannot block, and watches that follow no link. Then release 0.3.0.
   - Done when: each item has its tests, the review loop finds nothing left to fix, and the checks in headless Chromium pass. CI passes on Linux and macOS once Kamal pushes.

After milestone 15, toasts and the launchd service wait.

## Open decisions


- **Settled in milestone 8:** the built-in themes map each contract variable to a Primer variable, and the theme pass checked each pair that the screens use. Dark sets `--accent-fg` to `bgColor-inset`, since Primer's white is 3.1:1 on its accent.
- **Settled in milestone 5:** notify-debouncer-full 0.7 pairs the two halves of a rename on inotify, for files and folders (`tests/watch.rs`).
- **Settled in milestone 4:** legacy modes such as TOML highlight through `highlightCode`; `@codemirror/language-data` has no GraphQL, so `.graphql` and `.gql` stay plain text (adding `cm6-graphql`, about 1 MB, was rejected on 18 October 2026).

## Decided

| Decision | Date |
| --- | --- |
| Name: `mdame` (say it *Madame*) for the crate and the binary; `mdlive` stays upstream's name | 10 October 2026 |
| Own files in `.mdame/`, `~/.config/mdame/` and `~/.local/state/mdame/`; no import from mdlive | 10 October 2026 |
| Default port 4891, with fallback to the next free port | 10 October 2026 |
| One server serves one workspace; tabs show different files of it; another workspace means another launch | 10 October 2026 |
| Workspace switching deferred to Later | 10 October 2026 |
| Revisions as an inline diff in the editor (`@codemirror/merge`); `similar` dropped | 10 October 2026 |
| Config fields of other apps need no preserving: mdame writes its own `config.toml` | 10 October 2026 |
| Architecture, API, protocol and libraries signed off; see the review log | 14 October 2026 |
| Security model signed off, with security reviews during the build | 15 October 2026 |
| Wireframes signed off, to adjust during testing | 15 October 2026 |
| Default theme follows the system; built-ins are GitHub Primer light and dark; Catppuccin and Minimal later | 15 October 2026 |
| Token from getrandom; when bound to all interfaces, the token replaces the `Host` list | 17 October 2026 |
| Bun is the bundler: its output is reproducible | 17 October 2026 |
| Recents move from `config.toml` to `recents.toml` in the state folder: they are state, and `config.toml` stays the user's | 18 October 2026 |
| An invalid `config.toml` stops mdame at start | 18 October 2026 |
| Tree: nested JSON, viewable files only, `.gitignore` applied without git, folder date from its newest file | 18 October 2026 |
| Sidebar key `b` instead of `k`: a memory hook (VS Code's Ctrl+B), works on every layout, and leaves `j`/`k` free for scrolling | 18 October 2026 |
| `mdame <file>` opens the file's folder with that file first, not the file alone | 18 October 2026 |
| Testing rules: one home per rule, matrix tests for rules that hold for every route, property tests, mutation testing per milestone; no list of invariants beside the test names | 20 October 2026 |
| A token on loopback too, kept in a 0600 file and a 400-day cookie: a sandboxed program that shares the network could otherwise write any file through mdame | 23 October 2026 |
| Reviews count a program on this machine only when it lacks the token. A program built to attack mdame is out of scope: one that takes the port after mdame stops, or that serves a page on another port of the same host. Defending against it cost too much: tabs that die at each restart, preferences that reset, and URLs that cannot be typed or bookmarked | 25 October 2026 |
| CI on GitHub Actions: fmt, clippy, tests and `check-dist` | 28 October 2026 |
| Licence: MIT, as mdlive and mdserve. `LICENSE` keeps mdlive's copyright lines, for the parts that mdame ported | 28 October 2026 |
| Milestone 9 takes the small Later items; the medium and large ones wait | 28 October 2026 |
| v1 is the version for a Show HN. It gains agent folders (view-only), handoff, what changed, full-text search, copy as quote, clickable task lists, width and font size, shortcut help, an agent snippet, macOS support and release binaries. Toasts and the mono toggle move to Later. Milestones 9 and 10 are new; the small Later items become milestone 11 | 29 October 2026 |
| Themes: the choice lives in `localStorage`, and `theme` leaves `config.toml`. A theme's `color-scheme` picks the built-in loaded under it and Mermaid's theme. Diff colours derive from `--success` and `--danger`. A status bar menu picks the theme. IBM Plex is bundled. Shadows stay outside the contract | 28 October 2026 |
| The workspace picker, the recents and workspace switching go: `mdame` with no path opens the current folder. Revisions live in the workspace only: the `state` mode and the first-start dialog go. mdame never writes `config.toml` | 29 October 2026 |
| A link in the themes folder is a theme, wherever it points: dotfile managers make them. Changed from refusing a link that leaves the folder | 2 November 2026 |
| What the browser or the terminal already does, mdame does not rebuild. Dropped: the font size presets, clickable task lists, file operations, the right-click menu, tabs, and the agent snippet and skill. The About dialog becomes a footer line of the shortcut help | 3 November 2026 |
| Milestone 9: markdown in hidden folders is shown and editable, except under `.git` and `.mdame`. The handoff goes to Later, and a list of changes in the status bar replaces it. Change bars compare with the version that you last saw. A search panel, the content width, an outline and spellcheck come in. Copy as quote and wide blocks go to Later | 3 November 2026 |
| Milestone 10 also measures memory against VS Code, stops watching gitignored folders, takes the open points of milestone 8, and leads the README with VS Code | 3 November 2026 |
| Milestone 10: no npm wrapper; static Linux binaries built with musl; on Linux the watcher skips gitignored folders, on macOS it drops their events; a CI job checks the release on macOS | 7 November 2026 |
| Live updates on macOS are a known issue of 0.1.0: FSEvents merges the kinds of the events of a path. The watcher tests run on Linux only | 7 November 2026 |
| The first walk of the watcher runs in the background: with notify-debouncer-full 0.7, watching 15,000 folders one by one takes 12 s | 7 November 2026 |
| No install script: dist's script takes over the PATH setup of other tools that dist built in `~/.local/bin`, such as uv. Homebrew, mise, Cargo and the release archives remain | 8 November 2026 |
| After tests on a Mac, live updates on macOS stay a known issue of 0.1.0. Their fix, a check of the disk for each event, comes after 0.1.0 | 8 November 2026 |
| The small Later items gain arrow keys in the sidebar tree | 6 November 2026 |
| Milestone 11 takes the fixes that 0.1.0 needs, and releases 0.1.1. The small Later items become milestone 12, without toasts, and release 0.2.0. The Show HN waits for 0.2.0 | 9 November 2026 |
| The watcher tests run on macOS too. Where FSEvents gives other events, a test expects them on macOS. The folder delete, which sends nothing on macOS, is ignored there | 9 November 2026 |
| Crafted ignore patterns can still make one walk cost gigabytes or tens of seconds, under any byte limit that keeps real ignore files: a known limit, as in ripgrep, to report to globset and the `ignore` crate | 9 November 2026 |
| `LICENSE` holds only the MIT text and its copyright lines, so that GitHub detects it. The notices of mdlive, Lucide, Feather and Primer move to `NOTICE`, which the package and the release archives hold | 9 November 2026 |
| The release archives carry the licence texts of the Rust crates, which cargo-about writes in each build of the release. The file stays out of git, and the npm texts stay in their own file | 9 November 2026 |
| Milestone 12 takes arrow keys, side-by-side diff, mono, wide blocks, the Catppuccin and Minimal themes, pasted images, print and word count, then releases 0.2.0. Milestone 13 takes read-only mode, custom key bindings, new file with `n`, vim key bindings, the handoff, and the known issues of live updates on macOS, with copy as quote as a candidate. The launchd service waits | 10 November 2026 |
| Milestone 13 ends with the release of 0.3.0 | 11 November 2026 |
| Renovate keeps the dependencies up to date, through the GitHub App. The browser packages and Bun come in one PR a month, rebuilt by hand. dist and cargo-about stay manual | 11 November 2026 |
| A release 0.2.1 of fixes comes before 0.3.0. An experiment with notify-debouncer-full 0.8 decides whether it takes the known issues of live updates on macOS | 11 November 2026 |
| 0.2.1 takes notify-debouncer-full 0.8.0-rc.3 and the fix of step 2b of the experiment, without waiting for 0.8.0. `about.toml` accepts BSL-1.0. On macOS, the watcher tests accept a repeated `removed` | 11 November 2026 |
| Milestone 13 takes the fixes for 0.2.1, and releases it. Handoff and keys become milestone 14, released as 0.3.0. The `test do` block of the Homebrew formula waits: dist 0.33.1 cannot write it | 11 November 2026 |
| Milestone 14 takes the open points of medium and large impact on performance. Kamal asked for it to run without him; Claude decides the design and records each decision. Handoff and keys become milestone 15 | 12 November 2026 |
| Milestone 14 releases 0.2.2, after its manual checklist | 12 November 2026 |
| The comment cleanup takes notify-debouncer-full 0.8.0-rc.4 and notify 9.0.0-rc.9, and asks notify for no access events: the folders that the walk opens no longer reach the watcher | 18 November 2026 |
| The comment cleanup releases 0.2.3, after its review loop and its manual checks | 18 November 2026 |
| The checks of the ignore files follow each path one name at a time, and refuse it as soon as it enters a file system of the kernel. Not `openat2` with `RESOLVE_NO_MAGICLINKS`: a path to `/proc/self/fd/<n>` for a number that nothing has open yet fails before any magic link, so it passes the check, then leads the walker into its own folder `<n>` | 18 November 2026 |
| notify-debouncer-full 0.8.0 replaces 0.8.0-rc.4. If a file is renamed, then deleted within the debounce window, 0.8.0 reports the removal of its old path, which rc.4 lost. A vim save then sends `removed` before `created`. mdame sends both, since the browser reacts as before | 4 December 2026 |
| Milestone 15 takes its six items, copy as quote, four open points of the view and the editor, and three open points of security for LAN shares. Items left out wait a long time: Kamal will not work on mdame for a while. The milestone runs without him: Claude decides each design and records it. The handoff opens a new browser tab on the running mdame. Vim mode adds `@replit/codemirror-vim` | 6 December 2026 |
| mdame reads the ignore files itself, and a bad one gives no rules. This replaces the checks of 18 November 2026, which followed each path one name at a time before the walker of `ignore` opened it, and the empty tree that named its cause, of 6 December 2026. Decided by Kamal, after the audit of 0.3.0 | 16 December 2026 |
| The handoff goes through files in the state folder, not through Unix sockets. This replaces the decisions of milestone 15 on the socket of each mdame, on the user at the other end of it and on the token in each request. Decided by Kamal, after the audit of 0.3.0 | 16 December 2026 |
| The page follows a moved file by its inode and its birth time, which the server sends as an `id`, and no longer by its text. This replaces the rule of 6 December, which compared the files created up to 2 s before or after. The page no longer follows `cp a.md b.md && rm a.md`. `--read-only` refuses `GET /api/source` again. Decided by Kamal | 16 December 2026 |
| Restore is an edit in the editor, then a save. `POST /api/history/restore` goes, and so does the rule that a revision is never restored into the editor. The file is still written at once, unless it changed on disk. Decided by Kamal | 16 December 2026 |
| The link of a pasted or dropped image goes in at the cursor when its upload ends. This replaces the rule of 6 December: the place of the paste followed each edit made during the upload. Decided by Kamal | 16 December 2026 |
| `e` and Esc keep the place through the table of the scroll sync, line by line, also inside a block and in a file with no block. This replaces the rule of 6 December, which worked by whole blocks: the first block whose top is in the view. Decided by Kamal | 16 December 2026 |
| The notice of a change on disk is an element above the text, not a panel of CodeMirror. With the revisions side by side, the panes stay and the notice shows above them. This replaces the rule of 10 November, which brought the editor back. Decided by Kamal | 16 December 2026 |

### Review log, 14 October 2026

- Workspace state: `std::sync::RwLock<Option<Arc<Workspace>>>` behind one accessor, `AppState::workspace()`.
- Two launches on one workspace allowed, with atomic config writes; detection added to Later.
- "Daemon mode" dropped from the wording; localStorage keys prefixed `mdame:`.
- Broadcast capacity 256; a batch over 100 events sends one `resync`. No render cache; render time logged.
- `src/lib.rs` plus a thin `main.rs`; core file module named `document.rs`; `api.rs` instead of `mod.rs`.
- Save conflicts by content hash: `GET /api/source`, `ETag` and `If-Match`, 412, 428 without `If-Match`; built first as JSON fields with 409. `POST /api/workspace` keeps 409; the `workspace` event stays.
- Heading ids on; fragment links never rewritten; app ids prefixed `mdame-`.
- `/raw`: images with their type, everything else as `text/plain`, every response sandboxed. Mermaid `securityLevel: 'strict'`. Remote `https:` images allowed. In-workspace file symlinks work; symlinked folders are not walked.
- History location `workspace` (with `.mdame/.gitignore`) or `state` (`~/.local/state/mdame/<encoded path>/`), asked on first start. Snapshot names in milliseconds with `create_new`.
- CI `check-dist` task; `mise run dev` is watch mode plus manual restarts. It passes `-p 4891`, so that a running mdame does not take the handoff (milestone 15).
- "No npm and no Node" became "No Node": Bun as package manager, and as bundler if its output is reproducible, else esbuild. Reason: hand-vendoring CodeMirror's ~20 packages without a lockfile duplicated `@codemirror/state`.
- highlight.js replaced by `@lezer/highlight`. Written ourselves: config and state paths (etcetera), the key map (tinykeys), `content.css` (github-markdown-css). anyhow dropped. `bun test` for pure front-end modules.

## Conventions for the Claude Code session

- This file is the spec. Update it in the same commit as any decision change.
- Start `CLAUDE.md` with: build and test commands, the module map from Repository layout, the security rules, and these conventions.
- The owner leads. Propose designs and explain trade-offs and Rust idioms; write code in small, reviewable steps, one milestone per branch.
- No new dependency without the owner's approval and a line in Libraries.
- Every route lands with its tests; every rendering change updates insta snapshots deliberately, not with a blanket accept.
- `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test` pass before each commit.
- Keep modules small and single-purpose; if a file passes about 400 lines, discuss a split.
- Never use `std::fs` with a path that came from a request; go through the workspace `Dir`.
