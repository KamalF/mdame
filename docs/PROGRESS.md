# mdame progress

Where the build stands against the milestones in `docs/SPEC.md`.

## How we work

One commit at a time. Claude writes the code and its tests, and runs fmt, clippy and the tests. Kamal reads the code and asks questions. Since the debouncer experiment, Claude writes each commit message, and quizzes Kamal first on a commit with decisions that are not obvious. A change with open design questions starts with a design session, right before its code. One branch per milestone.

## Milestones

| # | Milestone | Status | Commits |
| --- | --- | --- | --- |
| 1 | Skeleton | Done 17 October 2026, merged into `main` 18 October | 9 |
| 2 | Workspaces | Done 18 October 2026, merged into `main` the same day | 20, with the review fixes |
| 3 | Sidebar | Done 18 October 2026, merged into `main` the same day | 19, with the review fixes |
| 4 | Viewing | Done 18 October 2026, merged into `main` the same day | 16, with the review fixes |
| 5 | Live updates | Done 19 October 2026, merged into `main` 20 October | 56, with the review fixes |
| 6 | Editor | Done 25 October 2026, merged into `main` the same day | 68, with the review fixes |
| 7 | Revisions | Done 29 October 2026, merged into `main` the same day | 31, with the review fixes |
| 8 | Themes and polish | Done 3 November 2026, merged into `main` the same day | 31, with the review fixes |
| 9 | Agent workflow | Done 7 November 2026, merged into `main` the same day | 22, with the review fixes |
| 10 | Release | Done 8 November 2026, merged into `main` the same day | 50, with the review fixes |
| 11 | Fixes for 0.1.1 | Done 10 November 2026, merged into `main` the same day | 39, with the review fixes |
| 12 | Later items for 0.2.0, then Show HN | Done 11 November 2026, merged into `main` the same day; 0.2.0 released the same day, and the Show HN is next | 45, with the review and checklist fixes |
| 13 | Fixes for 0.2.1 | Done 12 November 2026, merged into `main` the same day; 0.2.1 released the same day | 25, with the review fixes |
| 14 | Performance, released as 0.2.2 | Done 12 November 2026, merged into `main` the same day through pull request 13; 0.2.2 released the same day | 13, with the review fixes |
| 15 | Handoff and keys, for 0.3.0 | Done 7 December 2026 on `m15-handoff-keys`, waiting for Kamal's push, merge and release | 55, with the review fixes |

Milestone 15 ends with the release of 0.3.0.

## Milestone 1: skeleton

- Axum server with shared `AppState` and `GET /api/state`.
- `ApiError` with the spec's JSON error shape.
- Guard: Origin and Host checks, and a token when bound beyond loopback (`-H`).
- Port fallback from 4891, over 10 ports.
- Flags: `-p`, `-H`, `-v`, `--help`, `--version`. Logs with tracing.
- The browser opens on start, through loopback when bound to `0.0.0.0`.
- Bun set up as package manager and bundler; its output is reproducible.
- mise tasks: `web`, `dev`, `fmt`, `lint`, `test`, `check-dist`.
- `web/dist` embedded with rust-embed, with ETag, 304 and the security headers.

## Milestone 2: workspaces

- `config.rs`: `Config` (theme, snapshots_per_file, history) in `config.toml`, `Recents` in `recents.toml` in the state folder; generic load (a missing file gives the default) and atomic save; the config and state paths.
- `Recents::add`: puts a path first, with no duplicate, and keeps 25.
- `AppState` holds the config, loaded at start; an invalid `config.toml` stops mdame with a readable error. `/api/state` returns `needs_setup`.
- `PUT /api/settings` saves `{history}` and returns the new state; a body that is not a known JSON setting gets 400.
- `workspace.rs`: `Workspace::open` canonicalizes the path and opens a cap-std `Dir` on the folder; a file opens its folder, with the file first.
- `AppState` holds the workspace. `mdame <path>` opens it at start and adds it to the recents; a recents file that cannot be read or saved only warns. `/api/state` returns the workspace as `{root, start}`.
- `POST /api/workspace`: `~` expansion, 409 when a workspace is open, 404 for a missing path, 400 for a relative one.
- `GET /api/complete` in `tree.rs`: path suggestions for the picker.
- `GET /api/recents`, newest first. The Rust side of milestone 2 is complete.
- `/api/state` returns `home`, so that the picker shows paths as `~/…`.
- The picker screen: `api.ts`, `picker.ts`, provisional `base.css` and `components.css`, and `bun test` for its pure functions. Until milestone 4, an open workspace shows a one-line placeholder.
- The first-start dialog in `dialogs.ts`: a native `<dialog>`; Continue or Esc saves the choice through `PUT /api/settings`.
- Messages that come from the OS lose their "(os error N)" suffix, on the command line and in the API.
- Review loop over milestones 1 and 2: 5 rounds and a simplify pass; fixes in their own commits. Follow-ups are listed under Open points.
- The picker highlights no row until ↑ or ↓: Enter opens the field's text unless you chose a row.

## Milestone 3: sidebar

- `GET /api/tree` in `tree.rs`: the `ignore` walker, run with `spawn_blocking`; `AppState::workspace()` gives 409 when none is open.
- `sidebar.ts` pure functions with `bun test`: sort, flatten, folders to open, fuzzy filter with `@leeoniya/ufuzzy`. Sidebar details recorded in the spec.
- The tree view: folders open and close, open folders are remembered per workspace, a click goes to `/view/<path>` (Back works), the current file is highlighted. Icons moved to a shared `icons.ts`.
- Sort button in a sidebar header: name A→Z, Z→A, newest, oldest, folders first; the choice is remembered; one icon per order.
- Filter: fuzzy match on file names, flat results with bold letters and the folder in grey; ↑↓, Enter (chosen or first result), Esc.
- Resize handle (mouse or ←→, 180–480 px, remembered), hide and show from the status bar (remembered), and below 900 px an overlay that Esc, the backdrop or opening a file closes.
- `keys.ts`: one listener and a key map; `b` hides or shows the sidebar, `/` focuses the filter. Ignored while typing in a field and with Ctrl, Alt or Meta.
- Copy path on hover: a button next to each row copies the workspace-relative path; a check or a cross shows the result.
- Review loop over milestone 3: 5 rounds and a simplify pass; fixes in their own commits. Links that leave the workspace and ignore files above it no longer reach the tree; the filter matches accented names.

## Milestone 4: viewing

- `render.rs`: markdown with comrak (GFM, footnotes, alerts, heading ids without prefix, `data-sourcepos`). Front matter is hidden: `---` by comrak, `+++` replaced with blank lines so the line numbers still match the file. insta snapshots of the fixtures in `tests/fixtures/`.
- ammonia rules in `render.rs`: the defaults, plus `class`, `id`, `data-sourcepos`, footnote and heading-anchor attributes, `section`, and task-list inputs (forced to checkboxes). A hostile-HTML fixture pins the output.
- Relative URLs become `/raw/…` paths: `render::markdown` takes the file's path and resolves them against its folder with `url::Url::join`; `#…` links stay as they are.
- One extension table: `render::Family` maps each extension to a family; `/api/tree` sends it on each file, and the sidebar picks the icon from it. `VIEWABLE` and `FAMILIES` are gone.
- `render::file(family, path, text)`: markdown, escaped code for text and data, `<pre class="mermaid">`, CSV tables with the `csv` crate, `<img src="/raw/…">`. A fixture and a snapshot for each.
- `GET /api/file` with `document.rs`: read through the `Dir` in `spawn_blocking`, 1 MB guard (images are not read), 404 for unknown, missing and non-file paths, 403 for `..`, absolute paths and links out. Timed: a dense 1 MB markdown file takes 0.9 s in release, ten times that in debug.
- `GET /raw/*path`: images with their type, any other file as `text/plain`, every file served with the sandbox CSP; the page's CSP middleware keeps a policy that a handler set. Tests for a `.png`, an `.svg`, an `.html`, 404 and 403.
- The view: `view.ts` fetches `/api/file` and shows the HTML in `#mdame-content`, drops late answers, and scrolls to `#…`; provisional `content.css`. Links to a file of the tree open it in the page; moving between `#…` of one file only scrolls.
- `codehl.ts`: code blocks coloured with Lezer and `classHighlighter` (`tok-*` classes, provisional `--hl-*` colours). `bun test` checks JSON, YAML, `yml`, TOML (a legacy mode) and Rust. `@codemirror/language-data` has no GraphQL: `.graphql` and `.gql` stay plain text.
- `diagrams.ts`: Mermaid, loaded on the first diagram, `securityLevel: 'strict'`, theme from `--mermaid-theme`; a diagram that fails keeps its source with the error below. `web/dist` is now 204 files, 7 MB, still reproducible.
- Copy buttons: one `copyButton` in `copy.ts` for the sidebar's copy path, a button on each code block, and the status bar's copy path and copy content (not for images). The status bar shows the file's path and modified time.
- Not-found page, and a "not shown here" page with a link to the raw file for an existing file of another type (`/api/file` answers `not_viewable`, still 404). Links in content open in the app. Empty-workspace page when the tree has no file.
- Review loop over milestone 4, fixes in their own commits: markdown whose HTML nests more than 256 deep gets a notice (ammonia is quadratic in depth; the check is a heuristic), at most two renders run at a time (409 otherwise), `/raw` refuses files over 64 MB (413) and reads with a bound, FIFOs are not opened, an unreadable file is no longer called "outside the workspace", `mdame-` ids and classes are dropped from content, the raw-file link on the "not shown here" page works, and a `#…` target is found again after Mermaid draws.

## Milestone 5: live updates

- `watch.rs`: the `Event` type sent to the browser, and the mapping from one debounced batch to events with workspace-relative paths. `.mdame/`, paths outside the root and paths below a symlink are skipped; events are sent unmerged; a batch over 100 events (reads not counted), or a rescan, gives `resync`. Events carry no `dir` flag (spec updated).
- The watcher starts with the workspace and stops when it is dropped: debouncer thread → tokio `mpsc` → a task → `AppState::events` (`broadcast`, 256). A watch that cannot start only warns. `tests/watch.rs` ports the mdlive cases; rename pairing on inotify is settled.
- `GET /ws` in `ws.rs`: each tab gets its own receiver; a lagging tab gets `resync`; a closed tab drops its receiver at once. Tests with a real client (`tokio-tungstenite`), including a foreign `Origin` refused with 403.
- Opening a workspace sends `workspace` with its root, so the other tabs still at the picker can follow.
- `live.ts`: the page connects to `/ws` before its first request and reconnects with backoff (500 ms doubling to 10 s); after a lost connection it reloads the state. A tab on the picker follows a workspace opened in another tab; a server restarted on another workspace reloads the page.
- The open file refreshes in place on `changed`, and on `created`, `removed` or `renamed` of it or of a folder holding it (and after a reconnection): the new HTML is coloured and its diagrams drawn off-screen, then morphed in with idiomorph 0.8. Checked in the browser: a plain write, a vim-style save, diagrams and code blocks keep the scroll position and the unchanged elements; a not-found page shows the file once it is created.
- The sidebar reloads on `created`, `removed` and `renamed`, keeping the open folders, the sort and the filter. A rename of the open file, or of a folder holding it, follows it with `replaceState` and keeps the scroll position. A removal asks the server again rather than showing not-found at once, since the file may already be back; the status bar is cleared on not-found. Checked in the browser.
- Images refresh: a `changed`, `created` or `renamed`-to image, or one in such a folder, gets a `?v=<time>` on every `<img>` that shows it, embedded or opened alone, and later renders keep that version so a morph cannot put the old image back. Checked in the browser.
- `resync`, like a reconnection, refetches the state, the tree, the open file and every workspace image on screen.
- Done when, checked on 19 October 2026: the ported mdlive watcher cases pass (`tests/watch.rs`), and saves from vim and nvim (`-u NONE`, run from a script) update the page with no reload, at the same scroll position.

- Review loop over milestone 5: 15 rounds and a simplify pass, fixes in their own commits:
  - The watcher no longer follows symlinked folders, and drops events below a symlink inside the workspace, so outside names never reach the tabs.
  - Reads (inotify `IN_OPEN`) no longer count in the burst rule: a tree walk in a workspace of over 100 folders made an endless `resync` loop.
  - The server sends events unmerged: three rounds found folder swaps that a merge turned into a wrong `changed`. The page tells saves from swaps by asking for the open file again, and follows a rename only when the open file is gone (Emacs and `set backup` saves).
  - The workspace opens in `spawn_blocking`, with the watcher started before the lock; the `workspace` root goes out as text.
  - Page: an image without `src` no longer breaks a file; a file moved onto the open one, a folder brought back, and images in a swapped folder refresh; one tree reload per batch; events during the first tree load are not lost; an open `<details>` stays open; a busy 409 during a refresh is retried; the filter keeps its arrow-key choice and the tree its keyboard focus; a date sort reorders on a change; a removed image leaves the page. An unreadable folder, or one deleted while the watch starts, no longer turns off live updates for the whole workspace.
  - Simplify pass: one rule in `onEvent` for every path event, with one render per batch; image versions looked up through the folders of their path; copy buttons replaced only when a morph copied them; `OWN_DIR` for `.mdame`.
  - Follow-ups and deferred nits are under Open points.

### Manual checklist

Run by hand on 20 October 2026: all 8 checks passed. Run mdame on a test folder, open a long markdown file, scroll halfway, then:

1. Save the file from vim, nvim and another editor: the text updates, the scroll stays, no `~` file shows in the sidebar.
2. Add, delete and rename files and folders from a terminal: the sidebar follows, keeping open folders, the sort and the filter.
3. Rename the open file, then its folder: the address follows, Back does not lead to the old name.
4. Delete the open file: "Not found", and an empty status bar. Write it again: the file shows.
5. Change an image that the file shows, then the file itself: the new image stays.
6. Create a few hundred files at once (`for i in (seq 300); touch $i.md; end`): the page catches up once.
7. Open two tabs on the picker, open a workspace in one: the other follows.
8. Restart mdame: the page reconnects; on another workspace, it reloads.

## Test cleanup before milestone 6

Done 20 October 2026, after the testing rules in `docs/SPEC.md`:

- The guard as one table test.
- `tests/routes.rs`: every route refuses a foreign `Origin`, every route that changes state takes JSON only, every path route stays in the workspace. The per-route copies are gone; `tests/common` holds the shared helpers.
- One home per rule: front matter, `.mdame` filtering, lookup-table tests. The hostile-HTML test checks for dangerous tags, attributes and URLs, beside its snapshot.
- Property tests (`proptest`, `fast-check`) for relative URL rewriting and the view URL round trip.
- `live.react`: the page's reaction to a live event, as a pure function with tests.
- `cargo mutants` baseline: 294 mutants, 31 missed. Tests added for the constant-time token compare, the 1 MB and 64 MB limits at their boundary, the port fallback on other errors, the refusal message and a workspace path through a file. The mutants that no test should catch are excluded in `.cargo/mutants.toml`, each with its reason.
- Under load, a watcher test failed in 1 of 40 runs (an extra `changed` from a late batch), which counts a mutant as caught when no check caught it. `cargo mutants` now runs the tests through nextest, whose `mutants` profile retries the watcher and WebSocket tests twice. The full run with retries, on 20 October 2026, found 5 more survivors that the baseline had counted as caught: tests for an unreadable config file and for a link to a file in the completion, and 3 more exclusions.

## Milestone 6: editor

Decided on 20 October 2026:

- A save writes the file in place (truncate, then write). The inode, the permissions and the hard links stay. The snapshot covers a crash during the write.
- If the file changes on disk and the editor has no unsaved edits, the editor reloads it silently, with a minimal change so that the cursor and the scroll stay. If the editor has unsaved edits, a notice offers Reload (one transaction, so Ctrl+Z gets the edits back) or Overwrite (the disk version becomes a snapshot first). A deleted file gets the same notice, without Reload; its Overwrite creates the file again. A `changed` event whose version equals the editor's base version is our own save.
- The editor refuses a file that is not valid UTF-8, and an image.
- The editor and the save share one size limit: 8 MB.
- Pruning waits for milestone 7.
- A revision is the content on disk just before mdame writes over it. Saves from other editors make no snapshot, and Reload keeps the discarded edits only in the undo history.

Rules, as test names, by commit:

1. `history.rs` (done): `workspace_mode_keeps_history_in_dot_mdame`, `creating_dot_mdame_writes_its_gitignore`, `an_existing_dot_mdame_is_left_as_it_is`, `state_mode_keeps_history_under_the_encoded_workspace_path`, `encode_path_replaces_every_non_alphanumeric_with_a_dash`, `snapshot_goes_under_the_file_path_named_by_the_time`, `two_snapshots_in_the_same_millisecond_are_both_kept`.
2. `GET /api/source` (done): `source_returns_the_text_and_its_version`, `version_follows_the_content`, `source_refuses_what_is_not_utf8_text` (an image too: 404 `not_viewable`), `source_refuses_a_file_over_the_edit_limit`; rows in the `tests/routes.rs` matrix.
3. `PUT /api/file` with JSON `content` and `base_version`, 409 (done): `save_writes_the_content_when_the_version_matches` (it also returns the new version), `save_snapshots_the_old_content_first`, `save_with_a_stale_version_is_refused_and_writes_nothing`, `save_of_a_deleted_file_is_refused`, `save_takes_content_up_to_the_edit_limit`; rows in the routes matrix. A save never creates a file: `POST /api/file` does, as the spec says.
4. `POST /api/render` (done): `preview_gives_the_same_html_as_the_view`, `preview_over_1_mb_shows_a_notice`; rows in the routes matrix.
5. Editor screen (done): `/edit/<path>`, `e` and the Edit button open it, `Esc` closes it, Cmd/Ctrl+S and the Save button save, an unsaved dot, a dialog before in-app navigation loses edits, and the browser's leave-page warning. No unit test: all of it is DOM wiring or CodeMirror's own `doc.eq`; the manual checklist covers it. A save error shows in the status bar until the notice of commit 9.
6. Split, divider, preview (done): the preview renders through `POST /api/render` 150 ms after typing stops, morphed in as a view refresh; the divider and the preview toggle are remembered in `localStorage`. `latestOnly` (`latest.ts`): `an answer older than the latest call is dropped`. The review replaced it with the queue of `serial.ts`: a tab runs one render at a time. `load` and `store` moved from `sidebar.ts` to `storage.ts`.
7. Scroll sync (done): `scrollsync.ts`, with no DOM: `maps a line to the last block starting at or before it`, `interpolates towards the next block`, `before the first block is the top`, `past the last block is the end`, `a block that would move back is skipped`, `preview to editor inverts editor to preview` (property test, between the first and the last anchor). The wiring in `editor.ts` keeps the preview aligned after each render.
8. Ctrl+B, Ctrl+I, Tab, line numbers (done): `format.ts`: `bold wraps the selection`, `bold unwraps an already bold selection` (markers just outside the selection or at its ends, `*` only: `_` is often part of a name), `bold on an empty selection puts the cursor between markers`, the same three for italic, `bold and italic stack`, `tab inserts two spaces at the cursor`, `tab indents the selected lines`. Shift+Tab removes one indent level. `basicSetup` already shows the line numbers.
9. Changed-on-disk notice (done): `disk.ts`: `a change whose version equals the base is our own save`, `a change with unsaved edits shows the notice`, `a change without unsaved edits reloads`, `a removal shows the notice with nothing to reload`, `a reload keeps the cursor between two changes`, `a reload gives the text on disk` (property test). `live.ts`: `concerns names the open file, a folder holding it, and either end of a rename`. The notice is a CodeMirror panel above the text. A deleted file gets the notice even without unsaved edits. A save refused with 409 shows the notice (412 since rule 11). Saves and disk checks run one at a time. The reload diff comes from `@codemirror/merge`, a milestone 7 dependency added early.
10. New file in a folder (done): `POST /api/file` with `{path}`: `create_makes_an_empty_file`, `create_of_an_existing_file_is_refused`, `create_refuses_a_type_that_the_editor_cannot_open`, `create_in_a_missing_folder_names_the_folder`, `create_stays_in_the_workspace`; `save_of_an_empty_file_makes_no_snapshot`; a row in the routes matrix. `dialogs.ts`: `a name with no extension gets .md`, `a name with an extension stays as typed, without the spaces around it`, `an empty name gives null`. A hover button on folder rows and a button in the sidebar header open the new-file dialog. The deleted-file notice offers Recreate: it creates the file, then saves.
11. Switch to `ETag`, `If-Match`, 412, and 428 without `If-Match` (done): `GET /api/source`, `PUT` and `POST /api/file` send the version as an `ETag` header and no longer in the body. `save_with_a_stale_version_is_refused_and_writes_nothing` (now 412), `save_without_if_match_is_refused` (428), `if_match_must_be_one_strong_etag`; the source, create and routes tests read the header. In the client, `send` in `api.ts` gives the response, for its headers.
12. Manual checklist, `cargo mutants`, review loop.

