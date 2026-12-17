# Changelog

## 0.3.0 - 2026-12-17

### Added

- `mdame PATH`, where a running mdame already serves `PATH`, opens a new tab
  on that mdame, then exits: no second server starts. A mdame serves its
  folder and each file in it, at any depth. With `-p`, `-H` or `--read-only`,
  mdame always starts a new server.
- `--reuse` fails if no running mdame serves `PATH`, so that an agent can show
  you a file without a server that outlives its command.
- `--read-only` refuses every change to the files, and the page offers no
  editor and no new file.
- `n` creates a file, in the folder of the row of the sidebar that has the
  focus, or else in the folder of the open file.
- `q` copies the lines that you select as a markdown quote, with the path and
  the line numbers, such as `docs/plan.md:3-4`, to paste into an agent.
- A `[keys]` table in `config.toml` changes the keys of the page. The shortcut
  help and the tooltips name the keys that you chose.
- View options turns on Vim keys in the editor. `:w` saves, `:q` closes the
  editor, and `:wq` and `:x` save, then close.

### Changed

- `e` opens the editor at the place of the view, and Esc shows the view at the
  place of the editor.
- A bad ignore file no longer hides its folder or empties the tree. A
  `.gitignore` or `.ignore` that is not a regular file hides nothing, and in
  one over 16 KiB, the lines of the first 16 KiB count. The terminal names the
  file.
- With the revisions side by side, the notice of a change on disk shows above
  the two panes, which stay on screen.
- If the file changed on disk during your edits, Restore only puts the revision
  in the editor, and Overwrite then saves it.
- `mdame --help` names the default port and address.
- When mdame restarts on the folder of a tab with another version, with or
  without `--read-only`, or with other keys, the tab reloads. A tab that 0.2.3
  opened does not: reload it after the upgrade.

### Fixed

- On macOS, when another program renames the open file, the tab and the editor
  follow it. The editor keeps your unsaved edits and the undo history.
- The `info/exclude` of a git submodule now applies.
- On Linux, a `.gitignore` change that hides many folders no longer stops the
  live updates for a while. With 15,000 folders, 6,600 of them hidden, the next
  change showed after 44 s, and now shows after 0.2 s.
- The content of a closed `<details>` no longer moves the editor's preview,
  the highlight of the outline or the change bars, as if the block were open.
- An edit above the text that you read no longer moves that text when the
  outline shows. In Safari, this needs version 27 or later.
- In a short window, the shortcut help opens at its top, not at its end.
- A fast drag of the edge of the sidebar no longer stops at its first step, and
  no longer drops the link of a file into the editor.
- Text that you type while a pasted or dropped image uploads now stays: its
  link goes in at the cursor once the image is saved. The links of two pastes
  come in the order of the pastes. The error of a failed paste goes away after
  a paste or a save that succeeds.

### Security

- mdame closes an HTTP connection that sends no request within 10 s or that
  stays idle for 10 s, and any connection that reads nothing of its answers
  for 30 s. A program that keeps sending requests, or reads its answers
  slowly, still keeps its connections. A tab that reads nothing for 30 s, as
  in a stopped browser, connects again. A tab keeps the connection of its
  live updates open while idle, since it carries the events: such a
  connection now holds about 6 KiB, not 134 KiB.
- mdame sends a raw file in chunks as it reads it, so a client that asks for
  large files and reads them slowly no longer makes mdame hold each file in
  memory. A raw file over 64 MB now opens too.
- A client that asks for many trees or searches and leaves before the answers
  no longer delays the view of a file or the tree, and no longer makes mdame
  keep its connections open. The walks of the folder run one at a time, up to
  16 requests wait for their turn, with no thread, and each waits 10 s at
  most. A request past either limit gets 503: the tree keeps what it shows and
  asks again after a pause, and the search says to try again. A tab aborts its
  request of a tree when it asks for a newer one, so that its own trees do not
  fill the queue. A request whose client left never walks the folder, if mdame
  sees that the client left; otherwise it waits 10 s at most. 15,000 searches
  in 2 s delayed the next view by 108 s, and 14,000 that announced a body that
  they did not send kept 14,000 connections open and delayed the next tree by
  150 s.