- Review loop over milestone 6: 29 rounds and a simplify pass, converged on 24 October 2026. On 25 October, Kamal chose a simpler access design than the one that the review had reached (see the SPEC's Decided table), and the review's fixes were regrouped by topic: they are the commits after 849e238.
  - Access: the token is required on loopback too, and kept in a 0600 file. The URLs that mdame opens and prints carry one-time codes; a code used twice gives a new token. Programs built to attack mdame from this machine are out of scope.
  - Saving: a failed save leaves the file and the history as they were. A save of the text on disk writes nothing. A file renamed over the path during a save gets 412. Saves and disk checks run one at a time, and none is dropped.
  - Limits: the editor opens only visible text files that the view shows, through links too, and the picker refuses hidden folders. Snapshots, `.mdame` and the state folder are private.
  - Page: one preview render at a time; the file's line breaks are kept; a reload keeps the cursor across many changes; a deleted file counts as unsaved; Esc, Ctrl+S and Ctrl+B/I fixes. After a lost connection, the page sends nothing until mdame is back on the same folder.
- `cargo mutants` after the review, on 25 October 2026: 381 mutants, 13 missed and 3 timeouts. Tests now catch 6 of them (`watch_around`, which notify's partial watches had hidden, and `has_display`). `run` names every field of its access, so that a lost token does not compile. The 9 others are excluded with their reasons. A run over the changed files then found none missed.

### Manual checklist

Run by hand on 25 October 2026: all 24 checks passed. These checks cover what no unit test covers. Run mdame on a test folder that holds a long markdown file, in Chrome and Firefox.

Editor:

1. `e` and the Edit button open the editor, and Esc closes it. Ctrl+S and the Save button save. The unsaved dot shows after an edit and clears after a save, or after an undo back to the saved text. With unsaved edits, Back or a click in the sidebar asks first, and closing the tab warns.
2. Drag the divider and hide the preview: both stay as set after a reload.
3. Scroll the editor, then the preview: each pane follows the other. Scroll a long file to its middle, then run "replace all" (Ctrl+F) with a longer text: both panes stay on the same section. Checked on 21 October 2026 with Chrome's scroll anchoring off.
4. In Firefox, scroll the preview of a file with a closed `<details>` near the top: the editor does not jump to the line of the hidden block.
5. Ctrl+B and Ctrl+I wrap a selection and unwrap it; Tab indents the selected lines.
6. Change the open file from a terminal: with no edits, the editor reloads it with no notice, and the cursor stays. With edits, a notice offers Reload and Overwrite. Delete the file: the notice offers Recreate.
7. Open a file in the editor, make no edit, and delete it from a terminal: the unsaved dot shows, and Esc asks first.
8. The new-file button of a folder opens the dialog; the new file opens in the editor. `docs//notes` gives `docs/notes.md`.
9. In the editor of a large file, type in several bursts: DevTools shows one `POST /api/render` at a time.
10. On an image, a hidden file, or a file over 8 MB, the status bar has no Edit button, and `e` does nothing.
11. With the system in dark mode, the editor's cursor, selection and line numbers are readable, and so is the completion list that `<d` opens.
12. With Caps Lock on, Ctrl+S in the editor saves and opens no browser dialog.
13. With unsaved edits, a click on a `#…` link in the preview keeps them.
14. Below 900 px, with the sidebar overlay open over the editor, the first Esc closes the overlay, and the second closes the editor.
15. With unsaved edits, press Back, change the file of the previous page on disk while the dialog is open, and choose Keep editing: the editor is still there.

Connection:

16. Stop mdame while the editor has unsaved edits, and press Ctrl+S: the status bar says to try again once mdame is back. Start mdame again: the tab reconnects, and Ctrl+S saves.
17. Restart mdame on the same folder: the open tab keeps working, with the same sidebar width and open folders.
18. Restart mdame on another folder: the tab reloads. With unsaved edits, stay on the page: Ctrl+S writes nothing and says to copy the text and reload.

Access:

19. mdame opens `http://127.0.0.1:4891/?c=…`, and the address bar then shows no `c=`. A reload of that tab after a minute still works (the cookie).
20. Open `http://127.0.0.1:4891/` in a private window: 403 "missing or wrong token".
21. The URL that mdame prints works once, within ten minutes. A second use gets 403: mdame prints a new URL, and the tabs of the old token get 403.
22. Delete `~/.local/state/mdame/token` and restart mdame: the old tab gets 403, and the new one works. Keep the old tab in a browser that mdame does not open: the tabs of a browser share the cookie.
23. Start mdame over SSH, with no display: it opens no browser and says to open the printed URL.
24. Start mdame on a large folder whose first walk takes over a minute: the opened tab still gets in. Checked on 25 October 2026 on `~/dev`, with mdame paused for 75 s during the walk.

## Milestone 7: revisions

Decided on 25 October 2026:

- A revision goes under the real path of its file, relative to the workspace. A link or a `..` in the path asked does not split the revisions of one file.
- `GET /api/history` creates no folder. A file that mdame never saved over has no revisions.
- The `id` of a revision is its file name, such as `1771271566123.md`. The routes refuse any other form: digits, then an optional extension, with no `/`.
- Pruning runs after the write. It keeps the newest `snapshots_per_file` revisions (20 by default), ordered by the time in their name, and the snapshot that the save just made. It deletes no file with another name, and no folder or link. A failed prune gives a warning and does not fail the save.
- Restore writes the bytes of the revision over the file, as a save does. It writes in place, after a snapshot of the current content, and one at a time with the saves. It needs no `If-Match`: the snapshot keeps the text that it replaces. If the revision equals the file, restore writes nothing. A deleted file gets 404. Restore refuses a revision or a file that is not UTF-8, as the editor does.
- Diff mode follows the wireframe. The editor shows its text as an inline diff against the chosen revision, and stays editable. The list of revisions takes the place of the preview, with Restore below it. No revert per change: restore writes the whole file, since the spec dropped restoring into the editor.
- With unsaved edits, Restore replaces them as Reload does, in one undo step: Ctrl+Z brings them back.
- The list shows the time and the size of each revision. Only the chosen revision shows its count of added and removed lines: a count on each row would fetch every revision.
- `h`, `r` and a Revisions button in the status bar open diff mode against the newest revision.
- Esc closes the revisions panel first, and the editor stays open. A second Esc closes the editor, as with the sidebar overlay.

Decided on 28 October 2026, after the review:

- A revision name dated after now, from a clock that was ahead, counts as the oldest: the list shows it last, and pruning deletes it first.
- In `state` mode, two workspaces whose paths encode to one name, such as `/x/my notes` and `/x/my-notes`, share one history. The layout stays. When a workspace opens in `state` mode, mdame warns in the terminal if a recent workspace encodes the same.

Rules, as test names, by commit:

1. Revisions under the real path (done): `a_snapshot_goes_under_the_real_path_of_the_file`.
2. Pruning (done): `prune_keeps_the_newest_snapshots` (by time, not by name: `999` is older than `1000`), `prune_deletes_no_other_file`, `save_prunes_to_snapshots_per_file` (20 by default), `a_save_succeeds_when_pruning_fails`.
3. `GET /api/history` and `GET /api/history/view` (done): `history_lists_the_revisions_newest_first` (through a link too), `history_of_a_file_never_saved_is_empty`, `listing_creates_no_history_folder` (both modes), `history_view_returns_the_revision_text`, `an_id_names_a_revision_of_this_file_only` (`/` in the `id`, a missing one, no history folder), `history_view_refuses_a_revision_that_is_not_utf8`; rows in the routes matrix.
4. `POST /api/history/restore` (done): `restore_writes_the_revision_over_the_file`, `restore_keeps_the_current_content_as_a_revision` (a second restore undoes the first), `restore_of_a_deleted_file_is_refused`; a row in the routes matrix. The write is a save, so the save's tests cover the rest.
5. Diff mode (done): the list, the merge view, `h`, `r`, the Revisions button in the view and in the editor, Esc. `revisions.ts`: `dayOf says today, yesterday, or neither, across midnight`, `sizeLabel gives bytes, then KB and MB with one decimal`, `lineCounts counts a changed line once as added and once as removed`. The list refreshes after a save and after a change on disk. The DOM wiring goes to the manual checklist.
6. Restore from the panel (done): the Restore button restores the revision on screen. The restore runs in the editor's queue, with the saves and disk checks. The editor then takes the text in one undo step, as Reload does, and the list refreshes. A revision's time is when mdame saved over its text: each row's tooltip says so. No unit test: all of it is wiring; the manual checklist covers it.
7. Manual checklist, `cargo mutants`, review loop.

- `cargo mutants` over the milestone 7 diff, on 28 October 2026: 63 mutants, 5 missed. Tests now catch 4 of them. A history that cannot be read gives an error, not an empty list. A prune reports a snapshot that it cannot delete. The 5th needs a race, and is excluded with its reason.

- Review loop over milestone 7: 6 rounds and a simplify pass, converged on 28 October 2026. Fixes in their own commits:
  - A revision opens only if it is a regular file, not a link or a FIFO, and is read up to 8 MB.
  - Only regular files count as revisions. Their type comes from a stat, since some file systems give none in a listing. A snapshot that another mdame prunes during a listing is skipped.
  - A save always keeps the snapshot that it made, unless `snapshots_per_file` is 0.
  - mdame refuses a link at `.mdame` or `.mdame/history`. Through such a link, pruning could delete notes of the workspace.
  - In state mode, a restore makes the state folder private before its snapshot, as a save does.
  - An `id` with a NUL byte gives 404.
  - Page: a revision that failed to load can be chosen again, and so can the one on screen. A refresh loads the chosen revision again when it is not on screen.
  - Follow-ups and deferred nits are under Open points.
- `cargo mutants` over the milestone 7 diff after the review, on 28 October 2026: 64 mutants, 3 missed and 1 timeout. A test now catches the missed one in `open`. The FIFO test checks its link case first, so a mutant fails it rather than hanging it. The 2 others, in `list`, need a race, and are excluded with their reason.
- After the manual checklist, on 29 October 2026: the counts of the chosen revision show the added lines in green and the removed lines in red. The colour is `--success`, the name that milestone 8 decided, added to the provisional theme values.

### Manual checklist

Run by hand on 29 October 2026: all 13 checks passed. These checks cover what no unit test covers: the DOM wiring of diff mode and Restore, and the warning in the terminal. Run mdame on a test folder, in Chrome and Firefox. First, save a markdown file three times from the editor, with a small change each time.

Diff mode:

1. In the view of that file, `h`, `r` and the Revisions button each open the editor in diff mode against the newest revision. In the editor, the Revisions button opens and closes the panel. While the focus is in the text, `h` and `r` type a letter.
2. Each row shows a time ("Today 14:05", "Yesterday 09:12", or a date) and a size. Its tooltip says when mdame saved over that text. Only the chosen row shows its added and removed lines, and they change as you type.
3. Click an older row: the inline diff follows it, and the Restore button names its time.
4. While the panel is open, the status bar has no preview toggle. Esc closes the panel, the editor stays, and the preview comes back if it was on. A second Esc closes the editor.
5. With the system in dark mode, the added and deleted lines of the diff are readable.
6. On an image or a hidden file, the status bar has no Revisions button, and `h` does nothing. A file that mdame never saved says "No revisions yet", and Restore is off.

Restore:

7. Restore an older revision: the editor and the file on disk get its text, and the list gains a revision, the text from before. Ctrl+Z brings back that text, unsaved edits too.
8. Restore the newest revision: the first restore is undone on disk.

The list:

9. Save the file in a second tab: the list of the first tab gains the revision.
10. In the file's folder under `.mdame/history/`, run `printf '\xff' > 999999999999.md`, a revision that is not UTF-8. Click its row: the panel shows "not a UTF-8 text file". Click the revision on screen: it is chosen again, and Restore works.
11. Stop mdame, then click another row: the panel says to try again once mdame is back. Start mdame again: that revision loads by itself.
12. Add a revision named `99999999999999.md`: it shows last in the list, dated in the year 5138, and diff mode opens against the real newest.

State mode:

13. With `history = "state"` in `config.toml`, open a folder `my notes`, quit, then open a folder `my-notes` beside it: the terminal prints a warning that names both folders.

## Milestone 8: themes and polish

Decided on 28 October 2026:

- The theme choice lives in `localStorage`, per browser. The `theme` field leaves `Config`: an old `config.toml` that sets it stops mdame at start, as any unknown key does.
- A theme sets `color-scheme: light` or `dark`. mdame loads the built-in theme of that scheme first, then the theme over it, so a user theme may set only the variables that it changes. `color-scheme` also picks Mermaid's theme, and `--mermaid-theme` goes.
- The diff's added and removed lines mix `--success` and `--danger` into the background: themes set no diff colours. Shadows and backdrops stay translucent black, outside the contract.
- A theme button in the status bar opens a menu: System, Light, Dark, then the user themes.
- IBM Plex Sans and Mono are bundled as woff2 (OFL).
- CI runs on GitHub Actions. The licence is MIT.

Decided on 29 October 2026, after a market study (kept outside the repo, in `~/dev/claude/mdame-market-2026-10-28/`): v1 becomes the version for a Show HN.

- Toasts and the mono toggle leave milestone 8 for Later.
- Milestone 9, agent workflow: agent folders in the tree (view-only), handoff to the running instance, what changed, full-text search, copy as quote, clickable task lists, content width and font size, shortcut help, an agent snippet and skill.
- Milestone 10, release: macOS editing and a macOS CI runner, release binaries through cargo-dist, release 0.1.0 of the crate, the README with a demo. Then the Show HN.
- The small Later items become milestone 11.

Decided on 29 October 2026, after a comparison with mo: mdame does one job, and does it completely, with as little code as it can.

- The workspace picker goes, with the recents and workspace switching. mdame starts from a terminal, where `mdame` with no path opens the current folder.
- The choice of history location goes, with the first-start dialog. Revisions live in `<workspace>/.mdame/history/`. mdame never writes `config.toml`.
- Proposed, to settle before milestone 9: a smaller milestone 9, and a milestone 10 that measures the footprint against VS Code. See Open decisions in `docs/SPEC.md`.

Rules, as test names, by commit. Done when: a user theme dropped into `~/.config/mdame/themes/` appears in the theme picker without a restart.

1. CI on GitHub Actions (done): on each push and pull request, a Linux runner checks the format, then runs `lint`, `test` and `check-dist`. First, because the repository is public now: CI checks each push from here on. No test: done when a push of `m8-themes` gets a green run.
2. No picker (done): `mdame` with no path opens the current folder. `picker.ts`, `GET /api/complete`, `GET /api/recents`, `POST /api/workspace`, `recents.toml`, `home` in `/api/state` and the `workspace` event go, with the page's code for a tab on the picker and the refusal of a hidden folder. `AppState` holds the workspace with no lock and no `Option`, so the 409 "no workspace is open" goes. The tests of the removed code go, and so do their rows in the routes matrix. The README's usage follows. No new test: the path defaults to `.`.
   - The warning about shared histories goes here too: it compared the workspace with the recents.
   - mdame opens the workspace before it builds `AppState`. Tests that read no file get an empty workspace in `target/tmp/empty`.
3. No history choice (done): revisions live in `<workspace>/.mdame/history/`. The `history` field of `Config` goes: an old `config.toml` that sets it stops mdame at start, as any unknown key does. `state` mode, `encode_path`, the first-start dialog, `needs_setup`, `PUT /api/settings` and `config::save` go. Snapshots kept in `state` mode stay in `~/.local/state/mdame/`, and mdame no longer reads them. The tests of the removed code go.
   - `AppState` holds the config with no lock, and no longer holds its path or the state folder. `config::load` reads a `Config` only.
4. `--no-open` (done): mdame prints the URL and opens no browser. `no_open_opens_no_browser`, next to the tests of `has_display`, which becomes `opens_browser`. It closes the open point on `--no-open`.
5. Built-in themes (done): `web/themes/light.css` and `dark.css` hold the Primer value of each contract variable, and `base.css` keeps no colour. The diff mixes `--success` and `--danger` into the background. Mermaid's theme follows `color-scheme`, and `--mermaid-theme` goes. `GET /themes/{name}.css`: `a_builtin_theme_is_css`, `an_unknown_theme_is_404`, `a_theme_name_is_one_segment`; a row in the routes matrix. Until commit 6, the page follows the system.
   - Primer variables: `--bg-raised` is `overlay-bgColor`, `--bg-sunken` is `bgColor-inset`, `--code-bg` is `bgColor-muted`, and `--selection` is `selection-bgColor`. A comment in each theme file names the Primer variable of each value.
   - `mise run web` copies the two files into `web/dist/themes/`, which the binary embeds. Two `<link>`s with a `media` query pick the built-in of the system's scheme.
   - The diff's colours are in the editor's CodeMirror theme: a theme there overrides the merge view's own colours.
6. Theme choice (done): `theme` leaves `Config` (`a_config_that_sets_theme_stops_mdame`). The theme button opens its menu: System, Light, Dark. The choice goes in `localStorage`, and the built-in of the theme's scheme loads first. `theme.ts`: `system follows prefers-color-scheme`, `a stored choice wins`, `an unknown stored theme falls back to system`.
   - The two `<link>`s of commit 5 stay, with an `id`: under System, their media queries follow the system with no script. A stored choice sets their `media` to `all` and `not all`.
   - The menu is a popover above the button, built when it opens. Mermaid takes the theme at each render, so a new choice shows in the next diagrams drawn.
7. User themes (done): each `~/.config/mdame/themes/<name>.css` shows in the menu after the built-ins, and the list is read again each time the menu opens. A user file with a built-in's name overrides it. `state_lists_user_themes_after_the_builtins`, `a_user_theme_overrides_a_builtin`, `a_new_user_theme_shows_without_a_restart`, `a_link_in_the_folder_is_a_theme`, `a_theme_outside_the_folder_is_refused` (`..`).
   - Decided on 2 November 2026: a link in the folder is a theme, wherever it points, since dotfile managers make such links. The plan refused a link that leaves the folder.
   - `/api/state` lists the themes, and the menu asks for it each time it opens. The page loads a stored user theme without the list: if the theme is gone, its link fails and the page shows the system's theme.
   - A user file named like a built-in replaces it whole, so it must set every variable. The README of commit 9 says so.
8. IBM Plex Sans and Mono, bundled as woff2 (done). The credit goes in the README.
   - From Fontsource 5.3.0: Plex Sans as a variable font, so one file per script covers every weight, and Plex Mono at 400 and 400 italic. Bold code is drawn by the browser. Every script that Plex has is bundled, and the browser loads only those that a page uses.
   - Bun 1.4.3 inlines every font that CSS names, as a `data:` URL that the CSP refuses. The fonts are `--external` to the bundle, and `mise run web` copies their woff2 files to `web/dist/assets/files/`. `every_woff2_font_of_the_css_is_served` checks that none is missing. Plex Mono's CSS also names woff files, which no browser that reads woff2 asks for: they are not copied.
   - The OFL texts go in `web/dist/THIRD-PARTY-LICENSES.txt`, with the other npm packages, and not in `LICENSE`, which holds the notices of code copied into the sources.
   - `--font-content` and `--content-width` of the contract now apply to rendered files, with the values of before.
9. `web/themes/README.md` (done): the contract, with a commented template. The README gains a themes section and the Primer credit.
   - The template is the documentation: each variable has the value of the dark built-in and a comment that says where it shows. No separate table.
10. Theme pass (done): each screen in light and dark (view, editor, revisions, dialogs, status bar, theme menu), with contrast checks.
   - A script measured each text and background pair that the screens use, translucent colours blended first. Two failed: accent text on the current file (3.7:1 light, 2.5:1 dark), and Primer's white on the dark accent (3.1:1). Every other pair passes 4.5:1, the diff and each code colour included.
   - The current file keeps `--selection` behind text in `--fg`. Hover no longer uses `--selection`, so it stays apart from the current file: `--hover` in `base.css` mixes `--fg` into the background, as the active line does. Themes do not set it.
   - `--accent-fg` colours the text of accent buttons; dark sets it to `bgColor-inset` (6.6:1). `--warning` colours warning alerts; caution alerts keep `--danger`.
   - The content width is the spec's 60ch.
   - In dark, the dialog's secondary button had the dialog's own colour: it has a border now.
11. Manual checklist, `cargo mutants`, review loop.

- `cargo mutants` over the milestone 8 diff, on 2 November 2026: 62 mutants, 4 missed. A test now catches 2 of them: a user theme that cannot be read gives an error, not a 404. The 2 others are excluded with their reason. The first changes only the line that `run` logs when no browser opens, so the manual checklist must check that `--no-open` logs no "no display" line. The second needs a theme deleted between its check and its read: a race.
- Review loop over milestone 8: a simplify pass and 2 rounds, converged on 2 November 2026. Fixes in their own commits:
  - The editor's gutter shows the active line in Dark, which gives `--bg-raised` and `--bg-sunken` one colour.
  - An unreadable theme gets 403, as an unreadable file does. The theme menu starts from the themes of the first `/api/state`.
  - `history::root` and `open_root` take the workspace folder only. What the picker and the history choice left behind goes.
  - The theme template gives `--content-width` the 60ch of `base.css`.
  - With the theme menu open, Esc closes the menu, not the editor.
  - The editor's panels, buttons, search fields and selection matches take the theme's colours. In Dark, the notice of a change on disk measured 2.7:1.
  - `run` decides `--no-open` once, and `has_display` checks only the display again, as before commit 4. `no_open_opens_no_browser` and the mutants exclusion of the second check go: manual check 16 covers the flag.
  - Follow-ups and deferred nits are under Open points.
- `cargo mutants` over the milestone 8 diff after the review, on 2 November 2026: 60 mutants, none missed.
- A check for over-engineering over the whole code, on 3 November 2026. Fixes in their own commits:
  - Four leftovers of the picker and state mode go: the `ConfigError` enum, the `Arc` around the workspace, the `history` parameter of the revision functions, and the lock that set the open codes after `AppState` was built.
  - The page loses a helper, a check and four CSS rules that changed nothing.
  - Under reduced motion, the sidebar overlay no longer slides: the rule that turned the transition off lost to more specific selectors.
  - Kept: the helpers with one caller whose names say what they do, `errorLine`, which an open point wants to reuse, and the `fileIcon` fallback for a family that Rust may add.

- After the manual checklist, on 3 November 2026: when the menu finds that the chosen theme was deleted, it clears the choice, so the page shows the system's theme at once. Check 1 failed at first in Firefox: the tab still ran the page from before the fix, since a restart on the same folder does not reload it.

### Manual checklist

Run by hand on 3 November 2026: all 17 checks passed. These checks cover what no unit test covers: the theme menu, how each screen looks in each theme, the fonts under the CSP, and the start of mdame. Run mdame on a test folder, in Chrome and Firefox. The folder holds a markdown file with a Mermaid diagram, a code block, a table, and the five alerts: note, tip, important, warning and caution.

Theme menu:

1. The palette button at the right of the status bar opens a menu above it: System, Light, Dark. A check marks the current choice. Esc, a click outside the menu, and a second click on the button each close it. In the editor and in diff mode, Esc closes the menu, and the editor stays.
2. With the system in light mode, choose Dark: the page turns dark with no reload. After a reload, it is dark from the first frame, with no light flash. Choose System: the page turns light. Switch the system to dark mode: the page follows with no reload.
3. After a choice, the next diagram that mdame draws follows the theme: reload the page, or change the file.
4. Choose Dark in Chrome: a second Chrome tab shows Dark after a reload, and Firefox keeps its own choice.

User themes:

5. With the system in dark mode and the menu closed, write `~/.config/mdame/themes/pink.css` with `:root { color-scheme: light; --accent: deeppink; }`. Open the menu: "pink" shows after Dark, with no restart. Choose it: the accent is pink, and every other colour is Light's.
6. With pink chosen, delete `pink.css`, then open the menu: it marks System, and the page shows the system's theme at once.
7. Copy the template of `web/themes/README.md` into `~/.config/mdame/themes/mine.css`, and choose it: the page looks like Dark.

Fonts:

8. Text is IBM Plex Sans, and code is IBM Plex Mono. DevTools loads their woff2 files from `/assets/files/`, and the console shows no CSP error.
9. A page in English loads only the Latin files. Add a paragraph in Greek: the page loads the Greek file too.

Each screen, in Light and then in Dark:

10. These are readable: the view, the editor and the completion list that `<d` opens, the notice of a change on disk, the search that Ctrl+F opens and the matches of a selected word, diff mode with its panel, the new-file dialog, the dialog before losing edits, the status bar, the theme menu, and the sidebar overlay below 900 px.
11. The current file in the sidebar is readable, and a hovered row looks different from it. The text of an accent button is readable, and the secondary button of a dialog has a border. In the editor, the gutter shows the active line.
12. The five alerts, the table and the colours of the code block are readable. A warning alert has the warning colour, and a caution alert has the danger colour.

Start:

13. In a folder, run `mdame` with no path: it opens that folder.
14. Put `theme = "dark"` in `~/.config/mdame/config.toml`: mdame stops at start, with a message that names the file and the key. Do the same with `history = "state"`.
15. With no `~/.config/mdame/config.toml`, start and stop mdame: it writes none.
16. `mdame --no-open` prints the URL, opens no browser, and logs no "no display" line.

Motion:

17. With reduced motion on in the system, and the window below 900 px, the sidebar overlay opens and closes with no slide.

## Milestone 9: agent workflow

Decided on 3 November 2026, before the milestone started. `docs/SPEC.md` holds the design: Feature scope, the routes, and the design decisions of the front end.

- Markdown in hidden folders shows in the tree and opens in the editor, except under `.git` and `.mdame`. Every other type in hidden folders stays out. This replaces the view-only agent folders of 29 October.
- The handoff goes to Later, with its two designs: a lock file, or a check of the ports. The list of changes in the status bar replaces it: when an agent writes a file, the file is one click away.
- What changed: change bars, as in a git gutter, against the version that you last saw in the tab. Diff mode gets a "Last seen" entry, with Restore.
- Full-text search: a panel, opened with `s`, with the files on the left and the matching lines on the right. It matches like `rg -S`, not like a fuzzy finder: a fuzzy match on prose matches nearly every line.
- The content width: Default, Wide and Full, in the palette menu, which becomes View options.
- New: an outline of the headings, and spellcheck in the editor, each with a toggle in View options.
- Two private mockups helped to decide the layout: [content width](https://claude.ai/artifact/TtEVW1C8Pivas7aywDy8PW) and [outline](https://claude.ai/artifact/TLm7r823mEPjwZBJ1JmYcv).
- The shortcut help gets a footer line with the version and links. It replaces the About dialog of milestone 11.
- Dropped: the agent snippet and skill, the font size presets and clickable task lists. File operations, the right-click menu and tabs, which waited after v1, are dropped too. Copy as quote goes to Later as a maybe, and wide blocks go to Later.
- Milestone 10 gains the memory measurement against VS Code, the watcher that skips gitignored folders, the open points of milestone 8, and a README that leads with VS Code.

Rules, as test names, by commit. Each commit also updates the README and the spec where they describe what it changes. Done when: Claude Code, with `plansDirectory` set to `.claude/plans`, writes a plan. The plan shows in the tree and in the list of changes, and one click opens it. When the agent rewrites it, the changed blocks get bars and the outline gets dots. In diff mode, "Last seen" shows what changed and restores it.

1. Markdown in hidden folders, in the tree (done): the walker reads hidden entries, and never enters `.git` or `.mdame`. A path with a hidden part shows only if it is markdown. `.gitignore` applies as before. The watcher already sends events for these files. `markdown_in_a_hidden_folder_is_listed`, `a_hidden_markdown_file_is_listed`, `other_types_in_a_hidden_folder_stay_out`, `git_and_mdame_are_never_listed` (it replaces `hidden_and_mdame_entries_are_left_out`), `gitignore_applies_in_hidden_folders`.
   - A `.git` or `.mdame` folder stays out at any depth, so the `.git` of a nested repository does too. `is_git_or_mdame` in `workspace.rs` holds the rule, for the editor of commit 2.
2. Markdown in hidden folders, in the editor (done): `editable_name` accepts markdown with a hidden part, except under `.git` and `.mdame`. The real path of the open file passes the same rule. Create and the revisions follow. `hidden_markdown_is_offered_to_the_editor` (it replaces `hidden_files_are_not_offered_to_the_editor`), `create_makes_markdown_in_a_hidden_folder`, `a_hidden_file_keeps_its_revisions`. The refusal tests of source, save and create keep `.git/x.md`, `.mdame/…` and `.claude/settings.json`. Their link case `.a.md -> a.md` is now allowed, so it becomes a name under `.git/`.
   - Each refusal has its own message: "mdame does not edit files in .git or .mdame", or "a hidden file, or a file in a hidden folder, must be markdown". `create_refuses_a_type_that_the_editor_cannot_open` checks both.
3. The source in `/api/file` (done): `source` holds the text that was rendered, and is `null` for an image and over 1 MB. `file_returns_the_source_that_it_rendered`, `an_image_and_a_large_file_have_no_source`.
   - A file that is not UTF-8 gets the lossy text that was rendered, with U+FFFD, so the bars compare the text on screen.
4. Change bars (done): a pure module finds the marks from the version last seen, the current source and the blocks' `data-sourcepos`. The page keeps the version last seen of each file in memory. `an added paragraph is marked added`, `a changed list item marks the item, not the list`, `removed text marks the place where it was`, `an undone change loses its bar`, `a file shown for the first time has no bars`, `leaving a file makes the version on screen the one last seen`.
   - `changes.ts` is the pure module, with `a renamed file keeps the version last seen` too. `bars.ts` draws the bars in a layer of the article, and a `ResizeObserver` on the article moves them when the text wraps again or an image loads. The layer leaves the article before each morph, so that idiomorph does not reuse it as a block.
   - The line diff gives each distinct line one character, so that `diff` compares whole lines. Its timeout is 100 ms: an exact diff of 10,000 scattered changes took 15 s.
   - A drawn Mermaid diagram keeps the `data-sourcepos` of its code block, so it can get a bar. The editor's scroll sync now uses it as an anchor too.
   - Checked in Chrome on 4 November 2026, light and dark, on a sample plan in `.claude/plans/`: a changed paragraph, an added table row, a changed nested item, an added paragraph, a changed Mermaid diagram, and a removed section. All bars sit in one column. On the next change, only the new bar glows, and an undone change loses its bar. A narrower column moves the bars with the text.
5. "Last seen" in diff mode (done): the first entry of the revision list when the file differs from the version last seen. Its Restore saves that text through `PUT /api/file` with `If-Match`. `last seen comes first when the file changed`, `no last seen entry when the file is unchanged`, `restoring last seen saves its text`.
   - The editor gives the revisions panel two callbacks: the text on disk as the editor holds it, and the version last seen, from `view.ts`. The entry has no time, and no request loads it. `restoreRequest` picks `PUT /api/file` for "Last seen" and `POST /api/history/restore` for a revision.
   - Checked in Chrome on 5 November 2026: after an agent's rewrite, `h` opens diff mode on "Last seen", with the rewrite as a diff. "Restore Last seen" writes the first version back, the agent's text becomes the one revision, and the view shows no bars.
   - The rebuild renamed most chunks of `web/dist`, as earlier editor commits did. The content of some shared chunks changed, not only the hashed names that they import; the cause is in bun's bundler, and was not looked into further.
6. The list of changes (done): a pure module keeps the list, and the status bar shows it, with a menu when it holds several files. `a created or changed markdown file is listed`, `other types are not listed`, `the file on screen is not listed`, `a second change moves the file to the top`, `opening a file removes it`, `a rename keeps the entry under the new name`, `a removed file leaves the list`, `resync adds nothing`, `clear empties the list`.
   - `changelist.ts` holds the `ChangeList` class and the status bar's item, with `a file saved by renaming a new file over it is listed` too: the watcher reports such a save as a rename.
   - The item stays in the page while its menu is open, so a new change updates the open menu and does not close it.
   - Open point for milestone 10: the watcher reports gitignored files too, so the list can show a markdown file that the tree hides. The watcher that skips gitignored folders fixes most of it.
7. `GET /api/search` (done), in a new `search.rs`, with a row in the routes matrix. `a_phrase_matches_in_any_case`, `an_uppercase_letter_makes_the_case_count`, `search_reads_what_the_tree_shows` (gitignored files out, hidden markdown in, `.git` out), `images_and_files_over_1_mb_are_skipped`, `a_file_that_is_not_utf8_is_skipped`, `newest_files_come_first`, `results_stop_at_50_files_and_20_matches_per_file`, `context_lines_are_merged_where_they_overlap`, `an_empty_query_is_400`.
   - The search walks the tree with `tree::build`, so it reads what the tree shows. `document::text` reads each file, with the 1 MB limit and the UTF-8 check. The tests of the matching are unit tests in `search.rs`; `tests/search.rs` checks the route's answer and the 400.
   - `rg -S`: an uppercase letter anywhere in the phrase makes the case count. Without one, both sides go through `to_lowercase`, line by line.
   - After the 20th match, the file's scan stops, and its 2 lines of context still print, as `rg -m20 -C2` does. `more` is true only when a 51st file matches.
8. The search panel (done): `s` and a button beside the filter open it. A new keystroke aborts the request in flight. `the match is highlighted whatever its case` (bold in the plan; changed on 5 November 2026), `the preview breaks where the line numbers jump`, `a line maps to the block that holds it`.
   - `search.ts` holds the panel and its pure functions. The highlight uses a regex with the `i` flag only when the phrase has no uppercase letter, as the server does. The request goes through `request()` with an `AbortController`.
   - A line opens as `#L<line>`: `scrollToHash` in `view.ts` already runs on each show, after the diagrams and on a move inside the file, so the line needed no other hook. A line in no block, such as a blank line, scrolls to the block that ends nearest above it.
   - `blocksOf` in `bars.ts` gives the blocks of an article to the bars and to `#L<line>`.
   - Checked in Chrome on 5 November 2026: `s` opens the panel; `retry` lists two files with their counts and marks "Retry" and "RETRY"; ↓ chooses the next file, whose lines break with a dashed line where the numbers jump; a click on line 27 opens `plan.md#L27` with its code block in the middle of the pane.
9. The content width (done): the palette menu gains a Width section, and its tooltip says "View options". `a stored width wins`, `default sets no width`, `an unknown stored width falls back to default`.
   - `width.ts` holds the choice. Full sets `--content-width: none`, so the article's `max-width` goes and its 32 px padding stays. The menu gains a "Theme" and a "Width" label, as in the mockup, and its button is named "View options". The README's themes section says so.
10. The outline (done): a pure module lists the headings and places the outline. `only h2 and h3 are listed`, `fewer than 3 headings give no outline`, `a section with a change bar gets a dot`, `the outline fits beside a centred column`, `without room the column moves left`, `with full the column narrows`, `when moving is not enough the outline hides`. Its toggle in View options.
   - `outline.ts` holds the outline, with `entries` and `place` as its pure functions. `drawBars` now returns its marks and blocks, for the dots. The view shows the outline at once, then again with the dots once the bars are drawn.
   - `scrollToHash` calls `scrolledTo` with the heading that it scrolled to. The outline keeps that heading highlighted while the pane's `scrollTop` stays the same. Kamal found the case: in a tall window, a click on "Backoff" in the sample plan scrolled to the end of the file, and "Open questions" got the highlight.
   - The outline sits in a wrapper of no height, sticky at the top of the pane, before the article. The mouse wheel over the outline therefore scrolls the pane, and a morph of the article leaves the outline alone.
   - Two variables on the pane, `--outline-left` and `--outline-right`, set the column's margins. A rule applies them only to an article that follows the wrapper, so a page without an outline never gets them.
   - A `ResizeObserver` on the pane and on the article places the outline again: the pane changes with the window and the sidebar, the article with the width choice and the fonts. It places it in the next frame, as a move of the column inside the callback would resize the article again.
   - Checked in Chrome on 5 November 2026, light and dark, on a sample plan, with a pane of 1017 px. Default moves the column 18 px left, Wide 108 px, and Full narrows it to 793 px. With no sidebar, the column stays centred. With a sidebar of 480 px, the outline hides. With Full, it shows in a pane of 797 px and hides in one of 677 px. A click on "Backoff" opens `#backoff` and highlights it; the end of the file highlights the last heading. After a rewrite, the 3 changed sections get dots, and the column stays in place. The toggle, the editor and a not-found page leave no outline and no moved column behind. The console stays empty. On 6 November, in a pane 1200 px tall, a click on "Backoff" scrolls to the end of the file, and "Backoff" stays highlighted until the pane scrolls.
11. Spellcheck (done): the editor's `spellcheck` attribute sits in a CodeMirror compartment, so its toggle in View options applies with no reload. `spellcheck follows the stored choice`.
   - `spellcheck.ts` holds the choice, the compartment and the extension that the editor adds. A view plugin in the extension keeps the set of open editors, so the menu reaches them without importing `editor.ts`. That import would make a cycle: `editor.ts` imports `view.ts`, which reaches `theme.ts` through `diagrams.ts`.
   - Checked in Chrome on 6 November 2026, through the `spellcheck` attribute of the editor's text: it is on by default. The menu item turns it off and on at once, in the editor and in diff mode, and a reload keeps the choice. The console stays empty.
12. Shortcut help (done): one list of the keys, and `?` opens the dialog, with the footer line. `every key of bindKeys and of the editor keymap is in the help` (`every key that the page binds is in the help` in the plan), `macos shows ⌘ and the others ctrl`.
   - `shortcuts.ts` holds the list, `keyLabel` and the dialog. `keys.ts` exports `PAGE_KEYS`, the type of the map of `bindKeys`, so a key that `main.ts` binds and the list misses fails the test. The editor's keymap moved to `format.ts` as `formatKeys`, so the test reads it too. The test name changed: the keys of the filter, of the search panel, Esc and Cmd/Ctrl+S have their own listeners, and no test reads them.
   - A keyboard button in the status bar, before View options, opens the help too: its tooltip teaches `?`, and the footer's version and links need no key.
   - `bindKeys` now ignores the keys while a dialog is open. Without it, `e` in the help opened the editor behind the dialog.
   - `web/dist/THIRD-PARTY-LICENSES.txt` moved to `web/dist/assets/`, so that the footer's "Licences" link opens the copy that mdame serves. The server now sends `.txt` as `text/plain`, so the browser shows the file instead of downloading it: `the_licences_show_as_text` in `tests/assets.rs`.
   - Checked in Chrome on 6 November 2026: `?` opens the help, with the focus on Close, and the actions of the three groups line up. A second `?` opens no second dialog, and `e` does not open the editor behind it. Closing the dialog removes it. The footer reads "mdame 0.0.1 · Repository · Licences". The console stays empty.
13. Review loop (done), `cargo mutants` (done), manual checklist (done).
   - For the "done when" check: this repository's `.git/info/exclude` lists `/.claude/`, and ignore rules apply in hidden folders too, so its `.claude/plans` stays out of the tree. Run the check in another workspace.
   - Review loop, done on 6 November 2026: a simplify pass, then 11 rounds of a code reviewer and a security reviewer, until a round found no blocker and no should-fix. Decided on the way:
     - The search panel searches 150 ms after typing stops. The server cannot stop a search, so one search per keystroke would pile up.
     - `/api/search` gives each file a `more` flag, so a file with exactly 20 matches no longer shows `20+`.
     - `.git` and `.mdame` are refused in any letter case, since some file systems ignore case.
     - Leaving a file from its editor counts as leaving it with the text that the editor held. Esc back to the view of the same file does not leave it.
     - Markdown in `.github/workflows/` is editable, so an agentic workflow there joins `CLAUDE.md` and the skills in the accepted risks of `docs/SPEC.md`. The other choice: refuse edits under `.github/workflows/`.
     - Text replaced by blank lines gets a "removed" mark. Blank lines between the items of a loose list, or a lone `>` in a quote, mark no container. Text changed in no block, such as front matter, gets no mark.
   - `cargo mutants` on the diff of the milestone, 6 November 2026: 50 mutants, 40 caught, 10 unviable, none missed.

- After the manual checklist, on 7 November 2026: a long name in the list of changes ends in "…", and its `+N` count stays visible. A long menu of the status bar no longer goes 6 px past the top of the window: its `max-height` now holds its padding and border. In the help, the group of the letter keys is named "Outside the editor", not "Anywhere": in the editor, these keys type text. Esc has a row in both groups.

### Manual checklist

Run on 7 November 2026: all 18 checks passed. Claude ran them in Chrome through agent-browser, except checks 1 and 15. Kamal ran them all in Firefox. Checks 8 and 9 failed at first; after the fixes above, they passed in both browsers. Check 15 used ibus with Anthy, in Firefox and in Chromium. These checks cover what no unit test covers: the bars, menus and panels on screen, and the agent workflow from end to end. Run mdame on a test folder with `cargo run -- -p 4996 <folder>`, in Chrome and Firefox, and reload each open tab after a rebuild. The folder holds:

- `plan.md`, with front matter, 4 h2 headings, a loose list, a quote and a Mermaid diagram;
- `.claude/plans/a.md`, `.claude/settings.json` and `.git/notes.md`;
- `crlf.md`, with CRLF line breaks;
- `twenty.md` and `more.md`, with 20 and 21 lines that hold "retry".

Agent workflow:

1. In another workspace, set `plansDirectory` to `.claude/plans` in the settings of Claude Code, and ask it for a plan. The plan shows in the tree and in the list of changes, and one click opens it. Ask for a change: the changed blocks get bars, and the outline gets dots. `h` opens diff mode on "Last seen", which shows the change. Its Restore brings back the plan that you saw.

Hidden folders:

2. The tree shows `.claude/plans/a.md`, but not `.claude/settings.json` and not `.git`. `e` opens `a.md` in the editor, and Save writes it.

Change bars and "Last seen":

3. Change `plan.md` on disk while it is on screen: the changed blocks get bars at their left, in one column, and only the new bar glows. Make the window narrower: the bars follow their blocks.
4. In `plan.md`, add an item to the loose list: only the new item gets a bar. Change the front matter: no bar. Replace the paragraph under "Goal" by a blank line: a red mark shows where it was.
5. Open `plan.md`, go to `/` with Back, change `plan.md` on disk, then open it again: the bars show only that change. Do the same through the editor of `a.md`.
6. Open `plan.md` and press `e`. Change the file on disk: the editor reloads it. Click `a.md`, then `plan.md`: no bar for the change that the editor showed. Do the same with `crlf.md`: no bar at all.
7. In the editor of `plan.md`, type a word, then change the file on disk: the notice shows. Click Reload, then Revisions: "Last seen" is the first entry.

List of changes:

8. Write three markdown files on disk: the status bar shows the newest name and `+2`. A click opens a menu above it, newest first, with Clear. Write 40 more: the menu scrolls, and its top stays in the window.
9. Write `2026-11-06-implementation-plan-for-the-search.md`: its name ends in "…" inside its button.
10. Open the menu and move the focus to an item with Tab. Write a `.json` file, then the newest markdown file again: the menu stays as it is, with the focus on the same item.
11. With `plan.md` on screen, run `mv plan.md plan2.md` in a terminal: the view follows, and the list does not show `plan2.md`.

Search:

12. `s` opens the panel. Type `retry` fast: DevTools shows one request, about 150 ms after the last key. `twenty.md` shows 20, and `more.md` shows `20+`.
13. One Esc closes the panel, in Chrome too.
14. Click a file in the list, then press ↓ and Enter: the next file is chosen, and Enter opens it at its first match.
15. With an input method, such as Japanese, type in the field: Enter converts the text and opens no file, and Esc cancels the composition and keeps the panel open.

View options:

16. With the outline on and a pane of about 900 px, choose Full: the outline shows, and the column narrows. Choose Wide: with no resize, the column is centred again, and the outline hides if it does not fit.
17. Each choice of Theme, Width and Show applies at once, and stays after a reload. Spellcheck underlines a misspelt word in the editor, and its toggle turns it off.

Help:

18. `?` opens the help. Its footer's Licences link shows the licences as text in the browser.

## Milestone 10: release

Decided on 7 November 2026, before the milestone started. `docs/SPEC.md` holds the scope: milestone 10 in the build order, and Distribution.

- No npm wrapper. The install script, Homebrew and `cargo install` cover Linux and macOS, and npm would need its own account and token.
- The Linux binaries are static, built with musl, for x86_64 and aarch64. One file runs on any distribution, since mdame has no C dependency. macOS gets x86_64 and aarch64 binaries.
- The watcher skips gitignored folders. On Linux, inotify costs one watch per folder, so mdame watches only the folders that the tree shows. On macOS, FSEvents watches the whole root at one cost, so mdame drops the events under ignored folders.
- No Mac is at hand. After the release, a CI job on a macOS runner installs mdame with the script and with Homebrew, starts it, and requests `/api/state`. Editing on macOS gets no check in a browser.
- Decided on 7 November 2026, after the first CI runs on macOS: live updates on macOS are a known issue of 0.1.0, listed in the README. The watcher tests run on Linux only.
- Decided on 8 November 2026, in the review: no install script. In `~/.local/bin`, the script of dist 0.33.1 (and 0.34.0) "migrates" any `~/.local/bin/env` written from dist's template, as uv's installer writes it: it points the user's shell profiles to `~/.config/mdame/env.sh` and deletes uv's file, even with `MDAME_NO_MODIFY_PATH=1`. Homebrew, mise, Cargo and the release archives remain.
- Decided on 8 November 2026, after tests on a Mac: live updates on macOS stay a known issue of 0.1.0. Their fix, the disk check under Open points, comes after 0.1.0.

Rules, as test names, by commit. Each commit also updates the README and the spec where they describe what it changes. Done when: `brew install` gives a working mdame on Linux and macOS. Until the review, the install script was part of the check.

1. Editing on macOS (done). `fd_path` asks the kernel with `F_GETPATH`, through `rustix::fs::getpath`, where Linux reads `/proc/self/fd`. macOS adds no " (deleted)" to the name of a deleted file, so a link count of 0 marks it on both systems. `fd_path_names_the_open_file`, `a_deleted_file_is_reported_deleted`.
   - `is_at` counts a deleted file as gone. During a rename over a file, the file loses its last link a moment before the path leads to the new file. In that moment, `a_file_renamed_over_after_the_open_is_opened_again` failed in 2 runs of 3.
   - `rustix` becomes a direct dependency on macOS only. It is in the lock file already, through cap-std. Kamal approved it on 7 November 2026; this commit adds its line in Libraries.
   - Without a Mac, `cargo clippy --target aarch64-apple-darwin` checks that the macOS code compiles.
2. CI on macOS (done). A second job on a macOS runner runs the same steps. The actions are pinned by commit SHA, and the checkout sets `persist-credentials: false`.
   - The macOS runner may find failures that Linux hides: the temporary folder behind a symlink, or a file system that ignores case. Their fixes come in this commit or right after it.
   - One failing runner does not cancel the other: `fail-fast: false`.
   - cargo-mutants and nextest install on Linux only. They serve only mutation testing, and cargo-mutants has no build for ARM macOS.
   - The first run on macOS: `a_save_succeeds_when_pruning_fails` now runs on Linux only. Its history folder has write permission but no read permission. Without `O_PATH`, cap-std cannot open such a folder, so on macOS the snapshot fails too. `cargo test` now runs every test binary, even after one fails.
   - The second run on macOS: 14 of the 16 tests of `tests/watch.rs` and one test of `tests/ws.rs` fail. They now run on Linux only. The failures are under Open points.
3. The watcher skips gitignored folders (done). `a_change_in_a_gitignored_folder_sends_nothing`, `a_new_folder_is_watched`, `a_file_written_right_after_its_folder_is_created_is_seen`, `a_folder_that_a_gitignore_change_shows_is_watched`, `a_folder_that_a_gitignore_change_hides_sends_nothing`, and `a_renamed_folder_stays_watched`.
   - The watcher walks the workspace with the walker of the tree, `tree::walker`. It walks again after each batch with a creation, a removal or a rename, or with a write to a `.gitignore` or `.ignore` file.
   - On macOS, the event filter drops the events under ignored folders. Its tests run on Linux only, as the other watcher tests do. A unit test, `a_path_in_a_folder_that_the_tree_hides_is_skipped`, checks the filter on both systems.
   - A folder created or moved in sends `created` for its entries too: they may have been written before its watch. `populated_folder_moved_in_is_created` now expects the file in the folder.
   - inotify reports the move of a watched folder from the folder itself too, as a removal, a moment after the rename: maybe in the next batch. The watcher drops a removal of a path renamed less than a second ago. The first version looked only in the same batch: `renames_are_paired` failed in the CI run of the rehearsal's tag.
   - notify-debouncer-full 0.7 takes quadratic time to watch folders one by one: 12 s for 15,000 folders, where notify alone takes 0.46 s. Decided on 7 November 2026: the first walk runs on the watcher's thread, so mdame opens at once, and live updates start later on a large workspace. Tests wait for it with `Watcher::wait_started`. The release candidate 0.8.0-rc.2 fixes it, but needs notify 9.0.0-rc.7.
   - `watch.rs` stays one module: 555 lines, of which 230 are tests. The code that watched around an unreadable folder is gone, since each folder now has its own watch.
   - It closes most of the open point of milestone 9: the list of changes no longer shows the files of gitignored folders.
4. Release binaries with dist (done). `dist init` writes the release workflow and its config: the four targets above, a shell installer and a Homebrew formula. `dist plan` lists the archives, the installer and the formula.
   - The formula goes to a tap repository, `KamalF/homebrew-tap`. Before this commit, Kamal and Claude set up the tap and a token that the release workflow can use. The token, the secret `HOMEBREW_TAP_TOKEN`, can write the contents of the tap only, and has no expiration.
   - dist 0.33.1, from `mise.toml`: 0.34.0 was 5 days old. Its config is in `dist-workspace.toml`. `dist init` kept its default targets beside the four, so the targets were set by hand.
   - Each target builds on a native GitHub runner: `ubuntu-22.04`, `ubuntu-22.04-arm`, `macos-14` and `macos-15-intel`. No crate of mdame compiles C, so musl needs only `musl-tools`.
   - The install script puts mdame in `~/.local/bin`, not in dist's default `~/.cargo/bin`: most users of the script have no Rust.
   - The actions of the release workflow are pinned by commit, through `github-action-commits`. dist writes the checkouts with `persist-credentials: false`, except the one that pushes the formula to the tap.
   - `Cargo.toml` gains `homepage`, for the formula, and the `dist` profile: the release profile with thin LTO.
5. A job after each release, on Linux and on a macOS runner: it installs mdame with the script and with Homebrew, starts it with `--no-open`, and requests `/api/state` with the token. On macOS, this job is the "done when" check. (done)
   - `.github/workflows/check-release.yml`, which dist calls after the release is announced, through `post-announce-jobs`. It takes the tag and the prerelease flag from dist's plan.
   - `.github/check-release.sh` starts the mdame that it is given on an empty folder, with its own config and state folders, and reads the token from the state folder. It passes on a local build; it runs on any binary.
   - dist publishes no formula for a prerelease, so the Homebrew part runs only for a release.
   - Rehearsal, before commit 6: the version `0.1.0-rc.1`, then its tag, which Kamal pushes. The prerelease checks the release workflow.
   - `v0.1.0-rc.1`, 7 November 2026: the Linux and Intel macOS builds passed, but GitHub has retired the `macos-14` image that dist 0.33.1 picks for Apple Silicon, so nothing was published. That build now runs on `macos-15`, through `github-custom-runners`. The CI run of the tag found the flaky echo of a folder's move, above. Then `v0.1.0-rc.2`.
   - `v0.1.0-rc.2`, 7 November 2026: the four builds passed, and the prerelease is on GitHub. The check job was skipped. GitHub skips a job when a job that it needs, even through another, was skipped, unless its condition says `always()`. The check job needs `announce`, which needs the Homebrew job, skipped for a prerelease, and dist writes the check job with no condition. On a release, the Homebrew job runs, and so does the check job.
   - Checked by hand on Linux x86_64 instead: the install script of `v0.1.0-rc.2`, with `MDAME_INSTALL_DIR` in a temporary folder, then `.github/check-release.sh` on it. It passes. The binary is static, 18 MB with its symbols.
   - Checked by hand on an Intel Mac with macOS 15.7.9, through ssh, on 8 November 2026. The `x86_64-apple-darwin` archive of `v0.1.0-rc.2`, downloaded with curl, matches its SHA-256 and passes `.github/check-release.sh`. On the same Mac, `cargo test` passes at `a714c48`: 204 tests, and 2 ignored, as on the macOS runner of CI.
6. The open points of milestone 8 (done): `web/themes/README.md` says to use only themes that you trust, and `LICENSE` carries the notice of `@primer/primitives`.
   - The notice is the one of `@primer/primitives` 11.10.0, the version that the themes copy: "Copyright (c) 2018 GitHub Inc." and the MIT text. `LICENSE` goes into the crate and into each release archive.
7. Memory, measured by hand: mdame and its tab against VS Code, with the same folder and the same markdown file open, idle and on a large repository. The large repository is `mdn/content`, the MDN documentation in markdown. The numbers go to the README. (done)
   - Measured by Kamal on 7 November 2026, with `~/dev/claude/runbooks/2026-11-07-mdame-memory.md`. Small: this repository and `README.md`, after one minute. Large: `mdn/content` (14,751 folders) and the page of `Array`, after two minutes.
   - mdame: the server and the process of its tab in Chromium. 64 MB (8 and 55) small, 144 MB (22 and 122) large. Chromium's own "memory footprint" of the large tab, 109 MB, agrees.
   - VS Code 1.145.2, from Microsoft's tarball, with its own data folder, no extension, and the preview of the file beside the text: every process. 1,003 MB small, 1,138 MB large.
   - `scripts/memory.sh` sums the PSS of each process given and its children. It needs sudo: Chromium and VS Code hide the memory of their sandboxed processes from the account that runs them. The shared processes of the browser do not count for mdame, since the browser is open anyway.
   - The mdame is the musl binary of `v0.1.0-rc.2`, as the install script gives it.
8. The README leads with the reason for mdame: a markdown viewer and editor in the browser, beside the terminal, lighter than VS Code. Its comparison starts with VS Code, with the numbers of step 7. Its demo of the agent loop sets `plansDirectory`. Its install section gives the script, Homebrew and `cargo install mdame`. (done)
   - The opening: what mdame does, for whom, and the memory against VS Code in one line. Two lines in Kamal's voice say why mdame exists: he tried mdlive for a short time, then built his own as a learning project, to practise software engineering with a coding agent. Then the demo, then the status, with no Windows build. Then the install, by script, Homebrew, mise (its `github:` backend, checked on `v0.1.0-rc.2`) and Cargo, then "With a coding agent", then the usage.
   - The install script: a warning to read it first. dist builds it for each release, so it has no file in the repository. What it does, read in the `v0.1.0-rc.2` installer: it checks the SHA-256 of the archive, writes `~/.config/mdame/env.sh`, and adds a line that runs it to the shell profiles and to fish's `conf.d`, unless `MDAME_NO_MODIFY_PATH=1`.
   - "With a coding agent": `plansDirectory` in `.claude/settings.json`, then the loop: the list of changes, `e` to edit the plan, the change bars, and "Last seen" in diff mode.
   - "Compared with VS Code": the ratios, 16 times and 8 times, then the table of step 7.
   - "Similar projects": one line each for mdserve, mdlive, grip, glow, Obsidian (not open source) and SilverBullet (Kamal's view: great, comprehensive for those who like to tinker; mdame aims to be simpler), on how mdame differs, with facts checked on 7 November 2026: mdserve is archived and lists only the top level of a folder; mdlive v2.3.13 is still the latest, and reloads the whole page on each change. Then what mdame does not do, from the principles of the spec.
   - "Design, tests and reviews": Kamal decided, Claude Code wrote most of the code. Then three short h3 parts, from the spec and this file: the design (the principles of the spec), the tests (the testing rules, `cargo mutants`, CI and the release check) and the reviews (each commit explained back, the review loop of 2 to 29 rounds per milestone, the manual checklist).
   - `docs/demo.gif`, under the opening, 12.6 s, 1.3 MB: the plan of a demo project, `tidy`, in `.claude/plans/`. The agent rewrites a step and adds a test, the change bars appear, `design.md` joins the list of changes, and `h` opens diff mode. Recorded with agent-browser at 1024×800 on an mdame that Kamal started, then cut with ffmpeg.
   - Why these choices: on 7 November 2026, a study of Show HN comments that praise a README, and of those READMEs. They show the tool working near the top, name the alternatives and how they differ, state their limits, and sound like a person wrote them.
9. Review loop, `cargo mutants`, manual checklist.
   - Review loop, done on 8 November 2026: a simplify pass, then 9 rounds of a code reviewer, a security reviewer and a prose reviewer of the README, until a round found no blocker and no should-fix. Decided on the way:
     - The watches are added in sorted order, so the root comes first. The debouncer looks for the watch of each event in the order of the watches. In a random order, with 15,000 folders, the 30,000 events of one tree walk overflowed the inotify queue, and each overflow made the tabs walk the tree again, without end. Measured with a scratch program on the library.
     - A walk runs only for an event that touches a shown folder, a new folder or an ignore file, in a shown folder. A file's creation, removal or rename runs no walk: with a new file every 0.3 s on 15,000 folders, each walk delayed the next events, and a write arrived 3.6 s late. It now arrives after 0.24 s. `only_folders_and_ignore_files_change_the_shown_folders`.
     - One walk serves every batch that waits in the channel. The batches are merged, so the events no longer skip a copy of any earlier event, only a copy of the latest event of the same path: remove, create, then remove of one file lost the last removal. `a_removal_after_a_creation_after_a_removal_is_sent`.
     - After a rescan, events were lost, and with them the removals that dropped watches: every folder is watched again, and the folders that the walk no longer shows are unwatched. It costs the quadratic watching of notify-debouncer-full 0.7, 18 s on 15,000 folders, once per overflow. A slow removal of 5,000 of these folders gave three overflows in a row, about 40 s in all; it ends.
     - notify drops the watch of a folder that is removed or moved away, and the watches below it. The watcher now watches such a folder again if its path comes back, as after a `git checkout`. `a_folder_created_again_stays_watched`, `a_folder_swapped_through_moves_stays_watched`.
     - After a walk that added watches, the watcher walks once more: a file or a folder made between the walk and its watch was lost. A scratch program on 15,000 folders missed 5 of 6 such files before, and none after. No test: it needs that timing. No third walk: with a new folder every 50 ms, an open loop held the events back for seconds.
     - A folder deleted between the walk and its watch is watched if it comes back. notify can also report it as `Io(NotFound)`, when it goes between the watch and notify's check of it. An unreadable folder stays skipped, so its warning shows once.
     - After the first walk, the watcher walks again too, and then sends `resync`, before `wait_started` returns: a tab may have connected during the walk. It costs about 0.5 s at the start on 15,000 folders. `a_tab_connected_during_the_first_walk_gets_a_resync`.
     - The debouncer keeps no cache of file ids on macOS either. That cache pairs renames, but it walks the root at the start and at each rescan, through symlinks: in a folder with a link to `/`, mdame walked the whole disk before it opened. On Linux, notify-debouncer-full already used no cache.
     - A renamed folder is watched again only after the walk that follows its batch: what is written into it before sends nothing. `main` watched it again at once, through notify's recursive watch. Stated in the spec; no cheap fix.
     - Only the shown folders that a batch removes or renames lose their watch, and their removed ancestors are looked up in a set, so a batch of removals costs little time.
     - The watcher asks notify to unwatch only the folders that still exist, such as one that a `.gitignore` change hid. Each call waits for notify's thread, which is busy with the events of the removal: removing 5,000 of 15,000 folders delayed the first event by 6.3 s. It now comes after 0.9 s.
     - A new folder sends `created` for its entries even when an earlier walk watched it before its own event came: `mkdir a`, then `mkdir b` 60 to 250 ms later, lost the files of `b`. A folder that a `.gitignore` change shows now sends them too, so the tab reloads its tree. A renamed folder does not. `the_entries_of_a_new_folder_are_created_unless_it_was_renamed`.
     - The events of the folders that the tree hides do not count toward a burst: on macOS, a build in `node_modules/` or `target/` sent `resync`. `a_burst_in_a_folder_that_the_tree_hides_sends_nothing`.
     - Hiding many folders through a `.gitignore` change holds the events back: notify-debouncer-full drops each watch with a pass over all the watches, even in 0.8. On 15,000 folders, hiding 1,100 of them takes 6 s, and 12,800 take 29 s. Stated in the spec; no cheap fix.
     - The README says where revisions live, gives `cargo install --locked`, tells macOS users to use Homebrew or mise (the binaries are not notarized), tells how to show a gitignored `.claude/`, and lists the late start of live updates on a large folder: 12 to 18 s on 15,000 folders, as measured here on several runs, depending on the load of the machine. Its agent loop says to press Esc before the agent rewrites the plan.
     - `rustix` is now a dependency on every target: `fd_path` reads the link count with `fstat` on Linux too.
     - The echo of a folder's move is still found by its time: notify gives it no rename cookie, but the debouncer keeps only the last event of a kind for a path, and drops the parent's report when both share a batch.
     - No install script, as decided above.
   - `cargo mutants` on the diff of the milestone, 8 November 2026: 87 mutants, 67 caught, 6 unviable, 14 missed. New unit tests catch 8 of them: an access or a change of metadata on a folder runs no walk (without it, each walk would run another), the burst limit on the entries of a new folder, a change after a creation with another path between, a vanished and a denied folder in `watch_folders`, and a folder created again before a rescan. `path_of` becomes one function with a block for each system, so the macOS block, which Linux does not build, gives no mutant. Five mutants are excluded in `.cargo/mutants.toml`, each with its reason. The exclusions for `watch_readable` and `watch_around`, which this milestone removed, go. The run after: 81 mutants, 75 caught, 6 unviable, none missed.
10. Performance on a large repository. Decided on 8 November 2026, after a review: all ten fixes go into 0.1.0. A server reviewer and a page reviewer measured mdame on `mdn/content`, and Claude measured it in Chrome on Kamal's release build. On a small folder, mdame is snappy: first content in about 0.2 s, typing under 16 ms per key, every route under 15 ms. On `mdn/content`, it is not: typing in the filter froze the tab for up to 7 s per key, a click in the tree took 0.8 s with a big folder open, and `/api/tree` took 1 s. The README invites such a test, since its comparison uses `mdn/content`. One commit per fix:
    1. Icons are cloned from a parsed copy (done). Parsing the markup with `innerHTML` cost three times a clone. Opening the page of the input element blocks the tab 218 ms instead of 313 ms.
    2. The filter shows at most 100 results (done), then the number of the others. Each keystroke paints in 52 to 70 ms on `mdn/content`, where "i" froze the tab for 6.9 s. `filter shows at most 100 results, and counts the others`.
    3. The outline sets the article's own margins (done), not inherited custom properties on the pane, and skips writes that change nothing. A 195 KB changelog opens in 322 ms instead of 737 ms; a dense 1 MB file in 2.6 s instead of 3.8 s.
    4. Dragging the sidebar sets the sidebar's own width (done): 60 fps on the page of Array, against 17. The overlay of narrow windows keeps its 280 px with `!important`.
    5. A file opened from the tree or from a link, or a folder toggle, updates only the rows that change (done), and a tree refetch with the same answer renders nothing. With `web/api` open, a click on a file takes 134 ms instead of 665 ms, and a refetch 69 ms instead of 308 ms.
    6. The server walks the workspace with 4 threads (done), one walk at a time: four tabs that loaded the tree at once ran 16 threads and overflowed the inotify queue. `/api/tree` takes 176 ms instead of 1,009 ms, a search for a rare word 371 ms instead of 1,212 ms, and a new folder's events come after 0.75 s instead of 2.2 s. The watcher needs a folder before its entries. The walk keeps that order: it visits a folder before its entries, since the visit can skip them.
    7. The morph skips the unchanged blocks at the start and the end of the article (done), and gives them their new line numbers. A changelog update blocks the tab 377 ms instead of 595 ms, and a dense 1 MB file 1.6 s instead of 6.4 s. After an update, the article holds the same nodes and line numbers as a fresh open. A `<details>` that the reader opened stays open if no block changes above it, or none below it.
    8. Mermaid diagrams are cached by theme and source (done), the last 50. A live update of a file with 6 diagrams has no long task, against 320 to 406 ms.
    9. Code over 100 KB shows as plain text (done). A 943 KB JSON file opens with 370 ms of long tasks instead of 3.4 s. `a text over 100 KB stays plain text`.
    10. The editor loads on the first edit (done). The first page load takes 439 KB of JavaScript instead of 758 KB.
    11. The rows of the tree out of view skip their layout (done), with `content-visibility`. The manual checklist found it: a drag of the sidebar lays out each row again. With `web/api` open, 1,614 rows, the drag runs at 22 fps instead of 7, and at 36 fps instead of 23 with 347 rows. A virtual tree, which builds only the rows in view, would reach 60 fps; it waits until after 0.1.0.
    - `cargo mutants` on the Rust part of these commits, `tree.rs` and `watch.rs`: 7 mutants, 5 caught, 2 unviable, none missed. cargo mutants cannot remove the order of the walk, so a test checks it: `the_walk_gives_a_folder_before_its_entries` fails on a walk in reverse. The page's changes have no unit test where they touch the DOM; the harness measures checked them.
    - The measures came from the page reviewer's harness: the real page, bundled with a fake server that answers with responses recorded from `mdn/content`, in headless Chrome, before and after each fix. The server's came from its reviewer's bench crate, on a copy of `mdn/content`.
11. Release 0.1.0: the version in `Cargo.toml`, then a tag that starts the release workflow. Kamal runs `cargo publish`. Then the "done when" check, and the Show HN.
    - Done on 8 November 2026: mdame 0.1.0 is on GitHub, in the tap and on crates.io. The job "Check release" passes on its Linux and macOS runners.
    - The first push of the formula failed with a 403. The token `HOMEBREW_TAP_TOKEN` could write to `KamalF/mdame`, not to `KamalF/homebrew-tap`. Kamal moved it to the tap, and the failed jobs ran again.
    - `~/.cargo/credentials.toml` has held no token since the publish of 0.0.1. `cargo publish` took a new token with the `publish-update` scope from the clipboard.

### Manual checklist

Run on 8 November 2026: checks 1 to 21 pass. Kamal ran checks 1 to 7, and the narrow window of check 11, in Chrome and Firefox. Claude ran checks 8 to 18 in the headless Chrome of agent-browser, at 1280×633, on the release build; the measures are below the checks. After the release, Kamal ran checks 19 to 21. Check 19 passed on port 4991, since another mdame held port 4891: see the candidates for milestone 11. These checks cover what no test covers: the watcher in the browser, on a real repository and a large one, and the release as a user installs it. Run mdame with `cargo run --release -- -p 4996 <folder>`, in Chrome and Firefox, and reload each open tab after a rebuild. A change on disk comes from a terminal or another editor, not from mdame's editor. The test folder is a git repository that holds:

- `a.md` and `notes/b.md`;
- a `.gitignore` that lists `build/`, and `build/c.md`;
- a branch `other`, where `notes/` holds only `d.md`;
- in `perf/`, the files of the harness of step 10: a 195 KB changelog, a dense 1 MB file, a 943 KB JSON file, a file with 7 diagrams and a second copy of one, and `morph.md`, with text after an HTML block and a `<details>`.

Live updates:

1. Write `build/c.md`: no entry in the list of changes, and `build/` stays out of the tree.
2. Run `mkdir new && echo '# N' > new/n.md`: `new/n.md` shows in the tree and in the list of changes. Open it, then change it on disk: the page updates.
3. Run `git checkout other`, open `notes/d.md`, then change it on disk: the page updates. Undo that change with `git checkout -- notes/d.md`: otherwise git refuses to switch back. Run `git checkout -`, open `notes/b.md`, then change it on disk: the page updates.
4. Empty the `.gitignore`: `build/` shows in the tree, and `build/c.md` in the list of changes. Open `build/c.md` and change it on disk: the page updates.

Large workspace:

5. Run mdame on `mdn/content`: the page opens at once. In DevTools, after a minute, the Network tab shows no new request to `/api/tree`. Open the page of `Array`, `files/en-us/web/javascript/reference/global_objects/array/index.md`, wait 20 s, then change its file on disk: the page updates.
6. In `mdn/content`, run `git checkout HEAD~200`, then `git checkout -`: the tree reloads a few times, then stops. Change the file of `Array` on disk: the page updates.

Editor:

7. Open `a.md` in the editor and type a word. Save the file from vim with `:w`: the notice of a change on disk shows. Click Overwrite: the save works, and Revisions lists the version from vim. These steps run through `fd_path`, which now reads the link count with `fstat`.

Performance, in Chrome, with the Performance and Network panels of DevTools. Each check gives the time that the harness of step 10 measured after the fix, and before it in brackets. A time near the first passes. To measure an action, click Record in the Performance panel, do the action, then click Stop. The time is that of the long tasks on the Main track: the grey blocks with a red corner. For the keys of check 8, the Interactions track gives the time of each key.

On `mdn/content`:

8. Type `i` in the filter: the list shows 100 results, then "N more files match: type more letters." Each key paints in about 60 ms (6.9 s).
9. Open the page of `input`, `files/en-us/web/html/reference/elements/input/index.md`: the tab is blocked about 220 ms (310 ms).
10. Open the folder `files/en-us/web/api`, then click a file in it: about 130 ms (665 ms). Press `s`, search `XPathResult`, and open a result in another folder of `web/api`: that folder opens, in about the same time. mdn links its pages by absolute URLs, which mdame does not follow, but a search result opens a file the same way.
11. On the page of `Array`, drag the edge of the sidebar: about 60 fps with few folders open (17), and about 22 fps with `web/api` open (7). Below 900 px, the overlay of the sidebar is 280 px wide.
12. Reload: `/api/tree` takes about 180 ms (1 s), and the page loads about 440 KB of JavaScript (760 KB). `editor-*.js` loads only on the first `e`.

In the test folder:

13. Open `perf/changelog.md`: about 320 ms (740 ms). Append a line to the file: the update blocks the tab about 380 ms (600 ms). Choose Full width, and append a line again: the column keeps its place beside the outline.
14. Open `perf/dense.md`, and append a paragraph to the file: the update blocks the tab about 1.6 s (6.4 s).
15. Open `perf/big.json`: it shows as plain text, with about 370 ms of long tasks (3.4 s).
16. Open `perf/diagrams.md`, and change its last paragraph on disk: no long task over 100 ms (320 to 406 ms). Choose Dark, and open the file again: the diagrams are dark. Choose Light, and open it again: they are light. The diagrams on screen keep their theme until the next render. Under "Two copies", the second copy shows its arrow while the `<details>` above it is closed.
17. Open `perf/morph.md`, and open its `<details>`. Change "The last paragraph." on disk, then "Caption one": the page shows each change, and the `<details>` stays open.
18. With Disable cache on in the Network tab, reload the page and stop mdame. Press `e`: the page says "Reload the page once mdame is back: the editor did not load." Start mdame again: the editor opens.

Measured on 8 November 2026, with a load average of 2 to 7:

- 8: 100 results and the count of the others. After the first key, which took 120 ms, each key takes 66 ms of long task.
- 9: one long task of 156 ms.
- 10: opening `web/api` takes one long task of 121 ms. A click on a file in it, and a page in a closed folder of `web/api`, take no long task. Opening a result of the search panel takes 289 ms, in the panel: a follow-up.
- 11: 22 fps with `web/api` open, and 36 fps with 347 rows, after step 10.11. Before it, 7 and 23 fps.
- 12: 429 KB of JavaScript, without the editor. Over HTTP, `/api/tree` takes 0.32 s, and 1.18 s with the server from before step 10.6, on the same machine. The bench of step 10.6 gave 176 ms and 1,009 ms.
- 13: the changelog opens in 531 to 614 ms. An update takes 140 ms, and 170 ms in Full width, where the column stays in place.
- 14: an update takes 1.54 s. The first open takes 3.9 s.
- 15: plain text, in one long task of 557 ms.
- 16: an update takes no long task. The diagrams are dark after Dark and an open, and light after Light and an open. The second copy has its own ids, and its arrow shows.
- 17: both changes show, and the `<details>` stays open.
- 18: the message shows, and the editor opens after the restart.

Release, after 0.1.0 is published:

19. `brew install KamalF/tap/mdame` on Linux gives a working mdame. The job "Check release" passes on its Linux and macOS runners.
20. `mise use -g github:KamalF/mdame` and `cargo install --locked mdame` give a working mdame.
21. On GitHub, the README shows the demo, and the link "a known issue" leads to Known issues.

## Milestone 11: fixes for 0.1.1

Decided on 9 November 2026, before the milestone started. `docs/SPEC.md` holds the scope: milestone 11 in the build order.

- Milestone 11 takes the fixes that 0.1.0 needs, from the release and from the open points, and releases 0.1.1.
- The small Later items become milestone 12, released as 0.2.0. Toasts stay in Later until a feature needs them.
- The Show HN waits for 0.2.0.
- The watcher items of milestone 10 and the folder deletes on macOS wait, under Open points.

Rules, as test names, by commit. The names are a first guess, which each commit settles. Each commit also updates the README and the spec where they describe what it changes. Done when: the watcher tests pass on the macOS runner of CI, except the cases that the README lists as known issues. `brew install` gives a working 0.1.1 on Linux and macOS.

1. A favicon (done). The page linked no icon, and no route served `/favicon.ico`. `web/favicon.svg` holds Lucide's `file-text`. The `web` task copies it to `web/dist/assets/`, and `web/index.html` links `/assets/favicon.svg`. `the_favicon_is_served_as_svg`, in `tests/assets.rs`.
   - Lucide icons draw with `currentColor`, which is black in a favicon and hard to see on a dark tab. So the SVG sets its own colours: the accent of the light theme, `#0969da`, and of the dark theme, `#4493f8`, with a `prefers-color-scheme: dark` rule.
   - The glyph uses the same version of Lucide as the `file` icon of `icons.ts`: `file` with three lines.
   - The `/assets/` route already serves SVG with an ETag, and the CSP allows it. The README's notice for Lucide covers its licence.
2. Live updates on macOS: the disk check (done). On FSEvents only, `events()` takes the kind of an event from the disk. A missing path is `removed`. If the path is present, a creation or a rename gives `created`, and any other event gives `changed`. `on_fsevents_the_disk_gives_the_kind_of_an_event`, `on_fsevents_the_flags_of_a_path_give_one_event`.
   - It fixes deletes, renames and saves through a temporary file. A rename becomes `removed` and `created`, so the tab still does not follow a renamed file.
   - A write still gives `created`: FSEvents keeps the creation flag of a file for many seconds. It costs a reload of the tree.
   - `events()` takes a `fsevents` flag, which `forward` sets from `watches_whole_trees()`. The two tests pass `true` on a temporary folder, so the macOS branch runs on Linux too. The other unit tests pass `false`: their paths, such as `/ws/a.md`, do not exist, and would all give `removed`.
   - The check reads the disk with `symlink_metadata()`, which does not follow a link, for the reason of the nit of milestone 10 on `is_dir()` and `exists()`.
   - The cause is under Open points.
3. The watcher tests on macOS (done). `tests/watch.rs` runs on macOS too, and so does `file_change_reaches_the_tab_with_a_relative_path` of `tests/ws.rs`. The README's known issue shrinks to folder deletes and renamed files.
   - Changed from the plan: no case gets `ignore` for its kinds. Where FSEvents gives other events, the test expects them on macOS: `per_os(linux, macos)` picks the expected events. So every case runs on macOS. Only `folder_delete_is_one_removal` gets `ignore` on macOS: it gets no event there, and expecting none would hide the bug.
   - On macOS, a rename gives `removed` and `created`, and the entries of a renamed folder come as `created`. A delete then a create of one path gives `created` only. A save through a temporary file also gives `removed` for the temporary file.
   - On macOS, a write gives `created` while FSEvents still reports the creation of the file, for some seconds, and then `changed`. A first version expected `created`: on the Mac, one test failed in each run, and one in one run of three. So on macOS, the tests accept `created` where they expect `changed`.
   - A fix that the tests found: a folder swapped for another one sent no entries of the new one on macOS. FSEvents gives `RenameMode::Any`, which did not count as gone, so the folder kept its place in the watched folders. `Any` now counts. inotify never gives it.
   - Kamal ran the tests on a Mac, through `ssh sachamac`, with the runbook `~/dev/claude/runbooks/2026-11-09-mdame-m11-macos.md`. On commit 2, 13 of the 25 tests failed, all as above. With this commit, the watcher and WebSocket tests passed in 5 runs of 5, and all the tests passed once, with 2 ignored: the folder delete, and the save test that needs `O_PATH`.
   - At the end of the review, `burst_gives_resync` failed in 1 run of 5 on the Mac. That run took 13.8 s, against 7.3 s for the others: the Mac was busy. The burst threshold applies to each batch, and the debouncer sends a batch every 50 ms. So slow writes spread over batches of 100 events or fewer. mdame then sends each event instead of one `resync`: it costs more, but loses nothing. The test now tries 3 bursts, each in a new workspace. On the Mac, 5 runs of 5 passed after it, but the Mac was not busy then.
   - The first CI run on the macOS runner, an Apple Silicon machine, failed 8 watcher tests. FSEvents reported the creation of the files of each test workspace after the watch started, with the events of the test. In mdame, such a late `created` costs a reload of the tree. On macOS, the test helper now drops the events that come in the first 2 s, and then until none came for 500 ms. The second run found the same in `file_change_reaches_the_tab_with_a_relative_path` of `tests/ws.rs`, which now drops them too.
   - After the release, the CI run of `main` failed once more on macOS: in `folder_deleted_then_created_is_removed_and_created`, FSEvents also reported a change of `docs`, before its creation. On macOS, that test now accepts it. In mdame, a `changed` for a folder costs no more than the `created` after it.
4. The rules of hidden folders apply to the root (done). `mdame ~/.claude` listed `settings.json`, and a leaked token could rewrite it: the hidden and `.git`/`.mdame` rules looked only below the root. They now look at the whole real path, the root's own path included. In a hidden root, the tree lists and the editor edits markdown only. If the root is in `.git` or `.mdame`, mdame stops at start: "mdame does not open a folder in .git or .mdame". `a_hidden_root_lists_only_markdown`, `a_hidden_root_edits_only_markdown`, `a_root_in_git_or_mdame_is_refused`.
   - The editor gets the root's path from the kernel, through `fd_path`, once per request, as the save already did for the file. `editable_name` checks the whole path, the root's included.
   - The editor takes the type of a file from its name alone: in a root whose path is not UTF-8, the whole path has no `&str`, and nothing was editable. The review found it.
   - A root in a hidden folder counts too, such as `~/.config/notes`. So does a Claude Code worktree in `.claude/worktrees/`: mdame opened there shows markdown only.
   - `tempfile::tempdir()` names its folders `.tmp…`, which are hidden. Four tests that need other types failed. `crate::workspace::tempdir()` and `common::tempdir()` make folders named `mdame…`, and the three files of those tests use them throughout. If `TMPDIR` is in a hidden folder, they stop with "set TMPDIR outside hidden folders": the third round of the review found that the recipe of cargo mutants, with `~/.cache`, made every test workspace hidden. The recipe now uses `target/mutants-tmp`. In the fourth round, a test of `create` turned out to check the hidden rule of its `.tmp…` root instead of the real path of a link: every test now makes its folders with these helpers, and `common::workspace` refuses a hidden root.
5. Cross-site requests (done). The guard refuses `/api/*` when `Sec-Fetch-Site` is `cross-site`. Browsers send this header on each request, also on the image and script loads that carry no `Origin`. It is a check beside the `Origin` check and the `SameSite=Strict` cookie. A request without the header, such as one from curl, passes. Six new cases in the matrix of `request_passes_only_with_own_host_own_origin_and_the_token`.
   - Wider than the plan: only `same-origin` and `none` pass, so `same-site` is refused too. A page on another port of the same host is same-site, and the browser sends it the `SameSite=Strict` cookie. The page itself only fetches from its own origin, and a typed address sends `none`.
   - `/raw/` gets the check too: it serves the files of the workspace, as `/api/` does. `is_private` holds the two prefixes, for this check and for `Cache-Control: no-store`.
   - Pages get no check of `Sec-Fetch-Site`. A link from another site still gets no cookie, as before: the cookie is `SameSite=Strict`.
6. Long lines in search answers (done). A search answer had no limit on the length of a line, so a minified file could make it tens of MB. A line over 200 characters is now cut to 200, from 50 characters before its first match, with `…` where text was left out. A context line keeps its first 200 characters. `a_long_line_is_cut_around_the_match`, `a_cut_keeps_the_match_after_letters_that_lowercase_longer`.
   - An answer now holds at most 50 files of 100 lines of 202 characters: about 4 MB with 4-byte characters, and far less in practice.
   - Lowercasing can make a letter longer: `İ` becomes `i̇`, two characters. So without the case, the match's place in the lowercase line is not its place in the line. `first_match` adds up the length of each letter's lowercase until it reaches the match.
   - The page highlights the phrase in the text that it gets, so it needs no change.
7. Ignore files that are not regular files (done). A `.gitignore` or `.ignore` that is a symlink to `/dev/zero`, or a FIFO, made the walker read without end: mdame ran out of memory, or hung. A cloned repository can hold such a link. In the parallel walker of the `ignore` crate, `filter_entry` runs before the crate reads the ignore files of a folder. So the filter now skips such a folder, with a warning. `a_folder_with_a_bad_ignore_file_is_skipped`, `a_bad_ignore_file_at_or_above_the_root_gives_an_empty_tree`.
   - A bad file is any one that is not a regular file of 16 KiB at most, outside the pseudo file systems of the kernel (procfs, sysfs, tracefs, debugfs), through links: a FIFO, a link to a device, a link to `/proc/self/pagemap` (0 bytes by its size, gigabytes when read), or a large file. It covers `.gitignore`, `.ignore` and `.git/info/exclude`, the three files that the walker reads in a folder. The size and the pseudo file systems came from the review: the security reviewer ran out of memory with a link to `/proc/self/pagemap`, and measured 402 MB of memory for a 10 MB `.gitignore`.
   - A first version refused an ignore file on another device than its folder. The second round of the review showed that it refused legitimate links: on this Fedora machine, `/` and `/home` are two devices, and home-manager links `~/.gitignore` into `/nix/store`, a volume of its own on macOS. In a folder above the root, such a link emptied the tree.
   - One walk reads 1 MiB of ignore files at most; past that, a folder with ignore files is left out, with a warning. The walker keeps the globs of each folder above the one that it reads: in the review, 100 nested folders with a 1 MiB `.gitignore` each took 2.5 GB and 22 s for a walk. Which folders are left out can change from walk to walk, since the walk runs on 4 threads.
   - The third round of the review lowered the limits from 1 MiB per file and 8 MiB per walk: with crafted patterns such as `*a<N>b*`, the globs took about 700 times the file's size in memory, and the walker builds up to 4 files at once. 7 folders with 1 MiB each took 2.9 GB. It also replaced the test of the path, `/proc` or `/sys`, with the type of the file system, through `statfs`: a container such as toolbox mounts the host's procfs at `/run/host/proc`. On macOS, which has neither, the test is off.
   - The fourth round lowered the limit of a file to 64 KiB. Matching a name against crafted patterns, such as 5,349 lines of character classes in 256 KiB, next to 2,000 files with matching names, asked for an allocation of 11 GB: globset builds its regex set with capture groups, and its fallback engine then keeps tables that grow as the square of the number of patterns. At 64 KiB, the same walk took 0.6 s. tracefs and debugfs joined procfs and sysfs: as root, `/sys/kernel/tracing/trace_pipe` is a regular file that blocks.
   - The fifth round lowered it to 16 KiB: the cost grows as the square of the number of patterns, not of the bytes, so short lines pack more of them. 32 KiB of `?0`, `?1`… lines, next to 2,000 files, asked for 8 GB, and 32 KiB of `[a-z]0`… next to 10,000 files took 10.5 s and 5.6 GB. At 16 KiB, the reviewer's shapes took 25 MB. Real ignore files stay far under it: of 20 large projects, the largest root `.gitignore` is 10 KB (Firefox and Chromium), and most hold 1 to 4 KB, as measured on 9 November 2026. Any limit stays a bound found by trial; the fix is in globset.
   - The sixth round found crafted cases under every limit: a 15 KB `.gitignore` of the 3,844 lines `?XY`, next to 20,000 three-letter names, asked for 3.3 GB; for that shape the jump comes between 6 and 8 KiB, below real files. 170 nested folders with a 6 KiB `.gitignore` each, 1 MiB in all, took 14 s and 912 MB. Even with globset patched, the 15 KB case took 19.5 s. Decided by Kamal on 9 November 2026: a known limit, as in ripgrep, recorded in the spec's threat table and reported upstream. The limits stay: they stop the files that never end and the plain cases of large ones.
   - Left for later: a `.git` that is a file names a git folder, whose `commondir` and `info/exclude` the walker reads too. Only an archive can hold such a `.git`: git refuses the name in a clone.
   - The walker reads the ignore files of the root and of each folder above it, up to `/`, before any filter: `add_parents` of the `ignore` crate reads them as long as the git ignore files are on, even outside a repository, where it applies none of them. If one of them is bad, the walk gives nothing, with a warning: the tree is empty, and mdame keeps running. The first version checked only up to the repository's root; the review found it.
   - The tests link to `/dev/null`, not `/dev/zero`: if the check broke, `/dev/zero` would fill the memory of the test run. A FIFO test waits 5 s at most for the walk.
   - Cost, measured on 11,935 folders in `~/.cargo/registry/src`, as the median of 25 walks: 104 to 120 ms without the check, 137 to 150 ms with it. That is about 3 µs for each folder, for 3 `stat` calls. Checking `.gitignore` and `.ignore` only gave 127 ms.
8. Two notes in the README (done). "With a coding agent" repeats the advice of the spec: deny the agent reads of mdame's state folder, which holds the token, and of the browser profile. And spellcheck is on by default, but a browser's cloud spellcheck, such as Chrome's Enhanced spell check, may send the editor's text to its vendor.
9. `.github/check-release.sh` reads the port from the URL that mdame prints (done). If port 4891 was busy, mdame took the next free one, but the script still requested 4891. Check 19 found it: another mdame held 4891 and answered 403.
   - The script sends mdame's output to a file, and reads the address from the line `mdame on http://…/`. Rust's stdout writes each line at once, also into a file. `--port 4891` goes: it was the default.
   - Checked on the debug build, with a Python server on 4891: the old script got 404 from it, and the new one passed on 4892. shellcheck passes.
10. CI skips tags (done). CI ran twice for a release: on the branch and on the tag. `ci.yml` now leaves tags out.
    - `push` lists `branches: ['**']`. A trigger that names only branches does not run for tags. `tags-ignore` alone would do the opposite: it names only tags, so no branch would run CI.
    - Check, at the release of 0.1.1: the push of `main` runs CI, and the push of the tag does not.
11. Smaller release binaries, with attestations (done). `strip = true` in the `dist` profile removes the symbols, so the binaries get smaller than 18 MB. `github-attestations = true` in dist lets users check an archive with `gh attestation verify`. `dist plan` checks the config.
    - On x86_64 Linux with glibc, the `dist` build goes from 21.3 MB to 15.0 MB. A panic's backtrace then shows no function names.
    - `dist generate` adds an `Attest` step, with `actions/attest@v4`, and the permissions `id-token: write` and `attestations: write` for the build job. `github-action-commits` pins it to the commit of v4.2.2, published on 4 August 2026.
    - The README's Install tells how to check an archive.
    - Check, at the release of 0.1.1: `gh attestation verify` passes on a downloaded archive.
12. A licence that GitHub detects (done). GitHub's API returns `NOASSERTION` for mdame, and the sidebar shows "View license", not "MIT". `LICENSE` keeps the MIT text with its three copyright lines. The sentence on mdlive and the notices of Lucide, Feather and Primer move to `NOTICE`. The package and the release archives hold it: `include` in `Cargo.toml`, and `include` in `dist-workspace.toml`. crates.io reads `license = "MIT"` from `Cargo.toml`, so it is not affected.
    - `LICENSE` matches the MIT template of GitHub's API, `/licenses/mit`, word for word, once the title and the copyright lines are left out. `dist plan` lists `NOTICE` in each archive, and `cargo package --list` in the package.
    - Check, after the merge: `gh api repos/KamalF/mdame/license` returns `MIT`.
13. The licence texts of the Rust dependencies (done). The release archives held `LICENSE` and `README.md`, but not these texts, and MIT and Apache-2.0 ask for them in each copy. `cargo-about` now writes them into `THIRD-PARTY-LICENSES-RUST.txt`, which the archives hold. `web/dist/assets/THIRD-PARTY-LICENSES.txt` already holds the texts of the npm packages.
    - Decided by Kamal on 9 November 2026: a file of its own, beside the npm one, and written at the release, not committed. `.gitignore` lists it.
    - `about.toml` accepts 9 licences, MIT first: where a crate offers a choice, the first accepted one wins. A crate under any other licence stops the task, and CI runs `mise run licenses` on Linux to find it before a release. MPL-2.0 comes from `cssparser` and `dtoa-short`, through ammonia.
    - `targets` lists the 4 targets of the release, so that each archive gets the same file: 188 KB, 110 licence texts, of which 94 are MIT texts with their own copyright lines.
    - cargo-about 0.9.3, published on 26 October 2026: `mise.toml` installs its binary. It has no binary for Intel macOS, so each build of the release builds it with `cargo install --locked --features cli`, in `.github/build-setup.yml`: dist's `github-build-setup`. Locally, the build took 2 min 14 s, and gave the same file as the binary of mise.
    - `--features cli`: without it, `cargo install` builds cargo-about but installs no binary.
    - Check, at the release of 0.1.1: each archive holds the file.
14. `rust-version` in `Cargo.toml` (done). comrak needs Rust 1.89, and the let chains of mdame need 1.88. The plan said that an older Rust fails with a compile error. In fact, cargo stops before it compiles: on 1.88, it said that comrak and fearless_simd require 1.89, and did not name mdame. Builds with older toolchains found the real minimum: 1.89.
    - Checked on 9 November 2026: `cargo check --locked` passes with 1.89.0, tests included, and 1.88.0 stops at once: comrak 0.56.0 and fearless_simd 1.1.0 require 1.89. The highest `rust-version` of the dependencies is 1.89.
    - The toolchains went into a rustup home of their own, in the sandbox's temporary folder: `~/.rustup` is read-only there. rustup's own HTTP client lost the connection through the sandbox's proxy; `RUSTUP_USE_CURL=1` worked.
    - With edition 2024, cargo's resolver now prefers dependency versions that support 1.89: `cargo update` may hold back a crate that needs a newer Rust. To take it, raise `rust-version` first.
    - The README's Install says that Cargo needs Rust 1.89 or later.
15. `CHANGELOG.md`, with a section for 0.1.0 and one for 0.1.1 (done). dist takes the release notes of a version from it. Without it, the notes held only the install instructions.
    - `dist plan --tag=v0.1.0` takes its title and notes from the section `## 0.1.0 - 2026-11-08`. dist also adds `CHANGELOG.md` to each archive.
    - The section of 0.1.1 gets its date in commit 16. Its lines are for users: what changed for them, not how.
16. Version 0.1.1 (done). `Cargo.toml` says 0.1.1, and the section of 0.1.1 in `CHANGELOG.md` has the date of 10 November 2026. If the release comes on a later day, the date changes with it. The README calls 0.1.1 an early release.
    - Then checks 1 to 8 of the manual checklist, the merge into `main`, and the release: Kamal pushes `main` and the tag `v0.1.1`, and runs `cargo publish`. Then checks 9 to 12.
    - Done on 10 November 2026: mdame 0.1.1 is on GitHub, in the tap and on crates.io. Before the merge, the first CI runs of the branch on the macOS runner found the late events of FSEvents, under commit 3.

Kamal, with no commit:

- Done on 10 November 2026, after the release:
  - A ruleset on `main`: no deletion, no force push, and no update except by the repository's admins. Kamal's own pushes pass, as an admin.
  - GitHub's immutable releases. The release build runs `dist build`, so every build script and proc macro of the dependencies. Since commit 11, that job can read the repository's contents only, but it can write attestations. The jobs that can write the contents run no dependency's code. The ruleset and immutable releases still limit what a compromised action or tool could do: push to `main`, or replace the assets of earlier releases.
  - The topics `markdown`, `markdown-viewer` and `markdown-editor`.
  - The yank of mdame 0.0.1 on crates.io, the early build that held the name.
- Deferred on 10 November 2026, the reports to ripgrep. ripgrep has no security policy, and its private reporting of vulnerabilities is off, so they would be public issues. Report to the `ignore` crate, in BurntSushi/ripgrep, that an ignore file that is a FIFO or a link to `/dev/zero` makes the walker read without end, and so does a `.git` file whose `commondir` is one. ripgrep has the same problem. Report to globset, in the same repository, that `new_regex_set` keeps the capture groups: with crafted patterns, matching a name asked for 11 GB, and 82 MB with `which_captures(WhichCaptures::None)`. Even then, a 15 KB file of `?XY` lines next to 20,000 names took 19.5 s per walk: the lazy DFA gives up, and the PikeVM matches each name against each pattern.

### Manual checklist

Run on 10 November 2026, before the merge: checks 1 to 8 pass. Kamal ran checks 1 to 5 in Firefox. Claude ran checks 1 to 7 in the headless Chrome of agent-browser, on the release build. For check 8, mdame ran on the Mac from a debug build, Kamal made the changes through the runbook, and Claude watched the page in Chrome. Notes:

- 4: Chrome refused the image, and Firefox's DevTools showed 403 for a request that carried the cookie and `Sec-Fetch-Site: same-site`.
- 7: the page says "This folder has no file that mdame shows". Only the terminal gives the cause.
- 8: the delete ran before the create, since `n.md` was there when mdame started. Each change reached the page in a few seconds.

Run on 10 November 2026, after the release: checks 9 to 12 pass. Kamal ran them with the runbook `~/dev/claude/runbooks/2026-11-10-mdame-release-0.1.1.md`. Notes:

- 10: `gh attestation verify` prints its verdict only to a terminal. With `--format json`, it named the signer: `release.yml@refs/tags/v0.1.1`.
- 11: `mise which mdame` returned the binary of `cargo install`, in `~/.cargo/bin`. The check of mise ran the binary in mise's install folder instead. The global mise config now pins 0.1.1.

These checks cover what no test covers: the requests that Chrome and Firefox send through the guard against other sites, the page with a cut search line or a bad ignore file, live updates on a Mac, and the release as a user gets it. Run mdame with `cargo run --release -- -p 4996 <folder>`, in Chrome and Firefox, and reload each open tab after a rebuild. A change on disk comes from a terminal, not from mdame's editor. The test folder holds:

- `a.md`, which shows the image `pic.png`;
- `long.md`, with a line of 5,000 characters that holds the word `needle` near its middle;
- `bad/x.md`, and `bad/.gitignore`, a link to `/dev/zero`;
- `site/other.html`, a page that shows the image `http://127.0.0.1:4996/raw/pic.png`.

Page:

1. The tab shows the icon of mdame.
2. Open `a.md`: `pic.png` shows. Change `a.md` on disk: the page updates. Search `needle`, open the result, then edit `a.md` in the editor and save it: each step works.
3. Type the address `http://127.0.0.1:4996/raw/pic.png`: the image shows.
4. Run `python3 -m http.server 8000 --bind 127.0.0.1 -d site` in the test folder, and open `http://127.0.0.1:8000/other.html`: the image does not show, and DevTools shows 403 for it. A page on another port of the same host is same-site, so the browser sends the cookie: only the guard refuses the image.

Search and ignore files:

5. Search `needle`: the result shows about 200 characters of the long line, with `…` at each end, and `needle` highlighted.
6. The tree leaves out `bad/`, and the terminal of mdame shows a warning that names `bad/.gitignore`.
7. Run `ln -s /dev/zero .ignore` in the test folder, and reload the page: the tree is empty, and the terminal of mdame shows a warning that names `.ignore`. Remove the link, and restart mdame: the tree comes back.

Live updates on macOS, through `ssh -L 4997:127.0.0.1:4997 sachamac`, with mdame run on the Mac with `--no-open -p 4997`, and its address opened on Linux. The changes come from a terminal on the Mac:

8. Create `n.md`: it shows in the tree. Open it, then change it: the page updates. Replace it with `printf '# T\n' > t.tmp && mv t.tmp n.md`: the page updates. Delete it: the page shows "Not found". Rename `a.md` to `c.md`: the tree shows `c.md`, and no `a.md`.

Release, after 0.1.1 is published:

9. CI runs for the push of `main`, and not for the tag. The job "Check release" passes on its Linux and macOS runners.
10. The GitHub release of 0.1.1 shows the notes of its section in `CHANGELOG.md`. Each archive holds `NOTICE`, `CHANGELOG.md` and `THIRD-PARTY-LICENSES-RUST.txt`, and `gh attestation verify <archive> --repo KamalF/mdame` passes.
11. `brew upgrade mdame` on Linux, `mise use -g github:KamalF/mdame` and `cargo install --locked mdame` each give a mdame whose `--version` is 0.1.1.
12. `gh api repos/KamalF/mdame/license --jq .license.spdx_id` prints `MIT`.

## Milestone 12: later items for 0.2.0

Decided on 10 November 2026, before the milestone started. `docs/SPEC.md` holds the scope: milestone 12 in the build order, and the table of Later items.

Rules, as test names, by commit. The names are a first guess, which each commit settles. Each commit also updates the README, the spec and the shortcut help where they describe what it changes. A change with open design questions starts with a design session, right before its code. Done when: each item passes its check of the manual checklist in Chrome and Firefox, and `brew install` gives a working 0.2.0 on Linux and macOS.

1. Arrow keys in the sidebar tree (done). ↑↓ move the keyboard focus between the visible rows, and stop at the ends. → opens a closed folder, and moves into an open one, to its first row. ← closes an open folder, and moves from any other row to its parent folder. Enter opens a file, as a click does. If the filter is empty, ↓ in it focuses the row of the current file, or the first row if that row is not shown. With text in the filter, ↑↓ choose a result, as before. `arrowKey` is a pure function over the visible rows, in `sidebar.test.ts`: `up and down move between the visible rows, and stop at the ends`, `right opens a closed folder, then moves into it`, `left closes an open folder, then moves to its parent`.
   - Decided in a design session on 10 November 2026: the keys move the focus between the rows as they are, links for files and buttons for folders. Tab still stops at each row and at its buttons. A full ARIA tree, with one Tab stop and `aria-selected`, would take the copy-path and new-file buttons out of the Tab order.
   - The filter's arrow-key choice stays without `aria-selected`: see Open points.
   - The visible rows are the rows in the page: a closed folder has no list of its own. The keys work on the filter's results too. They are files, so → does nothing, and ← finds no folder.
   - The keys do nothing with Ctrl, Alt or Meta held: Alt+← is the browser's Back. Enter needs no code: a link opens on Enter, and a button clicks.
   - From Kamal's test in Firefox: a click on empty space in the sidebar left the focus on the page, so the arrows scrolled it. The sidebar now takes the focus, with `tabindex="-1"`, and an arrow key then enters the tree, as ↓ in the filter does. The arrows also work from a row's copy-path and new-file buttons.
   - The focused row gets a grey background, stronger than a hovered row. The row of the current file keeps its own background, and gets a ring in `--accent`, which the review added: without it, that row showed no focus. Both show after a key, not after a click, as the browser's focus ring does. The background replaces the browser's focus ring: the `content-visibility` of each line, from milestone 10, clipped the ring down to four blue corners.
   - The shortcut help gets a fourth group, Sidebar tree. Its arrow keys are now Lucide icons, the filter's ↑↓ too. The bundled IBM Plex Mono has only ↑ and ↓, so ← and → came from a smaller fallback font. Kamal chose the icons from a mock of the two.
   - The new icons rename most chunks of `web/dist`. The build stays reproducible: two runs give the same names.
2. Side-by-side diff in diff mode (done). A toggle in the header of the revisions panel shows the revision and the text side by side, through `MergeView` of `@codemirror/merge`. `localStorage` keeps the choice. No unit test: the code is all DOM and CodeMirror views, so the browser check covers it.
   - Decided in a design session on 10 November 2026: both panes are read-only. `MergeView` builds its own two editors and cannot take mdame's. An editable right pane would move the text into it and back at each switch: the undo history would be lost, and the save, the unsaved dot and the reload from disk would have to follow the move.
   - mdame's editor stays behind the panes, hidden, with its inline diff. So the counts and the restore read it as before, and each change to its text, from the disk or a restore, goes to the right pane as the same changes.
   - The panes share the editor's look: `basicSetup`, the palette, markdown and the line wrapping. The palette gives the left pane `--danger`, as the inline diff does for removed text.
   - The panes come with the first revision on screen. A choice of another revision builds them again, at the same scroll position.
   - The gutters of the panes stop after the last line, while the editor's gutter runs to the bottom. `MergeView` forces each editor to the height of its text.
   - From the review: the notice of a change on disk lived in the hidden editor, so a refused save seemed to do nothing. The notice now brings the editor back in place of the panes, and the panes do not come while it shows. The stored choice stays.
3. The mono toggle (done). View options gets a Font heading, with Default and Mono. Mono shows the content in `--font-mono`, at `--content-width-mono`. `localStorage` keeps the choice. `font.test.ts` tests the stored choice, as `width.test.ts` does for the width.
   - With the width: Mono changes only Default, to `--content-width-mono`, 72ch. Wide and Full keep 80ch and the whole pane: they set `--content-width` on `<html>`, which wins over the class of Mono.
   - Mono is the class `mdame-mono` on `<html>`. The rule `:root.mdame-mono` in `base.css` wins over the `:root` of a theme, so a theme's `--font-content` gives way too.
   - A heading of its own, not a toggle under Show: Show holds what shows or hides. Default and Mono read as the Width choices do.
   - `base.css` sets `--content-width-mono` beside `--content-width`, since the built-in themes set neither.
4. Wide blocks (done). Tables, code blocks, Mermaid diagrams and standalone images grow past the text column, and the text keeps its width. `wide.test.ts` tests the room beside the text: without the outline, beside it, and in a narrow pane.
   - Decided in a design session on 10 November 2026: images grow too, besides the three kinds of the plan. A wide block is centred on the text, and shifts left when it reaches the outline. The outline keeps its place, and blocks stop at it. The spec has the rules.
   - The blocks get no style of their own: `wide.ts` sets three variables on the article, and one CSS rule sizes and moves every wide block. The morph keys each block on its HTML, so a style on a block would make every wide block look changed. A `ResizeObserver` on the article and its pane measures again; the outline measures too, after it moves the column.
   - The variables are registered with `@property` as not inherited, and only the wide blocks inherit them. An inherited variable on the article would restyle each element of the article at each frame of a resize: 370 ms on a dense 1 MB file, as measured for the outline in milestone 10.
   - With the outline beside the column, the room on the right is only the article's padding, 32 px. So in practice a wide block grows to the left. At 1280 px with the sidebar open, the room on the left is 189 px: a table gets 761 px instead of 540.
   - Mermaid draws its SVG at a width of 100%, with its own width as `max-width`, which gives the figure no width of its own to grow to. `renderDiagrams` gives the figure that width, as `--diagram-width`, which only a diagram at the top of the article reads. A diagram in a list or a quote keeps the width of its box: the review found one of 2,280 px in a list item.
   - `markImages` in `view.ts` marks a paragraph that holds only an image, maybe in a link, with `mdame-image`. CSS cannot tell a paragraph with only an image from one with text around it. Nor can `:only-child`, which skips text: the review found a link with a logo and its text marked, and its text ran past the column.
   - The change bar of a grown block sits 18 px left of the block, as for a block in the column. When a measure moves the wide blocks, `placeBars` places the bars again: a block can move while the article keeps its size.
   - Checked in Chrome: an image in a paragraph with text stays in the column, a table narrower than the column does not move, and Full gives no room.
5. The Catppuccin and Minimal themes (done). Catppuccin Latte, Frappé, Macchiato and Mocha, and Minimal Light and Minimal Dark, built in beside Light and Dark. `BUILT_INS` in `themes.rs` lists them, in the order of the menu, and the `web` task copies every file of `web/themes`. `each_built_in_theme_is_listed_and_served` in `tests/themes.rs`, and `contrast.test.ts`, which checks each pair of colours that the screens use, in every built-in theme.
   - Decided in a design session on 10 November 2026: every built-in theme passes the pairs. The three dark Catppuccin flavours passed as they are, as Light and Dark do. Latte failed 15 pairs, Minimal Light 8 and Minimal Dark 3. Each failing colour keeps its hue and saturation, and its lightness moves until each of its pairs passes. Its comment gives the original. The other choices were the palettes as they are, the failing roles taken from Light or Dark, or no Latte and no Minimal Light.
   - Minimal comes in light and dark, as Minimal itself does.
   - The pairs: body and muted text on each background, links, the text of a main button, errors and the added count on their backgrounds, and each code colour on `--code-bg`, at 4.5:1. The change bars and the borders of alerts, at 3:1. Light and Dark passed them all.
   - From the review: inline code takes the colour of its text, so muted text and links on `--code-bg` count too, as in a quote or a link. Minimal Light failed both, and its `--fg-muted` and `--accent` got darker again. `--danger` on `--code-bg` counts too, for the deleted lines of a diff block: both Minimal themes failed it, and their `--danger` moved.
   - From the review: the backgrounds that mdame mixes from the colours of a theme are not in `contrast.test.ts`, and some dark themes give text under 4.5:1 on them. Search matches, `--fg` on 35% of `--warning`: Frappé 3.60:1, Macchiato 3.94, Mocha 4.10, Minimal Dark 4.49. Added text in the diff, `--fg` on 12% then 30% of `--success`: Frappé 3.46, Macchiato 3.84, Mocha 4.08, Latte 4.15, Minimal Dark 4.23. Removed text, with `--danger`: Latte 3.61, Frappé 4.38. Muted text on the focused row of the tree: Minimal Light 3.57, Minimal Dark 4.01, Latte 4.20, Light 4.37. Light and Dark pass the others. Decided by Kamal on 10 November 2026: the themes stay as they are.
   - The roles of Catppuccin come from its style guide: base, mantle for the panes and code blocks, overlay2 at 25% for the selection, blue for links, and its syntax colours. Minimal's come from its variables: bg1, bg2, tx1, tx2, ax1, hl1.
   - `NOTICE` carries the MIT notices of Catppuccin and Minimal. The menu names come from `LABELS` in `theme.ts`; a test checks that each file of `web/themes` has one.
   - Kamal's own Gruvbox themes stay out of the repository, in `~/.config/mdame/themes/`. They passed the same checks after the same kind of change. After the review, `--danger` of Gruvbox Dark Hard was lightened too, for the new pair on `--code-bg`.
6. Paste or drop an image into the editor (done). The image goes in the folder of the file, and `![](<name>)` goes where it lands. `POST /api/image?path=` takes the bytes of the image. `tests/image.rs`: `an_image_is_saved_where_it_is_asked`, `a_taken_name_gets_the_next_number`, `only_an_image_type_is_saved`, `an_image_never_goes_in_a_hidden_folder`, `an_image_outside_the_workspace_is_refused`, `an_image_in_a_missing_folder_is_not_found`, `an_image_over_the_limit_is_refused`. `paste.test.ts` tests the names and the link.
   - Decided in a design session on 10 November 2026: the folder of the file, as VS Code does; a pasted image is named `pasted-<date>-<time>`; the cursor goes between the brackets of the alt text.
   - The server picks the free name: it opens `name.png`, then `name-2.png`, and so on, with `create_new`, so two pastes at once never write over each other. It gives up after 100 names.
   - The limit is 16 MB. A screenshot is a few MB, and the 8 MB of the editor's text did not fit a photo.
   - The rules of `image_name` mirror those of `editable_name`: the whole real path counts, so a link with a plain name into `.claude` is refused too. A hidden folder gets no image at all, since its tree shows only markdown.
   - A paste with text keeps CodeMirror's paste: copying part of a web page brings its images with the text. A drop of an image of another type, such as BMP or HEIC, shows an error: CodeMirror would insert the bytes of the file as text.
   - The error of a failed image shows in the status bar of the editor, as a failed save does.
   - Found by the browser check: a second paste right after the first landed in the empty alt text of the first, as `![![](b.png)](a.png)`, since the cursor waits there. With the cursor in an empty alt text and nothing selected, a new image now goes on the next line. `skipEmptyAlt` in `paste.test.ts`.
   - From the review: only the editor of a markdown file takes images. The links go where the paste was, even when text is typed during the upload. The link escapes each sign and each space of the name, and keeps letters and digits of any script. Markdown and URLs give most signs a meaning: `#` would end the path of the URL, and `:` would make `https:a.png` a remote image, as `&colon;` would. The review found these one by one.
   - From the review: `/api/image` needs an `image/*` type, which a form cannot send, as the JSON of the other routes. A path that ends in `/.` is refused: `Path` drops the `.`, so the check of the type saw the name of the folder, such as `pics.png`. `an_image_needs_an_image_type`, and two cases in `only_an_image_type_is_saved`.
7. The print stylesheet (done). Ctrl+P prints the whole file alone, without the sidebar, the status bar, the outline, the change bars and the copy buttons. `print.css`. No test: CSS only, so the browser check and the manual checklist cover it.
   - Paper always takes the built-in Light theme, whatever the screen shows: light text of a dark theme would be faint on white paper, and browsers leave out backgrounds when they print. `index.html` loads `light.css` once more, last, for print, and a user or built-in theme other than Light and Dark loads for the screen only.
   - On screen the content scrolls inside its pane, which would print only the part in view: on paper, the page, the frame and the pane grow to the whole file.
   - The page gives the width: the column takes it, without the outline's margins, and the wide blocks lose their shift. A long code line wraps, and a block is not cut across two pages when it fits on one.
   - In the editor, the preview prints. With the preview hidden, or in diff mode, the text prints: CodeMirror draws all its lines for a print, on `beforeprint`. The review found it; the first version said that the text printed in part.
   - A Mermaid diagram prints in the theme it was drawn in, as on screen: from a dark theme, it prints dark. The browser prints before an async redraw could end. Tried and dropped: an inversion of the dark drawing on paper (`filter: invert(1) hue-rotate(180deg)`). Kamal did not like it: who minds can pick a light theme before printing. The README says so.
   - Found by the check, a print to PDF from Catppuccin Mocha: the wide blocks kept their shift, and were cut at the left edge of the page. On paper, the room of the wide blocks is now 0, as with Full.
   - Found by the check on 11 November 2026, a print of the text with the preview hidden. In Firefox, the line numbers missed their lines. In Chrome, the last line was cut. CodeMirror sizes the line numbers on screen, on `beforeprint`, so paper now leaves them out. A print from the editor with the focus also showed the focus frame, the cursor and the band of the current line: they stay off paper too. A text longer than a page lost its end in Chrome: the flex boxes and the scroll box of CodeMirror kept the height that they had before the page breaks. On paper, they are plain blocks.
   - Firefox printed a blank second page after the text of the editor, then stopped, with the LanguageTool extension on or off. The only element found below the text was the toolbar of LanguageTool.
   - Found by the check on 11 November 2026, in Firefox: the labels of the dark diagram printed dark grey on its dark boxes. Firefox darkens light text for white paper. The diagram now prints with `print-color-adjust: exact`.
8. Word count and reading time in the status bar (done). The view of a markdown file shows "1,234 words · 6 min" after its time, at 200 words a minute, and at least a minute. `words.test.ts`: `words are counted without punctuation, numbers included`, `words are counted in a script with no spaces`, `the label gives the words and the reading time, at least a minute`.
   - Decided with Kamal on 10 November 2026: the rendered text counts, without code blocks and diagrams. The source would count the URLs of links and the marks of markdown.
   - `Intl.Segmenter` finds the words, so a text in Chinese or Thai, with no spaces, counts too. Punctuation does not count, and numbers do.
   - Markdown only: other types render as code, or as a table of data. The editor shows no count: its status bar is rebuilt at each keystroke. A file too large to show gets no count: its article holds only the notice. The review found it.
   - The count runs at each render, and at each live update of the file.
9. Version 0.2.0 (done). `Cargo.toml` says 0.2.0, and the section of 0.2.0 in `CHANGELOG.md` has the date of 11 November 2026, the day of the release. The README calls 0.2.0 an early release. `dist plan --tag=v0.2.0` takes the title and the notes of the release from that section.
   - Then checks 1 to 8 of the manual checklist, the merge into `main`, and the release: Kamal pushes `main` and the tag `v0.2.0`, and runs `cargo publish`. Then checks 9 and 10, and the Show HN.
   - Checked on 10 November 2026: the release job of dist works with GitHub's immutable releases. Immutable releases freeze the assets of a release once it is published. The `host` job creates the release with one `gh release create … artifacts/*`, and gh creates a draft, uploads the archives, and then publishes it. The jobs after it push the formula to the tap and download the archives, so none changes the release.
   - Done on 11 November 2026: mdame 0.2.0 is on GitHub, in the tap and on crates.io. The push of the branch for CI also pushed the tag, since Kamal's git config sets `push.followTags`. The release run was cancelled during its builds and the tag deleted. The tag went out again after CI passed on the branch and on `main`.

Review, on 10 November 2026: one pass of `/simplify`, then 9 rounds of a code reviewer and a security reviewer, until a round found no blocker and no should-fix. The rounds found 19 should-fix findings, all fixed: the items above give them, under "From the review". Some reviewers checked the layout in a headless Chromium. Left for later: the contrast of the mixed backgrounds, and the nits, under Open points.

### Manual checklist

Run by hand on 10 and 11 November 2026: checks 1 to 8 passed. Item 7 gives the fixes that check 7 found. These checks cover what no test covers: the keys, the layouts and the paper in Chrome and Firefox, the paste and the drop of a real browser, and the release as a user gets it. Run mdame with `cargo run --release -- -p 4996 <folder>`, in a window about 1280 px wide, and reload each open tab after a rebuild. A change on disk comes from a terminal, not from mdame's editor. The test folder holds:

- `a.md`, with three `##` headings, a few paragraphs, a table of 10 columns, a code line of 200 characters, a Mermaid flowchart of 8 nodes in a row, the image `wide.png` alone in a paragraph, and the image `small.png` inside a sentence;
- `wide.png`, 1,200 px wide, and `small.png`, 32 px wide;
- `docs/b.md` and `docs/sub/c.md`;
- `.notes/n.md`, and `data.json`;
- `photo.jpg` and `pic.bmp`, to drop from the file manager.

Sidebar tree:

1. Open `a.md`, press `/`, then ↓: the row of `a.md` gets a ring. ↓ again: the next row gets a grey background. ↑ and ↓ move between the rows, and stop at the first and the last. On `docs`, → opens it, and → again moves to `docs/sub`, since folders come first. ← moves back to `docs`, and ← again closes it. Enter on a file opens it. Click empty space in the sidebar, then press ↓: the row of the current file gets the focus. Alt+← goes back in the history. `?` shows the group Sidebar tree, with the arrows as icons.

Revisions:

2. Edit `a.md` and save it twice, with a change each time. Press `h`, then the Side by side button in the header of the revisions panel: the revision shows on the left and the text on the right, with the colours of the inline diff, and neither pane takes typing. Choose the other revision: the panes show it, at the same scroll position. Change `a.md` on disk: the right pane shows the change. Reload the page and press `h`: the panes come back. Press the button again, type a word, switch to side by side and back, click in the text, and press Ctrl+Z: the word goes.

View options:

3. Choose Font: Mono. The text of `a.md` shows in IBM Plex Mono, in a wider column. Choose Width: Wide, then Full: the column grows each time. Reload: Mono stays. Open the editor: the preview shows Mono too. Choose Font: Default and Width: Default.
4. The theme list holds Light, Dark, Catppuccin Latte, Frappé, Macchiato and Mocha, then Minimal Light and Minimal Dark. In each, on `a.md` after a change on disk: the text, the links, the code and the change bars read well, and so does the diff of the editor.

Wide blocks:

5. With the sidebar open and the outline beside the column: the table, the code block, the diagram and `wide.png` grow past the column, mostly to the left, and stop before the outline. The text keeps its width, and `small.png` stays in its sentence. Hide the outline in View options: the blocks centre on the text. Narrow the window: the blocks shrink back, and the table scrolls inside. With Width: Full and the outline hidden, no block grows. Add a column to the table on disk: its change bar sits at the left of the grown table.

Editor:

6. In the editor of `a.md`, take a screenshot to the clipboard and paste it: `pasted-<date>-<time>.png` shows beside `a.md` in the tree, and `![](pasted-….png)` lands at the cursor, with the cursor between the brackets. Paste again at once: the second link goes on the next line. Drop `photo.jpg` twice: `![](photo.jpg)` and `![](photo-2.jpg)`. The preview shows the three images. Drop `pic.bmp`: the status bar says "mdame saves PNG, JPEG, GIF, WebP and SVG images", and the text stays as it was. Copy part of a web page with an image in it, and paste it: the text comes, and no image file. In the editor of `.notes/n.md`, paste the screenshot: the status bar says that mdame saves no image in a hidden folder. In the editor of `data.json`, paste it: nothing happens.

Print and word count:

7. Pick Catppuccin Mocha, reload the page, and print `a.md` to a PDF: the PDF shows the whole file in the Light theme, without the sidebar, the status bar, the outline, the change bars or the copy buttons. The table and the code fit the width of the page, and the left edge cuts nothing. The diagram keeps its dark colours, and its labels read well. In the editor, the print shows the preview. Hide the preview, click in the text, and print. The print shows the whole text, without line numbers, cursor or focus frame.
8. The status bar of `a.md` shows its words and its reading time, such as "312 words · 2 min". Add a paragraph on disk: the count grows. The status bar of the editor and that of `data.json` show no count.

Release, after 0.2.0 is published:

9. CI runs for the push of `main`, and the job "Check release" passes on its Linux and macOS runners. The release job passes, and GitHub shows the release of 0.2.0 as immutable, with the notes of its section in `CHANGELOG.md`.
10. `brew upgrade mdame` on Linux and on the Mac, `mise use -g github:KamalF/mdame@0.2.0`, and `cargo install --locked mdame` each give a mdame whose `--version` is 0.2.0, and that opens a folder.

Run on 11 November 2026, after the release: checks 9 and 10 pass. Kamal ran them with the runbook `~/dev/claude/runbooks/2026-11-11-mdame-release-0.2.0.md`. The first CI run of `main` failed a test on the macOS runner, and a rerun of the job passed: see Open points.

## Public repository and crate

Decided on 29 October 2026, before milestone 8:

- The repository goes public on GitHub as `KamalF/mdame`, with `main` only. The `backup/*` branches stay local.
- Every commit uses the GitHub noreply address, `8170277+KamalF@users.noreply.github.com`. `git filter-repo` rewrote the history before the first push, so the hashes of older commits changed.
- crates.io gets the current code as `mdame` 0.0.1, to hold the name. 0.1.0 stays for the release.
- The package holds `src/`, `web/dist/`, `LICENSE` and `README.md` only. `LICENSE` now carries the notices of Lucide and Feather.
- `mise run web` writes `web/dist/THIRD-PARTY-LICENSES.txt`, with the licence texts of the 111 npm packages in the bundle: MIT, ISC, BSD-3-Clause, Apache-2.0, EPL-2.0 (elkjs, through Mermaid) and others. It comes before the push, since the crate's 0.0.1 is permanent.

Done on 29 October 2026: https://github.com/KamalF/mdame is public, and crates.io has `mdame` 0.0.1.

## Experiment: notify-debouncer-full 0.8, before 0.2.1

Decided on 11 November 2026: a release 0.2.1 of fixes comes before 0.3.0. This experiment decides whether 0.2.1 also takes the two known issues of live updates on macOS: a folder delete, and a tab that follows a renamed file. It runs in a session of its own, on the branch `debouncer-0.8`, which is not merged as it is.

The question: does notify-debouncer-full 0.8.0-rc.3, with notify 9.0.0-rc.8, fix the folder delete and the flaky `changed` before `created` on macOS, with no batching of mdame's own? Two entries of their changelogs point that way. notify-debouncer-full 0.8.0-rc.2: "emit `remove` events even if a file was created and then removed (because macOS repeats the "create" event)". notify 9.0.0-rc.1: "Fixed ordering where `FsEventWatcher` emitted `Remove` events non-terminally".

Steps, one commit each on the branch:

1. The baseline, on 0.7. `folder_delete_is_one_removal` runs on macOS too, and `same` in `tests/watch.rs` drops its tolerance of a `changed` before a `created`. A temporary job in `ci.yml` runs `cargo test --test watch` 10 times on `macos-latest`, as a matrix with `fail-fast: false`. Count the failures of each test.
2. The upgrade. `notify-debouncer-full = "0.8.0-rc.3"`, and `rust-version = "1.91"`, which 0.8 needs. `src/watch.rs` follows the changes of the API. fmt, clippy and the tests pass on Linux. Then the same 10 runs on macOS.
3. The rename on macOS. mdame keeps no cache of file ids, so FSEvents gives a rename as `removed` and `created`, and the tab loses the file. `renames_are_paired` shows whether 0.8 changes that. No change is expected.
4. The start time on Linux. A scratch program in `target/review` times `mdame::watch::start` on 15,000 folders until the first `resync`, with 0.7 and then 0.8. Milestone 10 measured 12 s with 0.7, a known issue of the README. 0.8 says that it no longer watches in quadratic time.
5. On the Mac, through a runbook, since `ssh sachamac` hangs from the sandbox: the watcher tests once. Then by hand, with mdame from the branch: delete a folder in the terminal, and the tree drops it without a reload.

The results go here: the failures of each test out of 10 runs, with 0.7 and with 0.8; the start time on 15,000 folders; the size of the change to `src/watch.rs`.

The decision:

- If 0.8 fixes the folder delete and the flake: decide whether 0.2.1 ships a release candidate of notify-debouncer-full, or waits for 0.8.0.
- If it does not: the fix is the batching of mdame's own on macOS, from the first open point, in 0.3.0.
- Either way, the rename on macOS needs its own work, in 0.3.0.

### Results, 11 November 2026

0.8 fixes the folder delete. With one more line in `src/watch.rs` (step 2b, below), it also removes the `changed` before `created`.

The failures of each test, in runs of `cargo test --test watch` on `macos-latest`, one runner for each run:

| Test | 0.7, 10 runs | 0.8, 10 runs | 0.8 and step 2b, 20 runs |
| --- | --- | --- | --- |
| `folder_delete_is_one_removal` | 10 | 0 | 0 |
| `delete_then_create_is_removed_and_created` | 1 | 10 | 0 |
| `folder_deleted_then_created_is_removed_and_created` | 0 | 10 | 0 |
| `a_folder_created_again_stays_watched` | 0 | 10 | 0 |
| `save_through_a_temporary_file_creates_it` | 0 | 0 | 1 |
| The 20 other tests | 0 | 0 | 0 |

- Step 2b, added during the experiment. 0.8 no longer drops the removal of a path that is created again right after. The disk check found the path there, so the removal gave `changed`, before the `created`. Now a removal of a path that is on disk gives `created`, and `push` merges it with the `created` of the creation.
- The new failure, in 1 run of 20: the temporary file got `removed` twice, then `a.md` got `created`. FSEvents probably sent the flags of the temporary file in two batches, and `push` merges events only within a batch. For a tab, it is a second removal of a path that is gone.
- The rename (step 3): `renames_are_paired` passed in each run, with `removed` and `created` on macOS. 0.8 changes nothing there.
- The start time on Linux (step 4), with a release build, on 15,000 folders, until `wait_started` returns: 11.3 s with 0.7, and 0.77 s with 0.8. Three runs of each.
- On sachamac, the Intel Mac (step 5). With 0.8, 22 of the 25 watcher tests passed, the folder delete among them. The 3 failures were those of the table. With step 2b, all 25 passed, in 2 runs. By hand, with mdame from the branch, two folder deletes in the terminal left the tree without a reload: a folder made before mdame started, and a folder created and deleted right after.
- The size of the change: `src/watch.rs` needs no change for the API of 0.8, and one line for step 2b. `rust-version` goes from 1.89 to 1.91.
- A cost: notify 9 brings `xxhash-rust`, under BSL-1.0, which `about.toml` does not accept. `mise run licenses` fails, so CI fails on Linux.

Decided on 11 November 2026, after the results:

- 0.2.1 ships notify-debouncer-full 0.8.0-rc.3, with step 2b. It does not wait for 0.8.0: release candidates of 0.8 have come out since April 2026, with no date for 0.8.0.
- `about.toml` accepts BSL-1.0, for `xxhash-rust`. It is a permissive licence, as MIT is.
- On macOS, the watcher tests accept a repeated `removed` of a path. `push` still merges events only within a batch: the extra removal costs a tab nothing.

## Milestone 13: fixes for 0.2.1

Decided on 11 November 2026, before the milestone started. `docs/SPEC.md` holds the scope: milestone 13 in the build order.

- Milestone 13 takes the candidates of 0.2.1, and releases 0.2.1. Handoff and keys become milestone 14, released as 0.3.0.
- The branch `m13-fixes` starts from `main`. It takes the code of the debouncer experiment in a new order, so that CI passes at each commit, without the temporary job of CI.
- comrak 0.59 is already on `main`: a crafted table of 256 KB took 72 s to render with 0.56, and takes 2 s. It gets a line in the changelog only.
- The `test do` block of the Homebrew formula leaves 0.2.1: the formula template of dist 0.33.1 has no `test do` block, and no setting for one.

Rules, as test names, by commit. The names are a first guess, which each commit settles. Each commit also updates the README and the spec where they describe what it changes. Done when: the watcher tests pass on the macOS runner of CI in each run of the branch, with no rerun. `brew upgrade` gives a working 0.2.1 on Linux and macOS.

1. notify-debouncer-full 0.8.0-rc.3 (done). `rust-version` goes to 1.91, and `about.toml` accepts BSL-1.0, for `xxhash-rust`. The texts that give 12 s on 15,000 folders change: the comment of `forward` in `src/watch.rs`, the spec and the README. The README drops the slow start on Linux from its known issues.
   - `src/watch.rs` needs no change for the API of 0.8. On macOS, the tolerance of `same` in `tests/watch.rs` still covers the `changed` before a `created` that 0.8 gives, until commits 2 and 3.
   - The README's Install now asks for Rust 1.91.
2. On macOS, a removal of a path that is on disk gives `created` (done): step 2b of the experiment. `on_fsevents_the_disk_gives_the_kind_of_an_event`, `on_fsevents_the_flags_of_a_path_give_one_event`.
   - 0.8 no longer drops the removal of a path that is created again right after. The disk check found the path there, so the removal gave `changed`, before the `created`. Now `push` merges the two `created` of the path.
3. The watcher tests run on macOS as on Linux (done). `folder_delete_is_one_removal` runs on macOS too. `same` drops its tolerance of a `changed` before a `created`, and accepts a repeated `removed` of a path on macOS. The README drops the folder delete from its known issues.
   - The repeated `removed`: in 1 of 20 runs of the experiment, the temporary file of `save_through_a_temporary_file_creates_it` got `removed` twice. FSEvents probably reported its flags in two batches, and `push` merges events only within a batch. For a tab, it is a second removal of a path that is gone.
4. The watcher follows no symlink (done). `is_dir()` in `changed_by` and `exists()` in `watch_folders` take `symlink_metadata()`, as the disk check does: a link to a hung mount would block the watcher. `only_folders_and_ignore_files_change_the_shown_folders` gets a link to a folder.
   - A link to a folder no longer makes the watcher walk again: the walk does not follow links, so the link changes no shown folder.
   - `unwatch` now also runs for a shown folder that a link replaced. notify reads no path there: it looks the folder up in its own watches.
5. A write to a `.gitignore` or `.ignore` reloads the tree (done). A tab got `changed` for it, which reloads the tree only under the date sort, so the folders that it hid stayed in the tree. "react reloads the tree after a change to an ignore file", in `web/src/live.test.ts`.
   - The tab tells an ignore file by its name. The watcher already walked again after such a change: only the tab missed it.
   - It also covers the files that a change hides, not only the folders.
6. Ctrl+S with no edit writes nothing (done). A save writes the more common line break of the file on each line, so an unedited save rewrote a file with mixed line breaks. The Save button does the same as Ctrl+S.
   - Overwrite and Recreate still write: they call `write`, which `save` now calls only when the text has unsaved edits. Overwrite after an undo back to the saved text must still write it over the file on disk.
   - No unit test: the editor needs a browser. The manual checklist covers it.
7. A `changed` during the mount of the editor is not lost (done). The page checked the disk only for an editor already open, so a change between the read of the file and the end of the mount gave a 412 at the next save.
   - The page asks for a disk check when the address names the editor, also while the editor mounts. A check asked for during a mount runs once the editor is open. If the file did not change, the check finds the same version and does nothing.
   - The same holds for the check after a reconnection.
   - No unit test: the race needs a browser, and a change at the right moment.
8. The editor follows a rename of its file, as the view does (done). It showed "This file was deleted on disk." "movedTo follows a rename away from the file, not onto it", in `web/src/live.test.ts`.
   - Decided by Kamal on 11 November 2026, in a design session: the editor renames in place. It keeps its text, its unsaved edits, its undo history and its cursor. The address, the status bar, the preview and the paste of images take the new name. The other choice reopened the editor on the new name: less code, but the undo history and the cursor were lost.
   - Diff mode closes: the revisions stay under the old name in `.mdame/history`, so the panel would list those of the old name. The version last seen follows the rename, as it does for the view.
   - As for the view, the page first asks whether the old name is still there: an editor that saves through a backup renames the file away, then writes it again. If it is, the editor stays on it and checks the disk.
   - After a rename, closing the editor shows the view of the new name: going back would show the old name, which is gone.
   - While the discard dialog of a Back is open, the address names the next page: it stays, and only the editor follows.
   - On macOS, a rename still gives `removed` and `created`, so the editor shows the notice: the known issue of milestone 15.
   - `live.movedTo` holds the rule of a move, for `react` and the editor. No unit test for the editor itself: it needs a browser. The manual checklist covers it.
9. A failed state check after a reconnection is tried again (done). The page held its requests until the socket closed again, which could be never.
   - With the backoff of the socket: 500 ms, doubling up to 10 s. Once the socket closes, the next reconnection checks again, and the retries of the old socket stop.
   - No unit test: `main.ts` needs a browser.
10. The stored theme shows from the first paint (done). `main.js` applied it, after the page may have painted in the system's theme. `every_script_of_the_page_is_served`, in `tests/assets.rs`.
   - Decided by Kamal on 11 November 2026, in a design session: a classic script, `boot.js`, in `<head>`. The other choices: the same script without `document.write`, which leaves Catppuccin, Minimal and user themes to flash, or no fix in 0.2.1.
   - `boot.js` writes the links of the two built-ins, with the media of the stored theme, and the link of another theme, through `document.write`. Before its first paint, the browser waits for a link that the parser inserted, if its media matches then. It does not wait for a link that a script appends, or whose media changes later. A first version kept the built-in links in `index.html` and changed their media: with Light chosen on a dark system, the page painted before `light.css` came.
   - `stylesheets.ts` holds the code of the links, for `boot.ts` and for the menu, which `theme.ts` keeps. Bun builds `boot.ts` on its own, as an IIFE: a classic script may hold no `import`.
   - Checked in headless Chromium, on `web/dist` served with theme files 400 ms late: the first paint came after the stylesheet of the shown theme, for Catppuccin Mocha, Dark and Light against the other system scheme, and System. A deleted theme gave the system's theme.
11. Copy content works in Safari (done). It fetches the file before it writes to the clipboard, and Safari may refuse a write that comes after the click's turn. The failure tooltip blamed localhost on a secure page too.
   - When the text comes from a promise, the button writes a `ClipboardItem` that holds the promise, during the click's turn. Chrome, Firefox from 127 and Safari from 13.1 take one. Without `ClipboardItem`, the button keeps `writeText`.
   - On a secure page, a failure now says "Copy failed". Only a page that is not secure, such as one on a LAN address, names localhost.
   - Checked by hand, in the manual checklist: Copy content in Chrome, Firefox and Safari.
12. `CHANGELOG.md` and version 0.2.1 (done). `Cargo.toml` says 0.2.1, and the section of 0.2.1 in `CHANGELOG.md` has the date of 12 November 2026, the day of the release. The README calls 0.2.1 an early release.
   - Then the review, the manual checklist, in Safari too, the merge into `main`, and the release: Kamal pushes `main` and the tag `v0.2.1`, and runs `cargo publish`.
   - Done on 12 November 2026: mdame 0.2.1 is on GitHub, in the tap and on crates.io.

Review, on 11 November 2026: one pass of `/simplify`, then 2 rounds of a code reviewer and a security reviewer. The second round found no blocker and no should-fix. The first round found 1 should-fix, which is fixed: Esc and Back read the path of the editor before the discard dialog, so a rename during the dialog left them on the old name. The pass of `/simplify` and the nits gave these other fixes:

- A save through a backup gets one disk check, not two.
- A rename in diff mode leaves the focus where it is.
- A theme chosen in the menu shows no flash of the system's theme.
- `mise run dev` rebuilds `boot.js` too.

Left for later: the findings under Open points.

### Manual checklist

Run on 11 and 12 November 2026, before the merge: checks 1 to 7 pass. Claude ran checks 1 to 4 in the headless Chrome of agent-browser, on the release build, and made the changes on disk. Kamal ran checks 5 and 6 in Chrome and Firefox, and Claude ran the print of check 5. On 12 November, Kamal ran the Safari parts of checks 6 and 7 on sachamac, with the runbook `~/dev/claude/runbooks/2026-11-11-mdame-m13-safari.md`. Notes:

- 1: three steps of the first text were wrong, and are fixed below. vim refuses `nobackupcopy`, since `backupcopy` takes a value. In the editor, `h` types a letter, so the Revisions button opens diff mode. After Ctrl+Z, the text matches the disk, so Ctrl+S writes nothing: the word is typed again first.
- 4: a wrapper around `fetch` in the page refused `/api/state`, in place of the request blocking of DevTools. The token file kept the cookie valid across the restart. After the unblock, the next state check passed in 1.8 s, and the editor opened with no second click.
- 6 and 7, in Safari: `pbpaste` over ssh read the clipboard of the Mac. Check 7 also reloaded the page after each of two themes, Catppuccin Mocha and Light: no white page came first.

These checks cover what no test covers: the editor, the theme and the clipboard in real browsers, Safari among them, and the release as a user gets it. Run mdame with `cargo run --release -- -p 4996 <folder>`, and reload each open tab after a rebuild. A change on disk comes from a terminal, not from mdame's editor. The test folder holds `a.md`, `docs/b.md`, and `mixed.md`, whose lines end in `\n` and in `\r\n`.

Editor:

1. On Linux, open `a.md` in the editor and type a word, without saving. In a terminal, `mv a.md a2.md`: the address and the status bar name `a2.md`, the unsaved dot stays, and Ctrl+Z removes the word. Type it again: Ctrl+S writes `a2.md`. Open diff mode with the Revisions button, then `mv a2.md a.md`: diff mode closes, and the editor names `a.md`. In vim, with `:set nobackup writebackup backupcopy=no`, save `a.md`: the editor stays on `a.md`, and shows the change. Esc shows the view of `a.md`. Press `e`, type a word and press Esc. While the dialog asks, `mv a.md a2.md`: Discard shows the view of `a2.md`.
2. Open `mixed.md` in the editor and press Ctrl+S, then the Save button: `sha256sum mixed.md` gives the same sum before and after, and the revisions panel lists no new revision.

Tree and connection:

3. Add a line `docs/` to `.gitignore` in a terminal: `docs` leaves the tree, without a reload. Remove the line: `docs` comes back.
4. In Chrome's DevTools, under Network request blocking, block `/api/state`. Stop mdame and start it again: the page says "Try again once mdame is back" when you click Edit. Unblock `/api/state`: within 10 s, Edit works again, without a reload.

Theme and clipboard:

5. Choose Catppuccin Mocha with the system in light mode, and reload the page five times: no reload shows a white page first. Choose Light with the system in dark mode, and do the same. Print `a.md`: the paper shows the Light theme.
6. Copy content and Copy path, in Chrome, Firefox and Safari: each pastes the text of `a.md`, or its path, into a terminal.

Safari, on the Mac:

7. Open `a.md`, change it on disk, edit it and save it, and choose two themes. Each works as in Chrome. Delete a folder in the terminal: the tree drops it, without a reload.

Release, after 0.2.1 is published:

8. CI runs for the push of `main`: the watcher tests pass on the macOS runner, and the job "Check release" passes on its Linux and macOS runners. The release job passes, and GitHub shows the release of 0.2.1 with the notes of its section in `CHANGELOG.md`.
9. `brew upgrade mdame` on Linux and on the Mac, `mise use -g github:KamalF/mdame@0.2.1`, and `cargo install --locked mdame` each give a mdame whose `--version` is 0.2.1, and that opens a folder.

Run on 12 November 2026, after the release: checks 8 and 9 pass. Kamal ran them with the runbook `~/dev/claude/runbooks/2026-11-12-mdame-release-0.2.1.md`. The milestone is done: CI passed at the first attempt in each run of the branch and of `main`, the watcher tests on the macOS runner among them.

## Milestone 14: performance

Decided on 12 November 2026. Kamal asked for the open points of medium and large impact on performance, done without him. Claude decides the design of each fix, and records the decisions here. `docs/SPEC.md` holds the scope: milestone 14 in the build order. Handoff and keys become milestone 15.

- The branch `m14-performance` starts from `main`, after the release of 0.2.1.
- Kamal decides at the end whether the milestone releases 0.2.2. Decided on 12 November 2026, after the manual checklist: it does.
- The small fixes come first, then the morph and the virtual tree. The refetch of the tree and the search panel come after the virtual tree, which may fix them.

The measures come from a harness in `target/review/perf`, outside git, as in milestone 10. A small crate serves a folder with the router of the library. A headless Chromium 156 runs in the same command, and a Bun script drives it over the DevTools protocol. The script sums the long animation frames of each action, and the CPU profiler gives the time of each function. The folders are a shallow copy of `mdn/content` at `fd6a5b07`, and two generated files: `dense.md`, 1 MB of headings, lists, tables, links, code and raw HTML, and `changelog.md`, 195 KB. The machine had a load average of about 8 on 16 cores. So the times are several times those of milestone 10: compare only the measures before and after a fix.

Before the milestone:

| Action | Measure |
| --- | --- |
| Open `dense.md` | 18.3 s of long frames |
| Append a paragraph to `dense.md` | 2.9 s, of which the word count takes 0.5 s |
| Append a line to `changelog.md` | 0.44 s |
| Scroll the view of `dense.md` | 58 ms per frame, of which `spy()` takes 26 ms |
| Scroll the editor of `dense.md`, with its preview | 718 ms per frame, of which the scroll sync takes about 600 ms |
| Type in the editor of a text over 1 MB | 4 requests to `/api/render`, 4.7 MB in all, only to get the notice |
| Open `web/api` in the tree: 1,277 rows | 138 ms |
| A refetch of the tree that changes only times | 232 ms |
| Drag the sidebar with `web/api` open | 28 to 33 fps |
| Open a search result with `web/api` open | 350 to 390 ms of long frames |

Fixes, by commit. Each commit gives its measure after the fix, and updates the README and the spec where they describe what it changes. Done when: each fix has its measure, and the manual checklist on Kamal's machine confirms them.

1. The preview of a text over 1 MB sends no request: it shows the notice itself (done). "overRenderLimit counts bytes, not characters", in `web/src/preview.test.ts`.
   - The page counts the bytes in UTF-8, as the server does. A text over the limit in UTF-16 units, or under a third of it, needs no count.
   - Measure: typing past 1 MB sends no request, instead of 4 requests and 4.7 MB. An undo back under 1 MB renders the preview again.
2. The word count runs after the paint (done). No unit test: the order of paint and count needs a browser, and the harness checked it.
   - The count runs in a task after the next paint. A live update keeps the last count of the same file on screen until then, so the count does not blink. Another file shows its count once counted.
   - Measure: the frame of an update of `dense.md` loses the count, 0.49 s in the profile. The count then blocks a frame of its own. `prose()` takes 0.38 s of it, and the segmenter only 0.1 s.
   - After commit 5, a second commit counts only the blocks that changed (done). Each top-level node of the article keeps its count, and the morph drops the count of each node that it changes in place. The sum equals the count of the whole text: `prose()` joins the text nodes with a space, so no word spans two blocks. In the harness, the label matched a count of the whole text after an open and after two updates, on `dense.md` and on a file with diagrams. The frame of the count after an update of `dense.md` takes 0.38 s instead of 0.85 s.
   - The error of a failed diagram no longer counts. It counted only once the diagram failed, so the count of a file with a failed diagram changed at its first update.
3. The outline finds the heading in view from positions that it reads once per layout (done). No unit test: the positions need a browser. The harness compared the highlighted entry with the one that the boxes give, at 40 scroll positions, before and after a resize of the window: all 80 matched.
   - `layoutOutline` reads the top of each heading after its writes, and `spy` compares the scroll position with these tops. The outline's `ResizeObserver` already runs `layoutOutline` when the article changes size: an image that loads, a `<details>` that opens, a new width.
   - `spy` writes only the two links that change. It wrote `aria-current` to each link at each frame: 4,274 links on `dense.md`.
   - Measure, scrolling the view of `dense.md`: `spy` takes 0.2 ms per frame instead of 26 ms, and a frame 30 ms instead of 58 ms.
4. The scroll sync reads the positions of the preview's blocks once per render or resize (done). No unit test: the positions need a browser. In the harness, six editor positions, before and after a resize of the window, moved the preview to the same places as before the fix.
   - A `ResizeObserver` on the preview and its article drops the positions when the width of the preview or its scroll height changed: an image that loads, a `<details>` that opens, a new width. A render reads the positions after it changes the article, so its own resize keeps them.
   - The table keeps the editor's number of lines from its last read, until the next render: typing adds lines, and a render follows each typing pause.
   - Measure, in the editor of `dense.md` with its preview: a scroll frame of the editor takes 78 ms instead of 718 ms, and of the preview 60 ms instead of 647 ms. Most of what remains is CodeMirror's own work on 1 MB of text.
5. An update of the view highlights and draws only the blocks that changed (done). No unit test: the morph needs a browser. In the harness, 7 kinds of edit to a file with code, three diagrams and a `<details>` each left the same article as a fresh open: an append, a line at the top, code in the middle, blank lines only, text between two diagrams, a deleted block, a changed diagram. The open `<details>` stayed open, and the diagrams kept distinct ids.
   - `articleFor` keeps the key of each top-level node, from the server's HTML. `prepare` compares the keys of the new article with those of the article on screen, and highlights and draws only the blocks between the unchanged start and end. The keys of the article on screen no longer come from its highlighted nodes.
   - The keys are taken before the images get their version: each live event changes it, so each block with an image differed at each update. Found by the review.
   - Each use of a cached drawing gets ids of its own. The cache keeps the id that the drawing was drawn with, and each use replaces it with a new one. The copy numbers go: with only the changed blocks drawn, a new copy of a diagram above an unchanged copy took copy 1, and the ids of the copy on screen. Found by the review.
   - After a change of theme, the next update draws every diagram again, as each update did before the milestone: a file shows its diagrams in one theme. Found by the review.
   - The harness checked the three: an append to a file with an image keeps every block above it; a copy of a diagram pasted above it gets ids of its own; after a change to the dark theme, an edit next to one diagram draws both again, and the next edit keeps them.
   - Each node on screen pairs with the node of the same index in the server's HTML. A failed diagram now wraps its code block and its error in one block, instead of adding the error after it.
   - `copyLines` pairs the elements that have a line number: a diagram on screen pairs with its code block in the new article.
   - Measure, appending a paragraph to `dense.md`: the update blocks the tab 1.6 s instead of 2.0 s. `morphInto` takes 0.24 s instead of 0.48 s, and the highlighting of 2,000 code blocks no longer runs. Appending a line to `changelog.md`: 335 ms instead of about 410 ms. What remains is mostly the parse of the new HTML and one layout of the page.
6. A virtual tree, which builds only the rows in view (done). "treeRows lists the rows top to bottom, with the open folders' rows under them", "rowsInView covers the view and 10 rows past each edge, within the list", in `web/src/sidebar.test.ts`.
   - The tree keeps its rows as a flat list, and builds the rows in view, 10 past each edge, and the focused row. Each row is placed at its index times 26 px, in a list as high as all the rows. A scroll or a resize of the sidebar builds the rows that come into view. A row on screen stays, so that it keeps the focus, and is placed and updated again: its index, its chevron and its `aria-current` can change.
   - The focused row stays when the view scrolls away from it, so that the arrow keys still move from it. An arrow key to a row out of view builds that row, and the focus scrolls it into view.
   - The list is flat, so each row gives screen readers its depth and its place among its siblings: `aria-level`, `aria-setsize` and `aria-posinset`. The nested lists gave the same.
   - A click on a folder renders the tree again: with only the rows in view, it costs a few milliseconds. `select` opens the folders of the current file the same way.
   - The filter's results are not virtual: 100 at most.
   - `content-visibility` on the rows, from milestone 10, goes.
   - The browser's find in page no longer finds the rows out of view. The filter finds files by name.
   - The harness checked, on `mdn/content` with `web/api` open: the last row shows at the bottom of the scroll; 60 ↓ from `web/api` move the focus through 60 rows, in view; after a scroll away, ↓ moves from the focused row; → opens a folder and moves into it, ← moves back and closes it; a link to a deep file opens its folders, and ↓ in the sidebar focuses its row, marked current; the filter shows 100 results, and Esc brings the tree back.
   - Measure, with `web/api` open: the page holds 585 elements instead of 20,473. Opening `web/api` gives no long frame, instead of 138 ms, and a click on a file in it none, instead of 72 ms. A drag of the sidebar runs at 60 fps instead of 28 to 33. A refetch that changes only times takes 68 ms instead of 232 ms.
7. A refetch of the tree renders only when what the tree draws changed: dropped. With the virtual tree, the render takes 2.4 ms of the 64 ms of a refetch. The rest is the parse of `/api/tree`, the sort and the list of files, which a refetch needs anyway.
8. The opening of a search result: the virtual tree fixed it. With `web/api` open, it takes 110 ms of long frames instead of 350 to 390 ms, and what remains is the view of the file that opens. The time went to the style of 20,000 elements, when the panel's modal dialog closed.
9. Release 0.2.2 (done). `Cargo.toml` says 0.2.2, and the section of 0.2.2 in `CHANGELOG.md` has the date of 12 November 2026. The README calls 0.2.2 an early release.
   - Then Kamal pushes the branch, merges its pull request once CI passes, tags `v0.2.2` on `main`, and runs `cargo publish`, with the runbook `~/dev/claude/runbooks/2026-11-12-mdame-release-0.2.2.md`.
   - Done on 12 November 2026: mdame 0.2.2 is on GitHub, in the tap and on crates.io. CI passed on the pull request and on `main`, on Linux and macOS, at the first attempt. Homebrew on Linux and on the Mac, mise and `cargo install` each give a mdame 0.2.2 that opens a folder.

Review, on 12 November 2026: one pass of `/simplify`, then 2 rounds of a code reviewer. The second round found no blocker and no should-fix. The first round found 3 should-fix, which are fixed: see commit 5. The pass of `/simplify` gave these other fixes:

- The preview counts the bytes of a text with `TextEncoder`, and builds its notice with `articleFor`.
- The scroll sync keeps its table, and drops it only when the width or the height of the preview changed: the resize after a render threw away the table that the render had read.
- The word count skips the line breaks between blocks: each call to the segmenter has a cost.
- `copyLines` pairs no elements when two blocks differ in their elements.
- Smaller cleanups in the tree and in the status bar.

Rejected: a fallback in `prepare` when the keys of the article on screen do not match its nodes. The bars layer is a node of the article until `clearBars`, just before the morph, so that check would fail at each update with bars. The pairing holds by construction, and `copyLines` no longer throws when it breaks.

`cargo mutants`: no Rust code changed, only a comment.

Left for later: the findings under Open points.

### Manual checklist

These checks cover what no test covers: the page in a real browser, on a large repository and on large files, in Chrome and Firefox. Run mdame with `cargo run --release -- -p 4996 <folder>`, and reload each open tab after a rebuild. A change on disk comes from a terminal or another editor, not from mdame's editor. To measure an action, use the Performance panel of DevTools, as in milestone 10: the time is that of the long tasks on the Main track.

The folders:

- a copy of `mdn/content`: `git clone --depth 1 https://github.com/mdn/content`;
- `target/review/perf-files` in the repository: `dense.md` (1 MB), `changelog.md` (195 KB) and `morph.md` (code, two copies of a diagram, a failed diagram, a `<details>`). `bun target/review/perf/gen.ts target/review/perf-files` writes them again.

The tree, on `mdn/content`, in Chrome:

1. Open the folder `files/en-us/web/api`: it opens at once. Drag the edge of the sidebar: about 60 fps (28 to 33 in the harness before the milestone).
2. Scroll the tree to its end with the wheel, fast: the rows show as they come into view, with no empty band. The last row is the last file of the root.
3. Click a row in `web/api`, and press ↓ 50 times: the focus moves one row at a time, and stays in view. Scroll away with the wheel, and press ↓: the focus moves on from the focused row, which comes back into view. → on a closed folder opens it, → again moves into it, ← goes back to it, ← again closes it.
4. Open `/view/files/en-us/web/css/reference/properties/color/index.md`: its folders open in the tree. Click empty space in the sidebar, and press ↓: the row of the file takes the focus, with the background of the current file.
5. Type `index` in the filter: 100 results, then the number of the others. ↓ and ↑ move the choice. Esc brings the tree back, with the same folders open.
6. Change the sort twice: the rows follow the order, and the open folders stay open.
7. Press `s`, search `XPathResult`, and open a result in another folder: about 110 ms of long tasks in the harness (350 to 390 ms before).
8. Narrow the window under 900 px, and open the sidebar: the tree scrolls and opens folders as in a wide window.

The view and the editor, on `target/review/perf-files`, in Chrome:

9. Open `dense.md`: the word count shows a moment after the text, "115,399 words". Append a paragraph to the file on disk: the page shows it, and the count grows by its words, without blinking.
10. Scroll the view of `dense.md`: the outline marks the section at the top of the view. Resize the window, and scroll again: the mark still follows.
11. Press `e` on `dense.md`, with the preview on. Scroll the editor, then the preview: each follows the other. Drag the divider, and scroll again: they still follow.
12. In the editor of `dense.md`, paste 100 KB of text at the end: the preview shows "This file is over 1 MB, too large to preview.", and the Network panel shows no request to `/api/render` while you type. Undo the paste: the preview comes back.
13. Open `morph.md`, and open its `<details>`. On disk, change `const b = 2;`: the code stays coloured, the diagrams stay drawn, and the `<details>` stays open. Change the second diagram: it is drawn again. The failed diagram shows its source and its error, and the word count says 14 words: the error does not count.
14. Press `e` on `morph.md`, and open the `<details>` in the preview. Scroll the editor: the preview follows, below the `<details>` too.

Firefox:

15. Checks 1, 3, 9, 11 and 13: each works as in Chrome.

Run on 12 November 2026: checks 1 to 15 pass. Claude ran checks 1 to 14 in the Chrome 156 of agent-browser, at 1280×633, on Kamal's release build. Kamal ran check 15 in Firefox. The measures:

- 1: opening `web/api`, 1,270 rows, gives no long frame. A width change of the sidebar at each frame, as a drag does, runs at 60 fps, with 17 ms for the longest frame.
- 2: a scroll to the end in steps of 800 px, one per frame, left no empty row in view in 41 frames.
- 3: 50 ↓ from `web/api` moved the focus through 50 rows, each in view. After a scroll of 16,000 px away, ↓ moved on from the focused row and brought it back into view.
- 7: opening a search result in `web/api` gives no long frame.
- 9: an update of `dense.md` blocks the tab 1.86 s, and the word count 0.37 s after the paint. The count went from 115,399 to 115,405, then 115,409 words, with no state between.
- 10: the outline marked the right section at 30 scroll positions at 1280×633, and at 30 more at 1700×800.
- 11: the line at the top of the editor and the block at the top of the preview stayed within 9 lines at 5 positions, and at 3 more after a drag of the divider.
- 12: the paste and three typing pauses sent no request. The undo sent one, of 736 ms, and the preview came back with its 19,236 blocks.
- 14: in this Chrome, the content of a closed `<details>` keeps a box: `getClientRects()` gives a rect of 24 px. See Open points.

## Comment cleanup, before milestone 15

Steps 1 to 10 and their two review loops are done on 18 November 2026. Decided on 18 November 2026. Kamal asked for an audit of the comments in the code: which ones repeat the code, which ones justify a workaround, and which ones are useful, and why. Then he asked to act on it. The comments that can go are removed. The bugs and the workarounds that the audit found are fixed. The libraries are updated where an update helps. The branch `comments` starts from `main`, after the release of 0.2.2.

The audit found about 1,200 comments. About 990 say what the code cannot: a threat, an order, a race, a measured cost, the behaviour of a library, or a value copied in another file. 86 repeat the code. 102 justify a workaround, and most of these rest on a fact outside mdame that still holds. 13 are stale, and some of them hide a bug or a gap.

Steps, one commit each:

1. `history::root` reports the real error when it cannot create `.mdame`. Since `6b9fb26`, `refuse_link` runs before `create_dir_all`, so a read-only or full disk gives "No such file or directory".
2. notify 9.0.0-rc.9 and notify-debouncer-full 0.8.0-rc.4. mdame asks notify for the core events only (`EventKindMask::CORE`), so the kernel no longer reports the folders that the walk opens. The filters of Access events go.
3. A measure of the walk on 15,000 folders without access events: the 4 threads of the walk, the `WALKING` lock, and the sort of the new watches. Each one stays only for a reason that still holds.
   - Measured on 18 November 2026, with a release build, at a load of about 6 on 16 cores. With no access events, no number of threads gave a resync.
   - One walk takes 0.68 s on 1 thread, 0.19 s on 4, and 0.12 s on 12, the default of `ignore`. Four tabs at once take 0.71 s on 4 threads, and 0.31 s on 12 threads without the lock.
   - Without the sort, the start takes the same time, 1 s: 0.8 finds the watch of a path by a binary search. The sort goes.
   - The 4 threads and the lock stay, for a new reason: they bound the memory that crafted ignore files can take.
4. `vanished` loses its `Io(NotFound)` arm: notify 9 gives `PathNotFound` for a folder that goes during its watch.
5. The checks of the ignore files cover the files that a `.git` file leads to, in a worktree or a submodule: the `.git` file, `commondir`, and `info/exclude` of the common folder.
6. `tests/routes.rs` gets a row for `POST /api/image`.
7. dist 0.34.0, which builds Apple Silicon on macos-15, so `[dist.github-custom-runners]` goes.
8. The stale and unclear comments are fixed.
9. The redundant comments go, or give the fact that they missed.
10. The checks of the ignore files no longer race with the walker through procfs: see Review loop. Decided on 18 November 2026.
   - Design session on 18 November 2026. Kamal chose `openat2` with `RESOLVE_NO_MAGICLINKS`, then the fact below changed the choice: mdame follows each path one name at a time, and refuses it as soon as it enters a file system of the kernel. It needs no `openat2`, so the fallback for kernels before 5.6, and its warning, are gone. Before Linux 3.12, as in RHEL 7, `fstatfs` refuses an `O_PATH` descriptor: `statfs` on its path in `/proc/self/fd` serves there. If neither works, the file system counts as the kernel's, and the check refuses.
   - `openat2` refuses a magic link, but not `/proc/self/fd/<n>` for a number that nothing has open yet: the lookup of `<n>` fails before any magic link, so the file counts as missing. Then the walker opens its own folder under that number, and the file is there. Both scenarios of the security review passed the `openat2` check: the walk blocked on a FIFO, or ran out of memory on `/dev/zero`.
   - With the fix, both scenarios end in 0.02 s, and the folders are left out. The test covers an open number, a number that nothing has open, and a `.git` link into procfs.
   - Measured on 18 November 2026, release build, 15,000 folders, median of 21 walks, three pairs of runs at a load of 1 to 7, after round 3 of the second review loop: 0.194 to 0.198 s before, 0.199 to 0.200 s after. Each folder is opened once, and a missing name costs one `fstatat`, without opening it.
   - A path that takes more than 256 names to reach, links included, is refused: each name costs a system call or more, some 40 times the kernel's own resolution. The names of a link count when the link is read, before they are walked. Found by the second review loop: a link that names itself through 1,640 names made one check take 630 ms, and a walk of 20 such folders 62 s. Then 40 links of 2,047 names each, counted only when walked, made a walk of 500 folders take 14.5 s.
   - A file counts as missing only for an error that stops the walker too: missing, not a folder, denied, a loop of links, a name too long, a NUL in a name. Another error, such as a lack of file descriptors, may be gone when the walker opens the file, so the check refuses it. The checks by path that came before step 10 needed no descriptor.
   - A walk that refuses the root, maybe for a moment, such as for a lack of file descriptors, leaves the watches of the watcher as they are, and the root gets one. The walk that accepts the root again sends `resync`: a folder renamed meanwhile would look new. Before, the watcher dropped every watch, and live updates stopped for the rest of the session. After a rescan, only the root stays watched: a kept folder may have moved out of the workspace, or become a link, by now, and the next walk that accepts the root watches it again. If a link leads to the root by now, no watch stays.
   - The folders above the root are checked on its real path, as the walker reads them. A pull that turned the opened folder into a link made the walker read ignore files that mdame never checked. 0.2.2 has it too.
   - The file system of each device is checked once per walk: `fstatfs` costs a round trip to the server on NFS, 38 ms on one mount, and a workspace of 1,000 folders there would have lost 9.5 s per walk. A file system mounted elsewhere, or a file mounted on its own, has its own device.
   - An absolute `gitdir:` or `commondir` is followed from `/`, not from the current folder, as the walker does. A regular file at the end of a path gets its own check of file system: a file of procfs can be mounted on its own in another folder.
   - macOS keeps the check by path: it has no procfs, and a path through `/dev/fd/<n>` reaches no file. Checked on sachamac, with macOS 15.7.9, on 19 November 2026. With a folder open as `<n>`, a list of `/dev/fd/<n>` gives "Not a directory". A `stat` of `/dev/fd/<n>/probe`, a file of that folder, gives "No such file or directory". A link to `/dev/fd/<n>` itself stays open: see Open points.
11. Release 0.2.3 (done). `Cargo.toml` says 0.2.3, and the section of 0.2.3 in `CHANGELOG.md` has the date of 19 November 2026. The README calls 0.2.3 an early release.
   - Then Kamal pushes the branch, merges its pull request once CI passes on Linux and macOS, tags `v0.2.3` on `main`, and runs `cargo publish`, with the runbook `~/dev/claude/runbooks/2026-11-19-mdame-release-0.2.3.md`.

Results:

- Steps 1 and 5 fix bugs that a user can meet: a save in a read-only workspace said "No such file or directory", and a worktree whose `commondir` is a FIFO blocked the tree. Each has a test that failed before its fix. The mutants of both fixes are caught.
- Step 2: without the mask of access events, `reading_the_tree_sends_nothing` gets a resync for each batch, without end.
- Step 6 also checks that the image route refuses a link to a folder outside the workspace.
- Step 7: `dist plan` gives `macos-15` for Apple Silicon. The release workflow now calls `check-release.yml` with `$/`, GitHub's syntax for a workflow of the same repository. The next release checks it.
- Step 8 also removes a dead branch of `key()` in `view.ts`: the server never sends `open` on a `<details>`.
- After step 9, two open points of the cleanup. `choose()` in `revisions.ts` emptied diff mode before it set the new revision, so that the deleted lines of the old one would not stay. A check in headless Chromium switched revisions back and forth, with changed lines and with deleted lines of the same length: one reconfigure shows the right lines. `@codemirror/state` re-creates a field whose `init` changed. The `updateOriginalDoc` effect, which the review of milestone 7 suggested, would compute the same diff, so the plain reconfigure stays. And the copy buttons of the code blocks share one listener on the page, since idiomorph inserts copies of new nodes without their listeners. The same check clicks the button of a block that a morph made.
- Step 9 removes about 70 comments. Some comments that the audit marked as redundant stay, because they give a fact that the code does not: the doc of `sortTree`, the doc of `bars`, the first row of a CSV table, and the empty branch of `--no-open`, which avoids a mutant that no test can catch.
- Unchanged, and checked on 18 November 2026: the front-end packages are at their latest versions. comrak 1.0.0 still takes one front matter delimiter, so the `+++` workaround stays. cargo-about still has no Intel macOS build, and cargo-mutants no ARM macOS build.

Review loop, on 18 November 2026: one simplify pass, then three rounds with a code reviewer and a security reviewer. Each fix went into the commit of its step.

- Step 5: a byte that is not UTF-8 after the first line of `.git` or `commondir` stopped the checks, but the walker read on and blocked on a FIFO. mdame now reads only the first line, as `ignore` does. `.git` and `commondir` no longer count in the 1 MiB that one walk reads, because the walker builds no globs from them.
- The listener of the copy buttons moves from each article to the page. Before, after a failed render in the preview, the copy buttons of the later renders did nothing: the error article had no listener.
- Step 2: a watcher test failed about once in four runs, with a `changed` after the `created` of one write. The debouncer releases each event on its own 200 ms timer, checked every 50 ms, so the creation and the write of a file can come in two batches. 0.8.0-rc.3 does the same. Without access events, the writes of the test fell on the ticks more often. The tests now ignore a `changed` after the `created` of its path.
- Kept: the sort of the new watches stays out. 0.8 inserts each watch into a sorted list, so unsorted watches cost quadratic time. But on 15,000 folders, the inserts take 45 ms unsorted and 47 ms with the sort.
- Older than the branch, found by the security review (0.2.1 has it too): each check of an ignore file reads a path that the walker opens again later. A path through `/proc/self/fd/<n>`, in a `gitdir:` line or a link, names another folder when the walker opens it, because the walker opens its own folder under the same number. A FIFO then blocks the tree, and a link to `/dev/zero` takes memory until the OOM killer stops mdame. Kamal decided on 18 November 2026 to fix it before 0.2.3, as step 10, after a design session.

### Manual checklist

These checks cover what no test covers: the walk and the watcher on real folders, a real git worktree, and the page in Chrome and Firefox. Run mdame with `cargo run --release -- -p 4996 <folder>`. A change on disk comes from a terminal, not from mdame's editor. macOS gets no check by hand: CI runs the watcher tests on its macOS runner.

The folders:

- `~/.cache/mdame-0.2.3-checks`, opened through the link `~/.cache/mdame-0.2.3-link`. It holds a copy of `morph.md` from `target/review/perf-files`, and a folder for each case below. `wt` is a git worktree of mdame: `git worktree add --detach ~/.cache/mdame-0.2.3-checks/wt`, with a file `docs/runbook.md` added.
- `~/.cache/mdame-perf/mdn-content`, the copy of `mdn/content` from milestone 14.

The ignore files, on `mdame-0.2.3-link`, in Chrome:

1. The tree shows `morph.md`, `notes`, `linked` and `wt`, and leaves out `procfs`, whose `.gitignore` is a link to `/proc/self/fd/7`. The terminal says `skipped: …/procfs/.gitignore leads into a file system of the kernel, such as procfs`.
2. In `linked`, whose `.gitignore` is a link to `../shared/rules`, the tree shows `shown.md` and hides `secret.md`.
3. In `wt`, the tree shows `docs/PROGRESS.md` and hides `docs/runbook.md`. The `.git` file of the worktree leads to the `info/exclude` of the main repository, which lists `runbook.md`.

The save, on `mdame-0.2.3-link`:

4. Make the folder read-only: `chmod a-w ~/.cache/mdame-0.2.3-checks`. Edit `notes/b.md` in mdame, and save: the error says "Permission denied", not "No such file or directory", and the file on disk keeps its text. Then `chmod u+w` gives the write access back.

Live updates, on `mdame-0.2.3-link`:

5. On disk, create `notes/new.md`, write to it, rename it to `notes/renamed.md`, then delete it: the tree follows each change within a second, without a reload. Create a folder `fresh` with a file, then delete the folder: the tree shows it, then drops it.

The page, on `mdame-0.2.3-link`, in Chrome:

6. Open `morph.md`, and open its `<details>`. On disk, change `const b = 2;`: the code stays coloured, the diagrams stay drawn, and the `<details>` stays open.
7. Click the copy button of a code block: the clipboard holds its code. On disk, add a code block to `morph.md`: its copy button copies its code.
8. Save `notes/b.md` twice from the editor: once with a changed line, once with two lines deleted. Choose each of the two revisions in turn, back and forth: diff mode shows the changed and deleted lines of the chosen revision, and none of the other.

The scale, on `mdn-content`, in Chrome:

9. The tree shows at once. On disk, create `files/en-us/web/api/aaa-check/a.md`: the tree shows it, without a reload of the page.
10. Each fetch of `/api/tree` walks every folder. The page fetches the tree once for each change on disk, and no more: the walk sends no event. Open and close 20 folders of the tree: the page does not fetch the tree. On disk, delete the folder `aaa-check`: the tree drops it.

Firefox:

11. Checks 6, 7 and 8: each works as in Chrome, with the real clipboard.

Run on 19 November 2026: checks 1 to 11 pass. Claude ran checks 1 to 10 in the Chrome 157 of agent-browser, at 1280×633, on Kamal's release build, and made the changes on disk. Kamal read the terminal for check 1, and ran check 11 in Firefox. Notes:

- 1: the terminal said `skipped: /home/kamal/.cache/mdame-0.2.3-checks/procfs/.gitignore leads into a file system of the kernel, such as procfs`. It names the real path of the root, not the link.
- 4: the editor said `notes/b.md: cannot keep the old version in the history folder: Permission denied`, and no `.mdame` folder appeared.
- 5: each change reached the tree within 0.3 s.
- 7: the headless Chrome refuses the clipboard, so the check read what each button passed to `navigator.clipboard.writeText`.
- 9: the tree of `mdn-content`, 14,759 folders and 4 MB of JSON, came in 0.28 s. Its rows showed 0.42 s after the start of the page load. A deleted folder left the tree in 0.97 to 1.02 s, in 3 runs. A created folder showed in 1.13 to 1.28 s, in 4 runs. The page asked for the tree 0.56 to 0.82 s after the change, and the server took 0.30 to 0.36 s to send it.
- 10: the page fetched the tree 9 times: once at the load, and once for each of the 8 changes on disk.
- 9 and 10 in 0.2.2, on the same folder: the page fetched the tree about every 2 s, also with no change on disk. Each fetch took about 0.67 s. A change showed in 0.46 to 1.0 s, at the next fetch of this loop. Not checked: which step of the branch ends the loop. Step 2 is the only one that changes the events of a walk.

## notify-debouncer-full 0.8.0

Done on 4 December 2026, for Renovate's pull request 18, with notify 9.0.0. `Cargo.toml` asks for 0.8.0, since the watcher tests fail on 0.8.0-rc.4.

- If a file is renamed, then deleted within the debounce window, 0.8.0 reports the removal of its old path. With rc.4, `mv a.md a.md~` then `rm a.md~` sent only `removed a.md~`, so a tab that showed `a.md` did not refresh it. The new test `file_renamed_then_deleted_is_removed` fails on rc.4.
- A vim save renames the file to a backup, writes the file again, then deletes the backup. On Linux, it now sends `removed a.md`, `created a.md`, then `removed a.md~`. rc.4 sent no `removed a.md`. The browser reacts as before: the events of one batch share one fetch of the file and of the tree. So mdame merges nothing, as the spec says, and `vim_save_recreates_the_file` expects the new events.
- macOS: the disk gives the kinds, so a vim save sends the same events as with rc.4. CI passed on the Renovate branch with the old test. The new test has not run on macOS yet.

## Milestone 15: handoff and keys

Decided on 6 December 2026. Kamal will not work on mdame for a while, so items left out of 0.3.0 wait a long time. The milestone runs without him: Claude decides the design of each item, writes each commit and its message, and records each decision here and in `docs/SPEC.md`. There is no quiz. Kamal comes back to push the branch, merge its pull request and release 0.3.0. `docs/SPEC.md` holds the scope: milestone 15 in the build order.

- The branch `m15-handoff-keys` starts from `main`, after the release of 0.2.3 and the update to notify-debouncer-full 0.8.0.
- Decided by Kamal: the handoff opens a new browser tab on the running mdame, through a one-use link, then exits. Vim mode adds `@replit/codemirror-vim`. In vim mode, `:w` saves, `:q` closes the editor, and Esc belongs to vim.
- No browser check runs on Kamal's server. The checks run in a headless Chromium, in the same command as a server built from the library, as in milestone 14. macOS gets no check by hand: CI runs the tests on its macOS runner once Kamal pushes.

The items, in the order of the work:

1. Read-only mode, `--read-only`.
2. New file with `n`.
3. Copy as quote, with `q`.
4. Custom key bindings, in a `[keys]` table of `config.toml`.
5. Vim key bindings in the editor, as a toggle.
6. The handoff to a running mdame.
7. On macOS, a tab and the editor follow a renamed file.
8. `e` opens the editor where the view is, and Esc shows the view where the editor was.
9. The content of a closed `<details>` counts as hidden, for the scroll sync, the outline and the change bars.
10. An empty tree names the ignore file that emptied it.
11. The nits of the image paste, from the review of milestone 12.
12. A timeout for idle connections and for slow request headers.
13. Opens that a FIFO cannot block.
14. Watches that follow no link.
15. A simplify pass, then the review loop, then the checks in headless Chromium.
16. Release 0.3.0: Kamal pushes, merges and publishes, with a runbook.

Results, by item:

- 1, read-only mode: `--read-only` refuses with 403 each request that a read-only page never sends, after the guard and before the body is read: only GET and HEAD pass, and not the GETs of the revisions panel of the editor either (see rounds 17 and 18 below). `/api/file` gives `editable: false`, so the existing checks of the page hide the editor. The page also hides the new-file buttons, shows the view for an `/edit/` address, and lists no key of the editor in the shortcut help. `tests/read_only.rs` covers the four routes that write, the routes that read, and the state. Review loop: View options leaves out Spellcheck and Vim keys with `--read-only`, since both act on the editor only; the nit named Vim keys, and Spellcheck goes for the same reason. Checked in headless Chromium, with and without `--read-only`: the read-only menu listed both before the fix. Round 4: after a restart on the same folder with other options, a tab kept the old ones: `show` returns early for the same root, so `readOnly` and the keys of the first run stayed. Without `--read-only` after it, the Edit button came back from `/api/file`, but a click on it ended at `/view/…`, and `n` stayed ignored; the other way, the new-file buttons stayed, and their writes got 403; new `[keys]` waited for a reload. Decision: `refresh` reloads the page when `read_only` or the keys differ from what the page shows, as it does for another folder, through `reloadReason` in `reload.ts`, which `bun test` covers. The hold message says "Copy your text, then reload the page: mdame now runs with other options." The script `target/review/m15/restart.sh` starts the harness server, then another on the same port with other options, in one command: before the fix, the page did not reload, a click on Edit stayed on `/view/r.md`, `n` opened no dialog, a save in the editor got the 403 of read-only, and `i` of the new `[keys]` did nothing. With it, the page reloads in each case, the editor and the dialog open, the leave-page warning comes once, the save says the hold message, and a restart with the same options keeps the page. Review loop, round 15: `reloadReason` read `state.keys[action]` with no guard, and a mdame older than 0.3.0 sends no `keys`. After a downgrade and a restart on the same folder, `refresh()` threw before `setHold(null)`, so the page stayed held on "Try again once mdame is back." and ignored the events until a manual reload. `reloadReason` now first compares `state.version` with the version of the state that the page loaded with, and gives "mdame now runs another version" if they differ, before it reads `keys`. This also reloads a tab after an upgrade on the same folder, whose old code would ask for lazy chunks that the new binary no longer serves. Decision: any other version reloads, even one whose API the page would still read, since the page cannot tell which chunks a binary serves; the leave-page warning still lets the user stay to copy unsaved edits. Two `bun test` cases of `web/src/reload.test.ts` failed before the fix: another version gave null, and a state of 0.2.3, with no `read_only` and no `keys`, threw `TypeError: undefined is not an object (evaluating 'state.keys[action]')`. Both pass with it. The scenarios `older` and `newer` of `target/review/m15/restart.sh` answer the first state check after the restart, through the Fetch domain of CDP, as 0.2.3 or as 9.9.9: with the build from before, the page did not reload; with the fix, it reloads in both, and `same` and `keys` still pass. Review loop, round 17: `POST /api/render` still answered with `--read-only`, though no read-only page calls it: `preview.ts` loads only with the editor, and the page shows the view for an `/edit/` address. The route renders text that the client sends, and ammonia slows down with the square of the depth: against the read-only binary, with the token, 4,000, 8,000 and 16,000 `>` took 1.5 s, 5.0 s and 19.0 s, so a device of a LAN share could keep every core busy for hours with a few dozen requests of 1,000,000 `>`. The spec accepts that cost only for a file in a folder that you opened. Decided: with `--read-only`, the preview gets the 403 of the writes. The middleware is now `refuse_edits`, which lets through GET and HEAD only. The new test `the_preview_of_the_editor_is_refused` of `tests/read_only.rs` failed before the fix with 200, and passes with it; `the_routes_that_read_still_answer` now covers the GET routes only. Review loop, round 18: with `--read-only`, `GET /api/source`, `GET /api/history` and `GET /api/history/view` still answered. The answers of `/api/source` and `/api/history/view` hold a text of up to 8 MB whole, and its JSON can be six times longer for a text full of control characters, so a device of a LAN share with the token could make mdame hold that much memory per connection. Only the editor loads `revisions.ts`, which asks for `/api/history` and `/api/history/view`, and a read-only page loads no editor. But the view asks for `/api/source` too: when its file is gone, `refreshOrFollow` in `main.ts` finds where it moved through `findMove` in `moves.ts`, which compares the text of each new file. Decided: `refuse_edits` also refuses `GET /api/history` and `GET /api/history/view`, with the same 403, and `/api/source` still answers, since a read-only page uses it. The new test `the_revisions_of_the_editor_are_refused` of `tests/read_only.rs` failed before the fix with 200 for each route, and passes with it; `the_routes_that_read_still_answer` no longer covers `/api/history`. The doc comments of `read_only` in `src/app.rs` and `web/src/api.ts` now name the preview and the revisions. Checked in headless Chromium with the new check `raw-stream` of `target/review/m15/checks.ts`: with and without `--read-only`, an image loads through the new `/raw` and `HEAD /raw` gives its length; `/api/source` answers 200 in both, and `/api/history` 200 without `--read-only` and 403 with it. With `--read-only`, `move-view` and `move-view-created-first` still pass: the view follows a moved file through `/api/source`.
- 2, new file with `n`: the dialog starts in the folder of the focused row of the tree, or the row itself if it is a folder. With no focused row, it starts in the folder of the open file. A read-only mdame ignores `n`.
- 3, copy as quote: `q` copies `path:from-to`, then the lines as a quote. `quote.ts` finds the line of each end of the selection. Checked in headless Chromium, through the harness in `target/review/m15`: a selection across a soft line break, in one line, after front matter, a triple click on a paragraph, two list items, two lines of a highlighted code block, and `q` with no selection. Review loop: a triple click on the last block of a file, or a drag past its last line, ends the selection in the status bar, and `q` copied nothing. `selectionQuote` now compares each end with the article: a point after it counts as its last line, a point before it as its first line. The note says "line" for one line. Checked in headless Chromium with mouse events of 1, 2 and 3 clicks on the last list item and on the last paragraph, and with selections that end in the status bar or start before the article: each failed before the fix, and the earlier quote checks still pass. `copiedNote` has a unit test. Round 2: in a fenced code block in a blockquote, or in a list item whose first line is the fence, the line starts with `> ` or `- `, so the test of the fence on the whole line failed, and each line in the code came out one line too early: `two(); three` in a quoted block on lines 5–9 gave `6-7`. `startsWithFence` now tests the fence from the column of the `data-sourcepos` of the block, and `bun test` covers it, with an indented code block. The check `quote-nested` in headless Chromium failed before the fix on code in a blockquote and in a list item; with it, both pass, as do the earlier quote checks and an indented code block in a blockquote. Round 3: comrak renders a tight list item with no `<p>`, so its own text sits in the `li`, and in `- a\n  a2\n  - b`, the `li` holds a `ul`: the rule of a block that holds blocks gave its first line at both ends, and a selection of `a2` copied line 1. `kindInBlock` now counts the line breaks of a point in the text of the element before its first block, if that text is not blank, as inline text; a point in a gap between blocks keeps the first line of the block. `bun test` covers it for a tight item, a task item and a loose item. The check `quote-tight` in headless Chromium selects the second line of a tight item before a nested list, a nested code block and a nested blockquote: each failed before the fix, and passes with it, as do the earlier quote checks. Round 5: `quoteText` split the source on LF alone, so in a file with CRLF line ends, each quoted line kept its CR, and the quote mixed CRLF and LF. `quote.ts` now splits on CRLF, CR and LF, as `revisions.ts` does, in `quoteText` and in `startsWithFence`. Decision: CR alone counts too, since markdown and `data-sourcepos` count it as a line end. A `bun test` with CRLF and CR line ends failed before the fix and passes with it. The check `quote-crlf` in headless Chromium copied `> Step one\r\n> step two\r\n` before the fix, for a paragraph and a list, and the same for two lines of a code block; with it, each line ends in LF alone, and the earlier quote checks still pass. Review loop, round 9: a selection that holds a line break at one end, as after a triple click on a line of code or in a drag that starts right of the end of a line, also copied the line on the other side of that break: a triple click on line 5 of a code block gave `5-6`. The quote now runs from the line of the first character of the selection that is not white space to the line of the last one, and an image counts as a character. Decision: this rule replaces the end rules of the points, and not the rule of the review, which tested the end of the innermost element with a `data-sourcepos`: comrak gives one to links, emphasis, inline code and images too, and the end of a table cell or of a code block is not the end of a line, so that rule would have moved a drag that starts after a link, or after the last line of code, to the wrong line. `contentEnds` has unit tests. The checks `quote-boundary`, `quote-table` and `quote-image` in headless Chromium drive real mouse events (triple clicks, and drags that start or end beside a line): 9 cases failed before the fix, including the 4 of the review and the closing fence after a triple click on the last line of code, and all pass with it, as do the guards on tables, lists and emphasis and the earlier quote checks. Two earlier checks, `quote-crlf` and `quote-nested`, ended their selection at the start of the next line of code, so they now select up to the end of the last word. Round 10: some inline nodes drop line breaks of the source from the text, so the count of line breaks from the start of a paragraph came out too low after them. With ``Run `cargo`` on line 3, ``test` then check`` on line 4 and `the output.` on line 5, `the output.` gave line 4 and `then check` line 3; text after an image whose alt text spans two lines, or after a raw `<span` tag that spans two lines, came out one line too early. And a selection in a drawn Mermaid diagram quoted the fence line alone: the labels sit in the `div` that holds the `data-sourcepos` of the code block, so the rule of a block that holds blocks gave its first line at both ends. `linesAt` now gives the first and the last line that a character can be on, from the nearest known line on each side of it: the last line of the last element with a `data-sourcepos` before it, or else the first line of its block, and the first line of the next such element, or else the last line of its block. In inline text, it counts the line breaks of the text from both sides; in a block that holds blocks, such as a diagram, the character can be on each line between the two. The quote takes the first line of its first character and the last line of its last one. Decisions: mdame counts from both sides, and not only from the last element before the character as the review proposed, since raw HTML has no `data-sourcepos`, and ammonia drops the line breaks inside a tag and drops a comment: no rule finds the line of text near a raw tag that spans lines, so the quote holds each line that the text can be on, `12-13` for text on line 13, and the spec records it as a known limit. Text in a code span that spans lines quotes all of its lines. The title of an alert, which comrak writes with no `data-sourcepos`, gives the first two lines of the alert, not the first one alone. Text after a nested code block in a tight list item now quotes from the closing fence, not from the first line of the item. `bun test` covers `linesAt`. The checks `quote-inline` and `quote-diagram` in headless Chromium failed before the fix on 7 cases: after a code span (2), after an image (2), after a raw tag, a label of the diagram, and a drag from a paragraph into the diagram. All pass with it, as do the earlier quote checks. Review loop, round 11: the quote of a setext heading ended on its underline of `=` or `-`, which is not text: a selection of `Title` in `Title` over `===` copied `1-2`. `charLines` now ends the text of an `h1` or `h2` on the line above its last line when `isUnderline` finds there a run of `=` or `-`, after the marks of a blockquote or the indent of a list item, if any; `bun test` covers `isUnderline`. The check `quote-setext` in headless Chromium failed before the fix on 6 cases: a triple click and a drag on a heading of one line, each line of a heading of two lines, a setext `h2`, and a heading in a blockquote. All pass with it, as do the 11 earlier quote checks.
- 4, custom key bindings: the `[keys]` table of `config.toml` gives each action of the page a key or a list of keys. `src/keys.rs` merges it with the defaults, and refuses a misspelled action, two actions on one key, and a key that is not one character. `/api/state` sends the keys of every action, so the page holds no defaults of its own. The shortcut help, the tooltips and the placeholder of the filter name the configured keys. Checked in headless Chromium, with `edit = "i"` and `search = "e"`: `i` opens the editor, `e` opens the search, and the help and the tooltip of Edit name `i`. Review loop: a value of the wrong type, such as `edit = 1`, stopped mdame with "data did not match any variant of untagged enum KeyList", which names an internal type. serde 1.0.229 takes `expecting` on an untagged enum, and uses its text as the whole error: it now says "give a key, such as "e", or a list of keys, such as ["h", "r"]". A unit test of `keys.rs` checks the message for a number, a list that holds a number, a boolean and a table; it failed before the fix. With the binary, a `config.toml` with `edit = 1` stops mdame with that message under the line and column of TOML. Round 3: the tooltip and the `aria-label` of the sidebar toggle named `b` whatever the key of `sidebar`, so with `sidebar = "x"` and `edit = "b"`, the status bar showed "Hide sidebar (b)" beside "Edit (b)". `showButton` in `sidebar.ts` now builds the label with `hint`, as the other buttons do; a grep of `web/src` found no other label with a key in it. The check `custom-keys` in headless Chromium, with `sidebar = "x"` in its config, failed before the fix on the label before and after `x`, and passes with it. Round 4: one action that lists a key twice, such as `quote = ["x", "x"]`, stopped mdame with "keys: "x" is the key of both quote and quote". It now says `keys.quote: "x" is listed twice: list it once`; a unit test of the message failed before the fix. A tab now reloads when mdame restarts with other keys: see the round 4 of item 1. Round 6: `keyLabel` in `shortcuts.ts` split each key on "-" to find its modifiers, but `src/keys.rs` takes "-" as a key, so with `sidebar = "-"` the help showed "+" on Linux and an empty `<kbd>` on macOS. A key of one character is now a name, never split. A `bun test` of "-", "+", "e" and "?" on both platforms failed before the fix, and the check `dash-key` in headless Chromium, with `sidebar = "-"` in its config, saw "+" in the help before the fix and "-" with it; `custom-keys` and `sidebar-default-key` still pass.
- 5, vim keys: an item of View options turns on `@replit/codemirror-vim` in the editor, loaded at its first use: a chunk of 125 KB. `:w` saves, `:q` closes, `:wq` and `:x` save then close, through the save queue, so the close comes after the save. Esc in the editor stays with vim. Checked in headless Chromium: the editor opens in vim mode, Esc keeps it open, `:w` writes the file, `:q` closes the editor, and `:wq` writes and closes. Review loop: Ctrl+B and Ctrl+I did nothing in normal and visual mode: the keydown handler of the vim plugin runs before the keymaps of the editor, and `Prec.high` orders keymaps only among themselves. The two keys now have a keymap scope of their own, `FIRST` in `format.ts`, which an `EditorView.domEventHandlers` of `Prec.highest` runs through `runScopeHandlers`. Checked in headless Chromium: Ctrl+B in normal mode, Ctrl+B and Ctrl+I after `ve`, and Ctrl+B in insert mode; the first three failed before the fix. With vim off, Ctrl+B, Ctrl+I and Tab still work. Round 6: `ownsEscape()` gave `vimOn() && hasFocus`, without a check that vim mode runs in the view: if its code failed to load, as when mdame stops meanwhile, Esc neither went to normal mode nor closed the editor. And `chooseVim(true)` stored the choice before the load, and left an unhandled rejection when the load failed. `vimApplied` in `vim.ts` now tells whether the compartment of a state holds the loaded vim extension, and `ownsEscape()` asks it. `chooseVim` stores the choice only once the code has loaded; if the load fails, it catches the error, the choice stays off, and the editor shows "Turn on Vim keys again once mdame is back: their code did not load." in its status bar, through `onVimFailure`. An editor that opens with the choice on and fails to load the code says "Open the editor again once mdame is back: the code of Vim keys did not load." Decision: with no editor open, the failure shows nowhere, and the menu shows the choice off. The check `vim-failed-load` in headless Chromium blocks the vim chunk with `Network.setBlockedURLs`: before the fix, Vim keys left an unhandled rejection and `mdame:vim` at `true`, and Esc kept the editor open; with it, there is no rejection, the choice stays off, the status bar says why, and Esc closes the editor. The checks `vim`, `vim-format-keys`, `view-options`, `move-view-vim-save` and `edit-where-back`, with its `:q`, still pass. Review loop, round 11: vim leaves Tab and Shift+Tab, whose key names are longer than one character, to the next handler, so in normal and visual mode the keymap of the editor indented and indented less: Tab turned `word here` into `  word here`. `formatKeys` now runs both through `inInsert`, which passes the key on when `vimOutsideInsert` in `vim.ts` finds vim mode outside insert mode, through `getCM(view)?.state.vim` of the module that it loaded; the key then moves the focus, as elsewhere on the page. Insert mode keeps both keys, and with vim keys on, the shortcut help says "Indent, or indent less, in insert mode". The check `vim-tab` in headless Chromium failed before the fix on its 4 cases in normal and visual mode, and passes with it, with its 2 cases in insert mode; `vim`, `vim-format-keys`, `vim-failed-load` and `format-keys` still pass.
- 6, the handoff: each mdame on loopback listens on `<state folder>/instances/<port>.sock`. A command with no `-p`, `-H` or `--read-only` first asks each socket whether its mdame serves the path. A mdame that serves it answers with `/view/<path>?c=<code>`, or `/?c=<code>` for its root, and the command opens the browser on it, or prints it with `--no-open`, then exits. `--reuse` fails if no mdame serves the path. `-p` and `-H` became optional in clap, so that the default port, given, still asks for a new mdame; the help names the defaults. Decisions: a mdame serves its root and each file in it, at any depth, but not a subfolder and not a file under `.git` or `.mdame`. A read-only mdame takes the handoff too. When a handoff adds a code, it drops the unused codes that passed their life; a used code stays, to detect a theft. The socket stays after a Ctrl+C, since mdame stops at once; the next mdame on that port replaces it. The config is read after the handoff, so that a bad `config.toml` does not stop a command that starts no server. The code is in `src/handoff.rs`. `tests/handoff.rs` covers the URL of a file, whose code the router takes with a redirect and the cookie, the root, a refused subfolder and outside path, a stale socket, a line over 64 KiB, a name with a space and a `#`, and a socket path too long. Unit tests cover which commands hand off, the conflicts of `--reuse`, the encoding and the pages that a mdame serves. Checked with the binary, in one sandboxed command, with `XDG_STATE_HOME` in a temp folder: a second `mdame --no-open` on a file in a subfolder printed the URL of the first mdame, and its log named the file. `--reuse` on a subfolder, on another folder and with no mdame failed with exit 1, and removed the stale socket. With `-p`, a second mdame started. Review loop: before the mdame listens and before a command asks, each checks that the state folder and `instances/` are folders of the current account, not links, that no group or other account can write in. Otherwise the handoff is off, with a warning that names the folder and `chmod 700`, and `--reuse` fails with that reason. The command opens only a URL on the port of the socket, at 127.0.0.1, ::1 or localhost, and a mdame on another loopback address listens on no socket. `getuid` comes from the `process` feature of rustix, which cap-primitives turns on already: no new crate. Four tests of `tests/handoff.rs` failed before the fix: a state folder at 0770, 0707 or 0777 and an `instances/` at 0777, a link in place of either folder, `--reuse` under such a folder, and a URL to another port. With the binary, the fake socket of the review, in a state folder at 0777, got no path, and `--reuse` failed with the `chmod 700` to run. The security table of the spec now names the one `std::fs` call on a path that a client sends: `resolve`, on the path of the socket's request. Round 2: the check covered the state folder and `instances/` only, by path, so an account that can write in a folder above could swap the state folder for a link between the check and the use. With a parent at 0777, a `--reuse` handed off with no warning, and the script of the review, which swaps the state folder with `RENAME_EXCHANGE`, got the path in 5 of 300 runs, whose command printed its URL. `src/safe_path.rs` now checks each folder above the state folder, on its real path up to `/`, as OpenSSH's StrictModes does: it must belong to root or to the current account, and a group or others may write in it only if it has the sticky bit. Then it checks the state folder and `instances/` under that real path, without following a link, and both sides use that real path. In a user namespace that does not map the overflow uid, as in the bubblewrap sandbox of the tests, that uid counts as root. `tests/handoff.rs` gives the state folder a parent at 0777, which turns the handoff off and makes `--reuse` fail with the `chmod go-w` to run, then at 1777, which hands off: the test failed before the fix. Unit tests cover the rule for each owner and mode, and the parse of `uid_map`. With the binary, the script got no path in 300 runs, and a mdame under a parent at 1777 still took the handoff. Round 3: `bind` made `instances/` 0700 through its name, then checked its real path, which refuses only group or other write. A link on the way, in a folder that the check does not cover, could lead the name elsewhere between the two, and leave the real `instances/` at 0755; under a umask of 002, a group could then connect to the socket and ask for a code. `bind` now makes the folders by name, checks the real path, then makes that real path 0700 with `make_private` in `src/safe_path.rs`, which refuses it if a group or others can still enter it then. The socket gets 0600 right after the bind, through a chmod: a umask of 077 would apply to the whole process. Two tests of `tests/handoff.rs` failed before the fix: an `instances/` at 0755 gave a socket at 0755, and a link that a thread flips between two state folders left the real `instances/` at 0755 in 89 of 1000 runs of `listen`. Both pass with it. Round 4: `bind` made a missing `instances/` by name, so under a link that flips, an empty `instances/` at 0700 could appear in a folder that the check never saw, and its comment said that no folder is made under a path that fails the check. `private_folder` in `src/safe_path.rs`, which the token uses too, now gives the real path of the deepest folder that exists, checked, and makes the missing folders under it, then checks again. A test of `tests/handoff.rs` with a link that flips between a state folder that passes the check and one at 0777 found `instances/` in the second in 575 of 1000 runs of `listen` before the fix, and in none after it. Round 5: the URL that a handoff prints, with `--no-open` or with no display, such as over SSH, carried a code of one minute, while the printed URL of a first start lasts ten: a user who opened it after a minute got 403. The request now says `"print": true` when the command prints the URL, and the mdame then gives the code the life of a printed URL, `PRINTED_CODE_LIFE`. Decisions: a request with no `print`, as from an older build, counts as one that opens the URL; if the browser fails to open, the command prints the URL with the code of one minute, since the command asks for the URL before it tries the browser. A test of `tests/handoff.rs` runs `hand_off` with `--no-open` and reads the life of the new code: 60 s before the fix, 600 s with it; the same test sends a request with no `print` and gets a code of 60 s. Round 6: the rule of the user private group still had holes: a second line of `/etc/group` with the same gid, lines that glibc reads but the parser skipped, groups that NSS adds (sssd, LDAP, nss-systemd), gshadow, `pam_group`, containers, two accounts of the same name, and a user namespace that does not map the owners, where each shows as 65534. The folder checks answered the wrong question. Decided: each side trusts the uid of the process at the other end of the socket, from the kernel, not the rights of the folders above. The command reads it with tokio's `peer_cred` right after its connect, before it sends anything, and skips the socket of another user, root included, with a warning that names it, without removing it. The mdame closes a connection of another user at once, with no answer, and a warning. `peer_cred` is in the `net` feature of tokio 1.54.1, which mdame uses already: no new crate and no new feature. `src/safe_path.rs` and `src/private_group.rs` are gone, and the overflow uid rule with them: a peer that the namespace does not map shows as that uid, and is refused. `private_folder` and `make_private` moved to `src/config.rs`, where 0.2.3 had them: `bind` makes `instances/` 0700, then makes the state folder and `instances/` 0700 if they were not, and the socket 0600; a failure there only warns. Decisions: the decision is `same_user`, a pure function of the two uids; the command lists only the sockets of `instances/`, and both sides remove only a stale socket, never another file, since a link above may now lead `instances/` to a folder of the user's files; `find` gives an `Option`, since no folder check can fail any more, so `--reuse` fails only when no mdame serves the path. A test of `tests/handoff.rs` with a folder above at 0777 failed before the change, since the handoff was off; with it, a folder above at 0777 or 0775, and a state folder at 0770, each keep the handoff. A peer of another uid cannot be made in a test: a unit test covers `same_user`, and the tests of a URL, of the root, of a printed URL and of the port of the URL pass through the check with a peer of the same user. The tests of the folder checks, of a link in place of a folder and of links that flip are gone; the test of `--reuse` now covers a subfolder and a path outside, and the test of the stale socket a file that is not a socket, which stays. With the binary, `XDG_STATE_HOME` under a folder at 0777: no warning, a token file at 0600, a socket at 0600 in an `instances/` at 0700, and `--reuse` handed off. Round 7: the command removed a socket that refused its connect. A link that flips between the listing and the removal could make it delete a regular file named `<port>.sock`, since on Linux a connect to a file that is not a socket is refused too; and a mdame that starts on that port at the same moment could lose its new socket, so that no command could hand off to it, with no warning. Decided: the command removes nothing, and skips such a socket; the mdame still removes the stale socket of its own port before its bind. The test of the stale socket failed before the change, since the socket was gone; a new test covers a mdame that replaces the stale socket of its port. Also in round 7: in a user namespace, `SO_PEERCRED` and `getuid` both give the overflow uid for a uid that the namespace does not map, so a mdame that runs as that uid, with `unshare -U` and no map or as `nobody`, took each unmapped peer. On Linux, `same_user` now refuses when either uid is the one of `/proc/sys/kernel/overflowuid`, or 65534 if mdame cannot read it; macOS has no such rule. A unit test with our uid, the peer's uid and both at the overflow uid failed before the fix. Review loop, round 12: the mdame compared the path that a command asks for with the path of its root at the start, while it serves the folder through its `Dir`. After `mv ws ws.bak` and a new `ws/a.md`, `mdame --reuse ws/a.md` got a URL whose `/api/source` gave `# OLD`, the text of `ws.bak/a.md`; after `rm -rf ws` and a new `ws`, it exited with 0 and the tab showed "No such file or directory". `resolve` now takes the root from `root_now`, which asks the kernel for the path of the `Dir` through `fd_path`, so a deleted root, with a link count of 0, refuses every path. Decision: `root_now` also checks that this path leads to the `Dir`, by device and inode, since macOS names a deleted file by its old path, and a deleted folder may keep a link count over 0 on some file systems: this was not checked on a Mac. Two tests of `tests/handoff.rs`, a moved root and a deleted root with a new folder at the old path, failed before the fix with a URL, and pass after it; the moved root serves its new path. With the binary, the scenarios of the review now end with `--reuse` failing, with exit 1. Also in round 12, in the docs: the path traversal row of the spec said that the client of the handoff writes through a folder that only its account can write in, while mdame only warns if it cannot make that folder private, and checks no folder above; the row now says that the kernel's peer credentials prove the account, and that the private folder is defence in depth. The comment of `bind` and the spec said that the bind of the TCP port proves that no other mdame holds the port, but a mdame on 127.0.0.1:4891 and one on [::1]:4891 both bind, and the second removes the socket of the first, which takes no more handoffs. Decided: a known limit, met only with `-H ::1`, with no change to the code; the comment and the spec now say that the bind proves it for that address, and Instances under On-disk formats describes the case. Review loop, round 13: the README and Programs on this machine told users to deny a sandboxed agent reads of the state folder, which holds the token, but the state folder now also holds the sockets, and a sandbox that cannot deny a connection to a Unix socket by its path does not cover them. Under Landlock with rights 0 to 15 handled, the reviewer's agent got EACCES on the token, but a code from `instances/4891.sock`, and then `GET /raw/a.md` answered 200. Each request now carries the token: the command reads it from `<state folder>/token` with the checks of a start, through `read_token`, and sends it only after its check of the user of the mdame. The mdame compares it with `access.token` in constant time, through `same_secret`, which moved to `src/token.rs`, before it looks at the path, and again under the lock where it adds the code, since a theft may replace the token meanwhile. A missing or wrong token gets `missing or wrong token`. Decisions: a command that cannot read the token file asks no mdame: a plain one starts a new mdame, and `--reuse` fails with `let this command read the token, then try again: <path>: <reason>`. A missing token file counts as no mdame that serves the path, since each mdame that keeps its token has that file, so `--reuse` with no mdame keeps its message. A mdame whose token lasts one run takes no handoff. The `token` field defaults to an empty string, which no token equals; a `None` token on the server turns the check off, as for the HTTP requests. Two tests of `tests/handoff.rs`, a request without the token and one with a wrong token, failed before the fix with a URL, and pass with it. New tests cover a request with the current token, after a theft replaced the old one, and a command that cannot read the token file, at 0644 or missing. With the binary, in one sandboxed command: a raw request without the token or with a wrong one got the refusal, and one with the token got a URL whose code gave a 307 and the cookie. The scenario of the review, a Python process under Landlock with rights 0 to 15 handled and reads only of system folders, the workspace and the binary, got EACCES on the token, the refusal from the socket, and exit 1 from `mdame --reuse`, with the reason. The README drops the advice to deny the sockets apart from files, and says that a command must send the token. The spec describes the request and the check, says that denying reads of the state folder covers the sockets, and now states the decision of round 5 on a browser that fails to open. The changelog says that a mdame answers only the commands of the same user that send its token. Review loop, round 14: the README and Programs on this machine asked to deny a sandboxed agent reads of the state folder only, and the spec said that this covers the sockets. But the command sends the token to each socket of `instances/` whose process runs as the user, and the agent runs as the user. An agent that can write in `instances/`, in the state folder or in a folder above can bind `instances/1.sock`, which the command asks first, or take the place of `4891.sock`, and get the token from the next `mdame <path>`: a reviewer confirmed it with one account. Decided, docs only: the README, Programs on this machine, the security row of the sockets, the decision on the token and the changelog now ask to deny the agent reads and writes of the state folder, and writes of the folders that lead to it. They say why writes matter: a socket of its own gets the token, and the next start takes a token file of its own, as in 0.2.3. Also in round 14: once the token file no longer held its token, after a theft at another mdame or a deleted file and another start, a running mdame refused each handoff, and `--reuse` said `no running mdame serves it`, although that mdame may serve the path. `find` now gives `Found`: a URL, `TokenRefused` if one or more mdames refused the token and none served the path, or `Unserved`. `--reuse` then says `if a mdame serves <place>, restart it first: a running mdame refused the token, which changed after that mdame started`; a plain command still starts a new mdame. Decisions: the message says "if a mdame serves", since a mdame that refused the token may serve another folder; the reply keeps its two forms, and the command tells the refusal of the token by its text, the constant `WRONG_TOKEN`. Also in round 14: `--reuse` put `let this command read the token, then try again: ` before each reason of `read_token`, even before a refusal that says what to do, such as `delete this file, then start mdame again: others can read it`. The prefix now comes only with an error of the OS, such as EACCES at the open; `is_refusal` in `src/token.rs` tells a refusal, which `read_token` makes itself, by its lack of an OS code. Checked: a new test of `tests/handoff.rs`, a token file that holds another token, failed before the fix with `no running mdame serves it`, and passes with it; the same test shows that a mdame on a later port that serves the path still wins. The test of a command that cannot read the token file failed before the fix with the prefix before `others can read it`; it now covers a file that others can read and a link, with no prefix, and a file at 0000, with the prefix. A unit test of `src/token.rs` covers `is_refusal`. Review loop, round 15: with `--reuse`, a token file that the command could not open gave `let this command read the token, then try again: <path>: <reason>`. A sandboxed agent, set up as the docs advise, gets that message, and the natural ways to follow it are to run its `mdame` outside the sandbox or to approve a retry outside it. That command reads the token, and with `--no-open` prints a URL whose code a `curl` turns into the cookie of the token: a reviewer confirmed it end to end. The message is now `open <path> in mdame yourself: this command cannot read the token, which a running mdame needs and which a sandboxed agent must not get: <token path>: <reason>`. Decisions: the action of the user comes first; the message does not say "run it outside an agent's sandbox", since an agent may read that as a reason to ask for a retry outside its sandbox, and it says instead that a sandboxed agent must not get the token. The README, Programs on this machine, the security row of the sockets, the decision on the token and the changelog now say that an agent's `mdame` must stay in its sandbox, where `--reuse` fails, and that you must not approve a retry outside it: a `mdame` command that can read the token gives its caller a code in any URL that it prints. The README says that the line for `CLAUDE.md` is only for an agent that runs without a sandbox. Also in round 15: a missing token file counted as no mdame that serves the path, but the user may delete the file to revoke the token while a mdame runs. `--reuse` then said `no running mdame serves it` while a mdame served the path. A missing file now gives an empty token, which the command sends to each socket: each mdame refuses it with `missing or wrong token`, so `--reuse` asks to restart it, and says that no mdame serves the path only if none runs. A plain command still starts a new mdame. Checked: a new test of `tests/handoff.rs`, a running mdame with no token file, failed before the fix with `no running mdame serves it`, and passes with it; the same test then removes the socket and gets `no running mdame serves it`. The test of a token file at 0000 failed with the old message before the change, and passes with the new one. With the binary, in one sandboxed command with `XDG_STATE_HOME` in a temp folder: `--reuse` handed off with the token, asked to restart the mdame once the token file was gone, gave the new message for a token file at 0000, and said that no mdame serves the path once the mdame stopped. Review loop, round 16: two reviewers confirmed that Claude Code's sandbox on Linux does not deny a read of a folder with EACCES: it puts an empty tmpfs in place of the folder, and `/dev/null` in place of a file. With the state folder denied, `--reuse` found no token and no socket, and said `start mdame in a folder that holds <path> first: no running mdame serves it`, which is false, and asks an agent to start a server. With the token file alone denied, `token_of` refused a character device, and `--reuse` said `<token path>: delete it, then start mdame again: it is not a file`, which asks to delete the real token file and would lock every browser out. Decided: in `--reuse` only, a missing token file with no mdame to ask now gives `open <path> in mdame yourself, or start mdame in a folder that holds it: this command found no token and no mdame to ask, maybe because a sandbox hides the state folder <state folder>` (`in it` for a folder), since the command cannot tell a hidden state folder from one where no mdame ran. A token file that a check refuses gives `open <path> in mdame yourself: this command cannot use the token file <token path>: <reason>`, without the advice to delete it: a start warns about that file already. An open that fails keeps its message, and `no running mdame serves it` now comes only after the command read the token. A plain command still starts a new mdame in each case. Decisions: each refusal of `read_token` is now a `Refusal` error in `src/token.rs`, with its advice and its reason apart: a start prints both, as before, and `refused_because`, which replaces `is_refusal`, gives the handoff the reason alone; "maybe because" marks the sandbox as a guess. Checked: a new test of `tests/handoff.rs`, an empty state folder, failed before the fix with `no running mdame serves it`, and passes with it, for a file and a folder; the test of a refused token file failed before the fix with the advice to delete the file, and now also covers a FIFO, which `token_of` refuses as it refuses `/dev/null`; the test of a missing token file now ends with the new message once the socket is gone; a unit test of `src/token.rs` checks that `/dev/null` gives `it is not a file`. With the binary, `XDG_STATE_HOME` at an empty folder gave the new message, a FIFO as the token file gave `cannot use the token file …: it is not a file`, and a plain start still warned `delete it, then start mdame again: it is not a file`. A nested bwrap, to put `/dev/null` in place of the file, fails in the sandbox of the review. Review loop, round 17: a plain `mdame <path>` of a sandboxed agent still warned `the token lasts one run: <token path>: delete it, then start mdame again: it is not a file` when the sandbox put `/dev/null` in place of the token file, which asks to delete the real file and lock every browser out. Decided: for a file that is not a regular file only, the advice of `token_of` is now `if a sandbox did not put it in place of the token file, delete it, then start mdame again`. The condition comes first, the reason stays last, and the advice never asks to run mdame outside a sandbox; the refusals of a link, of a file that others can read and of a file with no token keep their advice. The test of a FIFO in `src/token.rs` now matches the whole advice: it failed before the fix with `delete it, then start mdame again: it is not a file`, and passes with it.
- 7, a tab and the editor follow a file that moves as a removal and a creation: on macOS, FSEvents never tells the side of a rename, so since the disk check of milestone 11, a rename gives `removed` and `created`, in either order, maybe in two batches. The page now pairs them, on every platform, with no change to the server's events. When the view or the editor finds its file gone, the page fetches `/api/source` of each path created up to 2 s before or after, and follows the one that holds what it showed: the view's source, or the editor's base version. The view replaces its address and keeps its scroll. The editor keeps its text, its unsaved edits and its undo history. `moves.ts` holds the window, the candidates and the state of a gone file; `bun test` covers the candidates and the times, and the state with a stub of `fetch`: both orders, two copies, other content, a file that comes back, a file left, and the limit of candidates. Decisions: the `to` of a `renamed` counts as created, for a program that writes a file through a temporary file. Over 10 candidates, only those with the name of the file count, so a folder moved on macOS costs few requests. A file with no source in the view, an image or a file over 1 MB, is not followed. The editor asks before it shows its gone notice, so that the notice does not show for a moment. A save refused because the file moved meanwhile says "Save again". Checked in headless Chromium, through the harness, with copies and removals on Linux: the view follows a copy and a removal in one batch, with its scroll, in two batches in either order, and a copied folder. It follows neither of two copies, nor a file with other content. A vim save, and a file written again after its removal, keep the view on the file. `mv` still gives `renamed`. The editor with unsaved edits follows the file and keeps them, and Ctrl+S saves to the new path. After the gone notice, it follows a file created later. With two copies or other content, the notice stays. The checks of the follow fail with the build from before. Not checked on macOS: there is no Mac here, and no test drives the page with FSEvents. Kept from the open point that this item closes: for some seconds after the creation of a file, FSEvents keeps reporting it, so a write gives `created` and costs a reload of the tree. Measured on an Intel Mac with macOS 15.7.9, on 8 and 9 November 2026.
- 8, `e` opens the editor where the view is: `e`, Edit and Revisions take the line of the first block whose top is in the view, and the editor opens with that line at its top and the cursor at its start. Esc, `:q` and Back scroll the view so that the block that holds the editor's top line is at its top, through `blockAt`, as `#L<line>` does, and the address keeps its `#…`. The line goes through an optional argument of `mount`, and back through `closedAt` in `main.ts`; `topline.ts` holds the two reads of the view. Decisions: a block that starts above the top edge does not count, as the plan says. At the top of the view or of the editor, the other side starts at its top, so that front matter stays in sight. The line wins over the `#…` target. A blank top line in the editor shows the block above it, as `blockAt` does for a search match. Checked in headless Chromium, through the harness, on a file of 330 lines: `e` from the middle of the view, after `#L101`, and `r` with the line at the top of the editor and the cursor at its start, the preview on the same block; Esc, Back and `:q` with the block of the editor's top line at the top of the view; a text file and the top of a file with front matter at line 1. The checks of `e` and Esc fail with the build from before. Review loop: inside a long code block at the end of a file, no block starts in the view, and `e` opened the editor at line 1: `viewTopLine` now falls back to the innermost block that holds the top edge. If the editor's top line was in a closed `<details>`, Esc scrolled to the box of the hidden block, 649 px past what the editor showed: `showLine` now goes up to the nearest ancestor that `checkVisibility()` calls visible. Checked in headless Chromium, through the checks `edit-last-block` and `details-close`, which failed before the fix; the earlier checks of `e`, Esc, Back, `:q` and the details still pass. Round 2: closing the editor at the top of its text recorded no line, so the view went to the `#…` of the address: after `/view/where.md#L201`, `e`, a scroll of the editor to its top and Esc, the view came back at L201. `topLine()` now gives 0 at the top of the editor, and `showLine` scrolls the view to its top for line 0, so the top wins over the `#…`, as the line does; the address keeps its `#…`. The check `edit-where-top-hash` in headless Chromium failed before the fix, at scrollTop 3961; with it, the view shows its top, and the earlier checks of `e`, Esc, Back, `:q`, the details and a text file still pass. Round 4: inside a tall block that is not the last, `e` opened the editor at the next block, which starts below the view: the first block whose top was below the top edge won, wherever it was. `topBlock` in `topline.ts` now also requires that top to be above the bottom of the view, so that the block that holds the top edge counts; `bun test` covers it with lists of boxes, and failed on four of five tests with the old rule. The check `edit-tall-block` in headless Chromium, at scrollTop 1500 in a code block of 200 lines followed by 40 paragraphs, opened the editor at line 208, the first paragraph, before the fix, and at line 5, the fence, with it; in an image of 3000 px, line 7 before and line 5 with it. The earlier checks of `e`, Esc, Back, `:q`, the details and a text file still pass. Round 6: the side-by-side layout of diff mode hides the editor with `display: none`, so its `scrollTop` read 0 and `topLine()` gave 0: closing the editor there, by Back or by a click on its file in the sidebar, showed the top of the view. The editor now keeps the line at its top in `Open.top`, measured at each of its scroll events while it has a box, and starting as the line that it opened at; `topLine()` measures again if the editor has a box, and gives that line otherwise. Decision: the last line measured, not no line, since the view is drawn again after the editor, and no line would show its top or its `#…`. The check `side-by-side-back` in headless Chromium, with `mdame:side-by-side` at `true`, presses `h` at Paragraph 74, then Back, and opens the editor, scrolls it, opens Revisions from the status bar, then clicks the file in the sidebar: both showed the top of the view before the fix, and show the block of the editor's line with it. The earlier checks of `e`, Esc, Back, `:q`, the details, a tall block, a text file, vim and the moves of the editor still pass.
- 9, the content of a closed `<details>` counts as hidden: the scroll sync, the outline and the change bars test `checkVisibility()`, not `getClientRects()`. In Chromium, that content keeps a box, laid out below the summary as if the block were open. Checked in headless Chromium, through the harness, on a file with a closed `<details>` of two headings and 16 paragraphs, then 30 paragraphs before the next heading. With the build from before, the outline highlighted "Hidden one" once the summary was 100 px above the top, the bar of a changed paragraph inside showed, and the editor opened after the block had the preview 14 paragraphs further down. With the fix, the outline highlights "First", the bar hides until the block opens, and the preview shows the editor's top line. On the 64,000 elements of the dense 1 MB file, `checkVisibility()` takes 38 ms, and `getClientRects()` 200 ms. Review loop, round 16: the milestone called `checkVisibility()` in 6 places, which Safari has from 17.4 only, while the page worked in Safari 17.0. On Safari 17.0 to 17.3, the outline threw a TypeError before the highlighting, the diagrams and the bars. `isShown` in the new `web/src/shown.ts` calls `checkVisibility()` where the browser has it, and else tests `getClientRects()`, as main did; the 6 places call it. Checked: a `bun test` of `isShown` with stub elements, with and without `checkVisibility`, failed before the module existed, and passes. A new check of the harness, `no-check-visibility`, deletes `Element.prototype.checkVisibility` before the page loads, opens a file with a closed `<details>`, scrolls to a section, changes a block and opens the editor. With the build from before, the page threw `checkVisibility is not a function`; with the fix, it throws nothing, the outline highlights the section, the bar of the changed block shows, and the editor opens at the line of the view. The 4 other checks of `<details>` in the harness still pass.
- 10, an empty tree names the ignore file that emptied it: `tree::walk` returns the message of the terminal as an error when a bad ignore file at or above the root refuses the whole folder, and `/api/tree` sends it in `refused` on the root. The page adds "mdame left out the whole folder, because <file> <why>." under its empty-folder line. The watcher takes a refusal as an empty walk, as before. Decisions: `refused` holds the text after "the tree is empty: ", so that the page can say "because"; a refused subfolder gives none. `tests/tree.rs` covers a FIFO `.gitignore` and an `.ignore` over 16 KiB at the root, and a refused subfolder; a unit test covers an `.ignore` above the root. Checked in headless Chromium, through the harness, on a folder with a FIFO `.gitignore`: the empty page names it, and once the FIFO is removed, the tree comes back and the page says "Choose a file in the sidebar." The check of the page fails with the build from before.
- 11, the nits of the image paste: `mapPlace` in `paste.ts` moves the place of an upload through the edits made meanwhile, with `ChangeSet.mapPos`. Text typed at the edges of a selection stays out of it, so the link replaces the selection and text typed right after it stays. Text typed at a cursor goes after the link, and text typed over the whole selection stays after the link, as before. The links go in the order of the pastes: each paste waits for the insertion of the one before. A place at or over the links of an earlier paste goes after them, and its links start a line; the change carries the earlier place in an annotation. A failed paste or drop keeps its error apart from the other errors of the editor: a paste or a drop that saves all its images clears it, a save that succeeds too, and any other error wins over it. Decisions: the save error wins, rather than both showing, since the status bar has room for one line. A selection over the point of an earlier paste keeps its text before that point, so that no link replaces another. `bun test` covers `mapPlace`. Checked in headless Chromium, through the harness, with synthetic paste events and uploads delayed by a stub of `fetch`: a good paste after a bad type clears the error; a bad type after a failed save keeps the save error; two pastes at one cursor, with equal delays and with a slow first upload, give the two links in order, one per line; a selection replaced by a slow upload, with `!` typed after it, gives the link then `!`; a paste after a paste still starts a line. The checks fail with the build from before, except the last, which checks the behaviour from before.
- 12, a time limit for slow request headers and for idle connections: `src/serve.rs` replaces `axum::serve` with an accept loop of its own, which serves each connection with hyper's HTTP/1 builder and a `header_read_timeout` of 10 s (`LIMITS.header`). hyper starts that timer when a connection opens, and each time a kept-alive connection goes idle, so the 10 s close idle connections too. A WebSocket leaves hyper's HTTP/1 state at its upgrade, so the timer does not close it. hyper and hyper-util became direct dependencies, at the versions that axum had locked: the build pulls no new crate. Decisions: one limit of 10 s for the headers and for idle connections, not 60 s for idle ones, since hyper ties the two. After an accept error other than a client that left, the loop pauses 1 s, as axum does, so that a lack of file descriptors does not spin it. The serve function takes the limit as a parameter, for the tests. `tests/serve.rs` serves the router with a limit of 300 ms: a request with no end of headers, and a connection idle after its answer, close after the limit. Both tests failed with `axum::serve`, which kept the connections open past 2 s. `tests/ws.rs` serves through the same loop, and a socket idle for 4 times a limit of 100 ms still gets the next event. Review loop: hyper has no limit on writes, so a client that pipelined requests and read none of the answers held its connection: after 14 s, it was still open with 985 KB in the server's Send-Q. `WriteLimit` in `src/serve.rs` wraps each connection: a write that sends no byte for 30 s fails with `TimedOut`, and hyper closes the connection. It holds for the WebSocket too, after the upgrade. `Limits` now carries both limits, so that the tests make them short. `tests/serve.rs` pipelines requests from a socket with a small receive buffer and never reads, and `tests/ws.rs` sends events to a socket that reads nothing: both failed before the fix, and each connection now closes after the limit of 300 ms. An idle WebSocket that reads its events stays open past several limits. With the binary, the script of the review found the connection closed by the server after 35 s. Round 4: this bullet named the limit `HEADER_TIMEOUT`, the constant of 300 ms in `tests/serve.rs`; the 10 s of mdame are `LIMITS.header` in `src/serve.rs`. Review loop, round 12: the changelog said that a program can no longer hold connections open for good, and the spec named only a flood of new connections. The header limit starts again after each answer, so a client without the token kept a connection open for 32 s with a request every 8 s, each answered with 403; a client that reads a byte within each 30 s keeps its connection too. Both texts now say that the limits close a connection that sends nothing or reads nothing, and that a client that keeps sending requests keeps its connections, which only a limit on the number of connections would stop. Review loop, round 19: the WebSocket kept axum's limits of 64 MB for a message and 16 MB for a frame, though the page sends no message, and the server collected each frame of a message that did not end, with no time limit. With `--read-only`, 5 sockets that each sent 56 MB of one unfinished message took the resident memory from 17 MB to 346 MB, still held after 45 s. Decided: a frame or a message over 4 KiB closes the socket (`MESSAGE_LIMIT` in `src/ws.rs`), since the page sends only control frames, of 125 bytes at most. tungstenite checks the size of a frame at its header, so it closes the socket before it reads the payload. The fix found a second leak of the same kind: tungstenite answers each ping with a pong, and keeps the pongs that the client does not read in its write buffer, which had no limit. 4 sockets that sent pings for 10 s and read nothing took the memory from 8 MB to 3.8 GB, held until the write limit of 30 s. Decided: the write buffer of a socket holds at most 256 KiB (`WRITE_BUFFER_LIMIT`), the 128 KiB that tungstenite fills before it writes, and room for one event. Over it, tungstenite keeps only the last pong, and an event that does not fit fails and closes the socket, or else the write limit closes it after 30 s. A tab that reads its events never gets near the limit: each send waits until its event is written. Three new tests of `tests/ws.rs` failed before the fix and pass with it: a frame header that announces 1 MB, one message of 64 frames of 1 KiB, and 20 MB of pings that the client does not read, then an event. Without `max_frame_size`, the first one still fails. Against the release binary with `--read-only`, the script of the review now gets a reset at its first frame: the memory went from 8.3 MB to 8.6 MB, and no socket stayed open. The pings of 4 sockets for 10 s, 3.7 GB in all, took it from 8.3 MB to 10.7 MB.
- 13, opens that a FIFO cannot block: `open_regular` in `src/workspace.rs` opens a file through the `Dir` with `O_NONBLOCK`, through cap-std's `custom_flags`, then checks that the open file is a regular file before any read. `open_file` in `document.rs`, which the view, `/raw`, the source, the save, the search and the revisions use, and the open of a snapshot in `history.rs` go through it. A FIFO swapped in after the check of the path now fails at once with "not a file", instead of a thread that waits for a writer; the save no longer holds the lock of every save meanwhile. Decisions: the check of the path before the open stays, so that mdame opens no FIFO unless one is swapped in, since the open of a FIFO frees a writer that waits for a reader. The opens with `create_new` (a new file, an image, a snapshot, `.mdame/.gitignore`) stay as they were: they never open a file that exists. The walker's own opens of the ignore files cannot take the flag: a new open point. `tests/fifo.rs` swaps a file for a FIFO and back, through hard links and renames, while 2,000 views, saves or reads of a revision run: before the change, each of the three tests found a thread that waited on the FIFO after 5 s; after it, they end in 0.3 s, and 1,413 of 2,000 views met the FIFO. `tests/routes.rs` sends each route that takes a path to a FIFO named `fifo.md`, in a thread with its own runtime, so that a regression fails after 5 s instead of hanging the suite: with both checks taken out, it failed so.
- 14, watches that follow no link: on Linux, `watch_folders` in `src/watch.rs` watches each folder through the debouncer's `update_paths`, with `WatchPathConfig::with_dereference_symlinks(false)`, for which notify 9 adds `IN_DONT_FOLLOW`. A link that replaced a folder between the walk and its watch is watched as the link itself: a change behind it sends nothing, and a link to a hung mount cannot block the watcher. `vanished` and `denied` read the `source` of the `UpdatePathsError`, so they keep their behaviour. Decisions: one `update_paths` call per folder, not one batch, so that the loop and its error handling stay as they were; on inotify, a batch saves nothing. macOS keeps its recursive watch of the root, since notify reads the setting on inotify only, and the watcher drops the events of any folder that the walk did not find, a link included. This also closes the open point of milestone 5 on a folder replaced by a link right after its creation. The open point on `exists()` in notify-debouncer-full on macOS stays: it belongs upstream. A unit test gives `watch_folders` a folder of the walk that a link to another folder has replaced, then writes a file behind the link, then one in the root: before the change, the batches up to the second file held `ws/a/through-link.md`; after it, they do not. `cargo test --test watch` passed 3 times in a row, and the unit tests of the watcher 5 times. Review loop: `IN_DONT_FOLLOW` covers only the last part of the path, so a folder below one that became a link is still watched through it, and a change behind the link sends its events, until the next walk drops that watch. A script of the review showed it with inotify: the watch of `ws/a/b`, added after `ws/a` became a link, got the creation of a file outside the workspace. The spec now says so; the code stays as it is. Review loop, round 11: the changelog and the WebSocket section of the spec still said, with no limit, that live updates no longer follow a link that replaced a folder; both now say that this covers only that folder, and not the folders below it, which the next walk drops.
- Review loop, outside the items: the token file, from milestone 6, was read by name, then its mode checked in a second lookup by name, and the branch where another start made the file first read it with no check. An account that can write in the folder that holds a link to the state folder could flip the link to a folder of its own with a token that it chose, at mode 0644: the read took its file and the check the real one, so mdame used its token. The review reproduced it in 6 of 60 starts. `src/token.rs` now holds the token code, moved out of `app.rs` first. `kept_token` opens the file once, with `O_NOFOLLOW` and `O_NONBLOCK`, checks the open file with `fstat`: a regular file of the current account that no group or other account can read, then reads that same file, on both branches. Decision: the state folder and each folder above it also pass the checks of the handoff, through `private_folder` in `src/safe_path.rs`, which makes a missing folder under the real path that it checked, and the token file is used through that real path. The open alone stops a token of another account, but the folder checks keep mdame from writing a new token in a folder of another account, and keep one rule for the state folder; the cost is a token for one run under a folder above at 0775, where the handoff is off already. If a check fails, the token lasts one run, with a warning that names the file or the folder, and a theft's new token is not kept either. A unit test with a thread that flips the link between a state folder with a private token and one with a token at 0644 took the open token in 42 of 2000 starts before the fix, and in none after it. New unit tests cover the checks on the open file, with another file renamed over the name between the open and the read, a link and a FIFO in place of the file, a parent at 0777, and a state folder at 0755 made 0700 before the token goes in it. Round 5: with a user private group and a umask of 002, as on Debian and Ubuntu, `mkdir -p ~/.local/bin` leaves `~/.local` at 0775, and the check of the folders above refused any group that can write: each start warned "the token lasts one run: others can write in …/.local …", the handoff was off, and each tab got 403 after a restart, where 0.2.3 kept the token. `writer` in `src/safe_path.rs` now lets a group write in the state folder, in `instances/` and in each folder above if it is the user private group of the account, as Debian's patch of OpenSSH's StrictModes does: the primary group of the process, whose name in `/etc/group` is the name of the account in `/etc/passwd`, with no other member, and no other account in `/etc/passwd` whose primary group it is. `src/private_group.rs` parses the two files by hand, as glibc does, in pure functions: no new crate, and rustix has no `getpwuid`. If a file or a line is missing, as for an account of LDAP, the rule stays strict. Others may still write only with the sticky bit. A warning on a folder that another group can write in now says "the group <name> can write in …", rather than "others". Decisions: the check of the other accounts whose primary group it is comes from Debian's patch, beyond the rule of the review; a group that `/etc/group` does not name shows as its number. A unit test of `src/token.rs` with a folder above at 0775, and a test of `tests/handoff.rs` with a folder above at 0775 or a state folder at 0770, each under the primary group of the account, failed before the fix, with "others can write in"; with it, the token is kept, the mdame listens and `--reuse` hands off. Where the primary group is not private, as on most CI runners, the same tests check the warning that names the group; a run with `is_private_group` forced to false took that branch here, and passed. Unit tests cover the parse: a private group, a group with another member or another account in it, a name that differs, a gid that is not the primary one, missing lines and malformed lines. The case at 0770 of the test of a state folder that others can write in moved to the new test. With the binary, `XDG_STATE_HOME` under a `.local` at 0775 of the group of the account: no warning, a token file at 0600, and `--reuse` handed off. Round 6: with the handoff (see item 6), the token drops the check of the folders above the state folder. An account that can write in one can at worst lead mdame to write a new token in a folder of its own, in a 0600 file of the user, which it cannot read; and a token file that it puts there is its own, which the check of the open file refuses. `kept_token` reads the file first, as 0.2.3 did, and makes the state folder 0700 only before it writes a new token, through `private_folder` in `src/config.rs`; the path of the file is no longer a real path. A unit test with a folder above at 0775, as a umask of 002 leaves `~/.local`, and at 0777 failed before the change, with "others can write in …, which has no sticky bit", and keeps the token with it, as on `main`. The tests of the open file, of the link that flips and of two starts at once still pass; the tests of a folder above at 0777 that refuses the token, and of the private group, are gone. Round 7: the claim that such an account can at worst make mdame write a token that it cannot read was false. On macOS, an inheritable ACL of a folder that the account made goes onto the token file, and `st_mode` does not show it; on Linux, a FUSE mount with `allow_other` does the same; and a link can send the token into a synced folder. Decided: this is outside the threat model, as for OpenSSH, which refuses keys in such folders. The spec, the comment of `kept_token` and the README now state the precondition: only the user may write in the folders that lead to the state folder. The exposure already existed in 0.2.3.
- Review loop, round 18, outside the items: `/raw` read a file whole into memory, up to 64 MB, at each request. Against the binary with `--read-only -H 0.0.0.0` and a file of 60 MB, 30 connections that each asked for it and then read nothing took the resident memory from 16 MB to 1.99 GB within 3 s, and held it for the 30 s of the write limit. A git repository often holds a pack file of tens of MB under `.git/objects/pack/`, which `/raw` serves. `/raw` now sends the file that `open_regular` opened in chunks of 64 KiB, through `FileBody` in `src/file_body.rs`: a body of hyper over a tokio file, from the `fs` feature of tokio, which adds no crate. The answer has the `Content-Length` of the file at its open. The limit of 64 MB and its 413 are gone: they came only from the read of the whole file. This replaces two open points: stream `/raw`, from the review of milestone 4, and `HEAD /raw`, which read the file only to answer whether it exists, from the review of milestone 5. A `HEAD` now opens the file and reads nothing, since axum drops the body of the `GET` unread. Decisions: the answer sends the length of the file at its open at most, and a file that gets shorter during the answer ends it with an error, so that hyper closes the connection. The spec now says that a program that writes the file in place during the answer, as mdame's own save does, can give a mix of old and new bytes (see Raw files under Design decisions). The changelog says that a raw file over 64 MB now opens. Three tests of `tests/raw.rs` failed before the fix: a file of 64 MB and 1 byte got 413 for a `GET` and for a `HEAD`, and a file of 1 MB came in one chunk. With the fix, each file comes in chunks of 64 KiB at most, with its length, and the `HEAD` gets the length and no body. Unit tests of `FileBody` cover the chunks, a file that grows and a file that gets shorter during the answer. The reviewer's script, run again on a debug build: the resident memory went from 18 MB to 1.99 GB within 3 s before the fix, and from 18 MB to 38 MB with it. With curl, the `HEAD` gave the length of 60,000,000, and the `GET` gave the same bytes as the file.

Review loop, from 6 to 10 December 2026: one simplify pass, then rounds of a code reviewer and a security reviewer. Rounds 1 to 7 ran on 6 and 7 December, and rounds 8 to 10 on 9 and 10 December. The fixes of each round are in. The loop goes on, and this paragraph gets the final count of rounds when it ends. The log is in `target/review/m15/review-loop/log.md`, outside git. Decisions that Kamal may want to revisit:

- The handoff trusts the uid of the process at the other end of the socket, from the kernel, and not the rights of the folders on the way.
- Only the user may write in the folders that lead to the state folder: a precondition, as for OpenSSH, and not a check. An account that can write in one can get the token, as in 0.2.3.
- `--read-only` hides Vim keys and Spellcheck in View options, since both act on the editor only.
- `cp a.md b.md && rm a.md` makes the view of `a.md` follow `b.md`, as a rename would: the page cannot tell a copy and a removal from a move.
- The quote of `q` holds a line more than the selection after a nested code block in a tight list item, and near raw HTML that spans lines.
- `mise run dev` passes `-p 4891`, so that a running mdame does not take the handoff, and the dev server starts.
- For Kamal to decide: `/raw` serves each regular file of the folder, also those that the tree hides, such as `.env`, `.git/config` and the snapshots in `.mdame/history/`, to anyone with the token. This is the behaviour from before milestone 15, so it stays for 0.3.0; the README and the spec now say what a share on the network exposes. See Open points.

Release (item 16): `Cargo.toml` says 0.3.0, and the section of 0.3.0 in `CHANGELOG.md` has the date of 7 December 2026, which Kamal sets to the day of the release. The runbook is `~/dev/claude/runbooks/2026-12-07-mdame-release-0.3.0.md`. `THIRD-PARTY-LICENSES-RUST.txt` does not change: hyper and hyper-util became direct dependencies, but were in the lock already.

## Next

1. Kamal pushes the branch, opens the pull request, merges it once CI passes on Linux and macOS, and releases 0.3.0 with the runbook.
2. The Show HN.

## Open points

- From the review loop of milestone 15, for Kamal to decide: `/raw` serves each regular file of the folder, also those that the tree hides: gitignored files such as `.env`, `.git/config`, and the snapshots in `.mdame/history/`. Anyone with the token reads them, and on a share with `-H 0.0.0.0`, the token travels over plain HTTP. Making `/raw` refuse what the tree hides would change what a link can open, such as an image in a gitignored folder. The README and the spec warn about it since round 10.
- From the review loop of milestone 15, for later: `scrollToHash` in `view.ts` may scroll to the hidden box of a search match (`#L<line>`) inside a closed `<details>`, as item 9 fixed for the scroll sync, the outline and the change bars. The code is the same as on `main`.
- From item 13 of milestone 15, for later: the walker of the tree opens the ignore files itself, with a plain open of `std`. A FIFO swapped in between mdame's check of an ignore file and the walker's open blocks a thread of the walk, and the walk keeps the lock that every walk takes, so the tree and the watcher stop. mdame's own read of the first line of a `.git` file and of `commondir`, in `tree.rs`, has the same window. A fix needs the `ignore` crate to take open files, or mdame to read the ignore files itself and give the walker their globs.

- From the check of `/dev/fd` on sachamac, on 19 November 2026: on macOS, a link to `/dev/fd/<n>` itself, with no name after it, can pass the check by path.
  - If `<n>` is a regular file of 16 KiB or less when mdame checks the link, the check accepts it. When the walker opens the link, it gets a copy of what `<n>` names by then.
  - For a socket, the copy reads the bytes that the other end sent. A closed `<n>` gives "Bad file descriptor", which the check refuses.
  - The case needs a race between the check and the walk. Kamal decided on 19 November 2026 to release 0.2.3 without a fix.
  - Not checked: what the walker does with a socket. Tokio's sockets do not block, so the read is expected to give an error or a browser's WebSocket bytes, not a hang.
- From the review of milestone 14, for later:
  - The filter's results could be rows of the virtual tree too. The arrow keys, the focus and the current file would then follow one model, with no branch on the filter.
  - The server could count the words, and send the count in `/api/file`: the first count of a file still runs the segmenter in the tab, after the paint.
- From the review of milestone 3: screen readers do not hear the filter's arrow-key choice. `aria-selected` needs the listbox pattern, and a listbox may hold only options: the copy-path button beside each result breaks it. Left open on 10 November 2026, in the design session of commit 1 of milestone 12.
- Nits deferred by the review of milestone 12:
  - The word count joins the text of each element with a space, so inline code, a link or a footnote mark inside a word counts as a word of its own.
  - From the pass of `/simplify`: `font.ts` repeats the shape of `width.ts`; `LABELS` in `theme.ts` repeats the names of `BUILT_INS`; `droppedName` repeats the extensions of `TYPES`; `EDGE` in `wide.ts` repeats the padding of the article; the font rule of the side-by-side panes could move into `palette`.
- From the review of milestone 12, for later:
  - One layout pass for an article, in the order outline, wide blocks, bars, from one observer. Today three `ResizeObserver`s and calls between the modules give the order, and one resize may lay out the wide blocks twice.
  - Side by side builds a new `MergeView` at each choice of a revision. It could replace the text of the left pane instead, as for the open point of milestone 7 on `choose()`.
- From the review of milestone 13, for later:
  - On macOS, notify-debouncer-full calls `exists()` on each rename, and holds its lock meanwhile. `exists()` follows a link, so a renamed link to a hung mount could stop live updates. 0.7 did the same. The fix belongs upstream: `symlink_metadata()`. Until then, "The watcher follows no symlink" in the spec holds for mdame's own checks only.
- From the release of 0.1.1: `brew audit` asks for a `test do` block in the formula that dist writes, such as one that runs `mdame --version`. dist cannot write it: the formula template of dist 0.33.1 has no `test do` block, and no setting for one, as checked on 11 November 2026. A step after the publish job could add it to the formula in the tap.
- From milestone 10, the watcher:
  - Hiding many folders stays slow: notify-debouncer-full 0.8 still drops each watch with a pass over all the watches.
  - A gitignored file in a folder that the tree shows still sends events, so the list of changes can show a markdown file that the tree hides.
  - A change to `.git/info/exclude`, or to the global gitignore, updates the watches only at the next walk.
  - A folder renamed over an empty shown folder, from a hidden folder or from outside the workspace, sends nothing, and is not watched again until an overflow or a restart: notify-debouncer-full 0.7 drops the creation and the removal of one path in one batch. `main` watched it, through notify's recursive watch. Only a program that calls `rename` on a folder does it; `mv` moves the folder into the empty one. A fix: keep each folder's inode from the walk, and watch again a folder whose inode changed, at the next walk.
  - notify-debouncer-full keeps a root for each folder that mdame ever watched, even after notify dropped its watch: it has no call to drop one. In 0.7, each new watch scanned the roots, so over a long session with many folders made and removed, watching got slower. Since milestone 13, 0.8 searches them, so only their memory stays.
- dist's shell installer, from 0.33.0: in a flat layout such as `~/.local/bin`, it migrates any `<install dir>/env` that matches dist's template, so it takes over the env file of another tool that dist built, such as uv. Report it to axodotdev/cargo-dist: the migration should touch only an env file that this app wrote. mdame is no longer affected: `4a20fb7` dropped the shell installer, so the report is all that is left.
- From the review of milestone 9, for later:
  - On vfat, the short names `CLAUDE~1` and `MDAME~1`, and a trailing dot such as `.git.`, pass the name check. On HFS+, so do names with an ignorable code point, such as `.mdam\u{200C}e`: macOS editing, new in milestone 10, makes it reachable. Git guards the same aliases. Not checked.
  - A git worktree in a hidden folder that is not gitignored, such as Claude Code's `.claude/worktrees/`, shows its copy of the repository in the tree, the search and the list of changes. Decided on 6 November 2026: no option of mdame's own. The README says to list such a folder in `.ignore` or `.git/info/exclude`.
- Nits deferred by the review of milestone 9:
  - `marks()` costs blocks × lines, and the outline's `entries()` costs marks × headings. A crafted file can block the tab for seconds at each change.
  - The version last seen follows a rename only for the file on screen.
  - "Last seen" of a file that was not UTF-8 holds U+FFFD, and its Restore writes them.
  - A blank line that splits a paragraph in two gets no bar.
  - A list item added two lines above another change gets a "changed" bar, not "added": the line diff merges the two changes. Found by check 4 of the manual checklist.
  - `forget()` keeps the article that the editor replaced in memory until the next file shows.
  - `highlight` in `search.ts` could return the `Part` type of `sidebar.ts`. The `write` helper of the search tests copies the one of the tree tests.
- Nits deferred by the review and the over-engineering check of milestone 8:
  - The `failed` flag of `editor.ts` may say no more than `editor.openPath() === null` on an editing route. Needs a browser check of a reconnection during a mount.

- From the comment cleanup, for later:
  - The server could send each batch of the watcher as one WebSocket message. The page could then react once for each batch, instead of waiting 50 ms at three places for the events of one save. Decided on 18 November 2026: a design session comes first. It settles whether a save that splits over two batches of the debouncer still needs the timers, and what a tab with the old page code does with the new messages.
- From the review of milestone 7, for later:
  - The panel's error line and Restore button copy the dialog's `errorLine()` and button styles.
- Nits deferred by the review of milestone 7:
  - A link inside the history, such as `.mdame/history/a.md -> b.md`, joins the revisions of two files.
  - Choosing a revision with the keyboard moves the focus to the page body.
  - With `snapshots_per_file = 0`, a save in diff mode keeps the diff of a revision that it pruned.
  - An `id` over 255 bytes gives 500 "File name too long", not 404.
- From the review of milestone 6, for later:
  - Above about 55,000 distinct lines, or a changed middle of 160,000 lines, the silent reload replaces the whole text and the cursor jumps. A patience diff would lift the limit.
  - The editor uses the markdown language for every file family.
  - `split.ts` copies the sidebar's resize handle and its CSS.
  - The check after our own save downloads the whole file to compare its `ETag`. `If-None-Match` and a 304 would skip the body.
- Nits deferred by the review of milestone 6:
  - Ctrl+B and Ctrl+I: a marker next to a backslash is escaped; Ctrl+I strips the stars inside a code span; between `**a**` and `**b**`, Ctrl+B merges them. Neither undoes itself when a `*` is inside the selection or right next to it.
  - The editor's status bar has no Copy path or Copy content. It is rebuilt at each keystroke, so Save loses the focus and an error is announced again. A failed disk check leaves its error until a save succeeds.
  - The view's notice for a 1–8 MB file says "Open it in the editor" for a hidden file that is not markdown, or for a file that is not UTF-8.
  - A file rewritten during editing as non-UTF-8, or past 8 MB, gives a status error or a 413, and no notice.
  - Two quick Backs with unsaved edits open two dialogs. `e`, a `#…` link in the preview, then Esc leave [view, edit, view] in the history.
  - Ctrl+S on non-Latin keyboard layouts (not checked).
  - mdame writes `.mdame/.gitignore` only when it creates `.mdame`.
  - A save that writes nothing still opens the file for writing, so inotify reports `IN_CLOSE_WRITE`.
  - A text full of control characters escapes past the 32 MB body limit.
  - `history::snapshot` keeps a branch for paths with no extension, which the editor's routes refuse.
  - Tests: five permission tests fail as root; `tests/source.rs` and `tests/save.rs` repeat one table.
- Development only: `/assets` sends an `ETag` but no `Cache-Control`, so after a rebuild Chrome may reuse its cached `main.js` for one page load without asking the server. This misled one browser check in milestone 6. Release builds are not affected, since their files change only with the binary.
- Backup branches, to delete once they are no longer needed: `backup/before-typescript` and `backup/m4-viewing-before-typescript` (the JavaScript history, before the rewrite of 18 October 2026), `backup/m4-before-dist-fix`, `backup/m6-before-import-fixup`, and `backup/m6-before-history-rewrite` (milestone 6 before its review commits were regrouped, 25 October 2026).
- From the review of milestone 5, for later:
  - No test fails if `with_follow_symlinks(false)` is removed: the event filter hides it, and only the number of inotify watches shows it. To check again since `2f2a6e9`: with a watch per folder, the setting may change nothing on Linux.
- `mise run dev -- -v`: argument passing to mdame not checked yet.
- `web/src/sidebar.ts` holds 790 lines since the virtual tree of milestone 14, past the 400 lines at which the spec asks to discuss a split. The rows of the tree could go into a module of their own, with the state that `mount` keeps in its closures.
- Handlers all live in `server.rs`; the spec's `api.rs` + `api/` split (`files.rs`, `history.rs`, `workspace.rs`) is not done. Do it when `server.rs` gets hard to read, in a commit of its own.
- Debug builds render a dense 1 MB markdown file in about 10 s. If `mise run dev` feels slow, `[profile.dev.package."*"] opt-level = 2` optimizes the dependencies only.
- From the review of 18 October 2026, for later:
  - Usability: unknown `/api/*` routes and wrong methods should use the spec's error shape; `-p 80` gets 403.
- From the review of milestone 3, for later:
  - Sidebar: `mount` and `setupLayout` return controller objects instead of setting module-level functions.
  - Big workspaces: latinized names computed once for the filter. The limit on the filter results, the cached icons and a faster `/api/tree` came in milestone 10.
- From the second review of the performance fixes, and the run of the manual checklist of milestone 10, for after 0.1.0:
  - Server: one walk for the tabs that ask at the same time. Today, N tabs wait N walks.
  - Morph: match the equal nodes of the middle before the pairs by position, so that an open `<details>` stays open when blocks change on both sides of it.
  - Mermaid: the cache holds 50 drawings, so a file with more diagrams misses on each one. A Gantt chart keeps the width of its first drawing. The diagrams on screen keep their theme until the next render.