- A client that asks for many views of a file and leaves before the answers
  no longer makes mdame hold the memory of each render. Files render two at a
  time, up to 16 requests wait for their turn, and each waits 10 s at most. A
  request past either limit gets 503: the view keeps what it shows and asks
  again after a pause, and the preview of the editor keeps its last render. 8
  views of a crafted table of 1 MB took 3.4 GB, and now take 0.9 GB.
- A client of the live updates can no longer make mdame hold a large message
  that it sends, or the answers to its pings that it does not read. The page
  sends no message, so a message over 4 KiB closes the connection.
- A FIFO put in place of a file after mdame checked it no longer blocks the
  view, a save, the search or the revisions, nor, for an ignore file, the tree
  and the live updates: mdame refuses it at once.
- On Linux, live updates no longer follow a link that replaced a folder: a
  link to a mount that does not answer cannot block them. This covers only
  the folder that became the link, not the folders below it: mdame still
  watches these through the link, and such a mount can block live updates.
- mdame opens the token file once, without following a link, and checks that
  same file. As with a file that others can read, it refuses a token file of
  another account, a link and a FIFO: the token then lasts one run, with a
  warning.
- Only you may write in the folders that lead to the state folder, such as
  `~/.local`: an account that can write in one can get the token. This was
  already so in 0.2.3.
- If your agent runs in a sandbox, deny it reads and writes of the whole state
  folder, and writes of the folders that lead to it. An agent that can write
  there can get the token, as in 0.2.3. The folder now also holds the one-use
  codes of `mdame PATH`, and a code gives the token. Keep its `mdame` in the
  sandbox too, where `--reuse` fails: outside it, a `mdame` command gives its
  caller a code in any URL that it prints.

## 0.2.3 - 2026-11-19

### Fixed

- On Linux, with a folder of about 15,000 folders open, the page no longer
  fetches the whole tree every 2 seconds while nothing changes.
- When mdame cannot create its history folder, such as in a read-only folder
  or on a full disk, a save gives the reason, such as "Permission denied". It
  said "No such file or directory".
- On Linux, a `.gitignore` link or a `gitdir:` line through `/proc/self/fd`
  could block the tree, or take memory until the system stopped mdame. mdame
  now refuses an ignore file whose path goes through a file system of the
  kernel, such as procfs.
- The checks of the ignore files now cover the `.git` file of a git worktree
  or a submodule, and the files that it leads to. A `commondir` that was a
  FIFO blocked the tree.
- When a bad ignore file at or above the folder emptied the tree, live
  updates stopped until mdame restarted, even after a fix of the file. They
  now come back once the tree shows again.

## 0.2.2 - 2026-11-12

### Changed

- On a large folder, the sidebar builds only the rows in view. With a folder
  of 1,300 files open, a drag of the sidebar no longer stutters, and opening
  a folder or a search result no longer pauses the page.
- When a large file changes on disk, the page colours and draws only the
  blocks that changed. The word count comes after the page shows, and counts
  only the blocks that changed.
- Scrolling a long file, or the editor of a large file with its preview, no
  longer measures each heading or block at each frame. In the editor of a
  1 MB file, a scroll frame takes a tenth of the time.
- The preview of a text over 1 MB shows its notice without sending the text
  to mdame at each typing pause.
- The browser's find in page no longer finds the files of the sidebar that
  are out of view. The filter finds files by name.

### Fixed

- The error of a failed Mermaid diagram no longer counts in the word count.

## 0.2.1 - 2026-11-12

### Fixed

- On macOS, a folder deleted outside mdame now leaves the tree at once.
- On a large folder, live updates start at once: 0.8 s for 15,000 folders,
  instead of 12 s.
- A change to a `.gitignore` or `.ignore` updates the tree: the folders and
  files that it hides leave it without a reload of the page.
- On Linux, when another program renames the file open in the editor, the
  editor follows it, with your unsaved edits and the undo history.
- Ctrl+S with no edit no longer rewrites the file. In a file with mixed line
  breaks, it changed the line breaks.
- The editor no longer misses a change on disk that comes while it opens the
  file. The next save said that the file changed on disk.
- After mdame came back, one failed check could make the page refuse each
  action with "Try again once mdame is back". The page now checks again.
- A reload shows your theme at once, without a flash of the system's theme.
- Copy content works in Safari.
- A crafted table of 256 KB no longer takes 72 s to render: comrak 0.59
  renders it in 2 s.
- The watcher no longer follows symlinks to check folders: a link to a hung
  network mount could stop live updates.

### Changed

- Cargo builds mdame with Rust 1.91 or later.

## 0.2.0 - 2026-11-11

### Added

- The arrow keys move in the sidebar tree: ↑ and ↓ between the rows, → and
  ← to open and close a folder. In the empty filter, ↓ goes to the tree.
- Diff mode shows the revision and the text side by side. The button is in
  the header of the revisions panel.
- View options has a Font choice: Mono shows the content in IBM Plex Mono.
- Wide tables, code blocks, Mermaid diagrams and images grow past the text
  column, and the text keeps its width.
- The Catppuccin themes, Latte, Frappé, Macchiato and Mocha, and the Minimal
  themes, light and dark, are built in.
- Paste or drop an image into the editor of a markdown file: mdame saves it
  beside the file, and links it at the cursor.
- Ctrl+P prints the file alone, in the Light theme.
- The status bar shows the words of a markdown file, and its reading time.

### Fixed

- The focused row of the sidebar tree is easy to see: its focus ring showed
  only its four corners.

## 0.1.1 - 2026-11-10

### Fixed

- On macOS, live updates now see a deleted file, a renamed file and a save
  through a temporary file. The tab still does not follow a renamed file, and a
  deleted folder stays in the tree until you reload the page.
- A `.gitignore` or `.ignore` that is a FIFO, a link to a device such as
  `/dev/zero`, or a file over 16 KiB, no longer makes mdame hang or run out of
  memory. mdame leaves out the folder that holds it, with a warning. Past
  1 MiB of ignore files in all, it also leaves out the folders that hold the
  rest. If such a file is in the folder that mdame opens, or in a folder above
  it, the tree is empty.
- The search panel cuts a line over 200 characters around its match. A
  minified file no longer makes a search answer of tens of MB.

### Security

- If the folder that mdame opens is hidden or in a hidden folder, such as
  `~/.claude` or a worktree in `.claude/worktrees/`, the tree and the editor
  take markdown only, as they do in hidden folders below it. mdame does not
  open a folder in `.git` or `.mdame`.
- The API and the raw files answer only the mdame page itself, an address
  that you type, and programs such as curl. A request that a browser sends for
  another page gets 403, such as for an image on a page of another local
  server.

### Added

- A favicon.
- `rust-version`: on an older Rust, Cargo says that mdame needs Rust 1.89.

### Release

- The binaries are stripped of their symbols, which makes them about 30%
  smaller.
- Each archive has an attestation of its build, which
  `gh attestation verify` checks.
- The archives carry `NOTICE`, and the licence texts of the Rust crates in
  `THIRD-PARTY-LICENSES-RUST.txt`.

## 0.1.0 - 2026-11-08

The first release: a markdown viewer and editor in the browser, beside the
terminal. The page updates when a file changes on disk, and marks the blocks
that changed since you last saw them. The editor keeps revisions. The status
bar lists the files that changed, such as the plan that an agent writes. A
search panel, an outline, and light, dark and user themes. On Linux and macOS;
on macOS, live updates have known issues.
