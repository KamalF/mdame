import { isolateHistory } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { syntaxHighlighting } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { Compartment, type Extension, Prec, Text } from "@codemirror/state";
import { keymap, type Panel, runScopeHandlers, showPanel } from "@codemirror/view";
import { classHighlighter } from "@lezer/highlight";
import { basicSetup, EditorView } from "codemirror";
import { type ApiError, etagOf, fetchSource, isHeld, Latest, send, type Source } from "./api.ts";
import { lineBreakOf, reactToDisk, reloadChanges } from "./disk.ts";
import { FIRST, formatKeys } from "./format.ts";
import { pasteImages } from "./paste.ts";
import * as preview from "./preview.ts";
import { setupResize } from "./resize.ts";
import * as revisions from "./revisions.ts";
import { type Anchor, anchorTable, lineToTop, topToLine } from "./scrollsync.ts";
import { type Queue, serial } from "./serial.ts";
import { isShown } from "./shown.ts";
import { spellcheck } from "./spellcheck.ts";
import { load, store } from "./storage.ts";
import { onVimFailure, setVimCommands, vimApplied, vimMode } from "./vim.ts";
import { editorClosed, lastSeen, message } from "./view.ts";

/** How the editor opens. */
export interface Opening {
  /** In diff mode. */
  revisions?: boolean;
  /** The source line to show at the top, with the cursor at its start. */
  line?: number;
}

/** What the status bar shows while editing. */
export interface EditorState {
  path: string;
  modified: number;
  dirty: boolean;
  error: string | null;
  preview: boolean;
  revisions: boolean;
}

interface Open {
  path: string;
  view: EditorView;
  split: HTMLElement;
  previewPane: HTMLElement;
  /** The version on disk that the text started from: a save sends it in
   * `If-Match`. */
  base: string;
  saved: EditorView["state"]["doc"];
  /** The file is gone from disk: the text is in no file, so leaving asks
   * first. */
  gone: boolean;
  modified: number;
  /** The file's own line break: CodeMirror's text uses `\n` only. */
  lineBreak: string;
  /** Saves and disk checks run one at a time: a check that reads the file
   * while a save writes it could reload the text from before the save. */
  queue: Queue;
  error: string | null;
  /** Why a paste or a drop failed: the other errors win over it. */
  pasteError: string | null;
  /** The line at the top of the editor when it last had a box, as
   * `topLine` gives it. */
  top: number;
}

/** A theme colour mixed into the background, so the selection below shows. */
function tint(name: string, percent: number): string {
  return `color-mix(in srgb, var(${name}) ${percent}%, transparent)`;
}

/** CodeMirror's base theme is light: these follow the page's palette, dark too. */
const palette = EditorView.theme({
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--fg)" },
  ".cm-selectionBackground": { background: "var(--selection)" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground": {
    background: "var(--selection)",
  },
  ".cm-activeLine": { backgroundColor: tint("--fg", 4) },
  ".cm-gutters": {
    backgroundColor: "var(--bg-sunken)",
    color: "var(--fg-muted)",
    borderRight: "1px solid var(--border)",
  },
  // A tint, since a theme may give --bg-raised the colour of the gutter.
  ".cm-activeLineGutter": { backgroundColor: tint("--fg", 4) },
  // The completion list: its text has the page's colour.
  ".cm-tooltip": { backgroundColor: "var(--bg-raised)", border: "1px solid var(--border)" },
  // The panels: the notice of a change on disk, and the search.
  ".cm-panels": { backgroundColor: "var(--bg-sunken)", color: "var(--fg)" },
  ".cm-panels-top": { borderBottom: "1px solid var(--border)" },
  ".cm-panels-bottom": { borderTop: "1px solid var(--border)" },
  ".cm-textfield": { backgroundColor: "var(--bg)", border: "1px solid var(--border)" },
  ".cm-button": {
    background: "var(--bg-raised)",
    border: "1px solid var(--border)",
    "&:active": { background: "var(--hover)" },
  },
  ".cm-selectionMatch": { backgroundColor: tint("--accent", 15) },
  "&.cm-merge-b .cm-changedLine, .cm-inlineChangedLine": { backgroundColor: tint("--success", 12) },
  "&.cm-merge-b .cm-changedText": { background: tint("--success", 30) },
  "&.cm-merge-a .cm-changedLine, .cm-deletedChunk": { backgroundColor: tint("--danger", 12) },
  "&.cm-merge-a .cm-changedText, &.cm-merge-b .cm-deletedText, .cm-deletedChunk .cm-deletedText": {
    background: tint("--danger", 30),
  },
  "&.cm-merge-b .cm-changedLineGutter, .cm-inlineChangedLineGutter": {
    background: "var(--success)",
  },
  "&.cm-merge-a .cm-changedLineGutter, .cm-deletedLineGutter": { background: "var(--danger)" },
});

/** The editor's look, which the panes of the side-by-side layout share. */
const look: Extension = [
  basicSetup,
  palette,
  // GitHub-flavoured, as the view renders it.
  markdown({ base: markdownLanguage, codeLanguages: languages }),
  syntaxHighlighting(classHighlighter),
  EditorView.lineWrapping,
];

let open: Open | null = null;
const notice = new Compartment();
const mounts = new Latest();
let onState: (state: EditorState) => void = () => {};

function report() {
  if (!open) return;
  onState({
    path: open.path,
    modified: open.modified,
    // Undoing back to the saved text clears the dot.
    dirty: isDirty(),
    error: open.error ?? open.pasteError,
    preview: previewOn,
    revisions: revisions.isShown(),
  });
}

/** Kept here as well: the browser may refuse to store it. */
let previewOn = true;

/** The last mount failed: its reason is on screen, and no editor is. */
let failed = false;

/** A disk check asked for while a mount waits for its file: the file may
 * have changed after the mount read it. */
let missed = false;

export function mountFailed(): boolean {
  return failed;
}

/** Opens `path` in `el`, as `opening` asks. If it fails, `el` shows the
 * reason. */
export async function mount(
  el: HTMLElement,
  path: string,
  listener: (state: EditorState) => void,
  opening: Opening = {},
) {
  unmount();
  const signal = mounts.next();
  onState = listener;
  failed = false;
  missed = false;
  let source: Source;
  try {
    source = await fetchSource(path);
  } catch (error) {
    if (signal.aborted) return;
    failed = true;
    message(el, (error as ApiError).message);
    return;
  }
  if (signal.aborted) return;
  const view = new EditorView({
    doc: source.content,
    extensions: [
      vimMode(),
      keymap.of(formatKeys),
      Prec.highest(
        EditorView.domEventHandlers({ keydown: (event, view) => runScopeHandlers(view, event, FIRST) }),
      ),
      look,
      notice.of([]),
      revisions.diffMode.of([]),
      spellcheck(),
      pasteImages(
        () => open?.path ?? path,
        (message) => {
          if (open?.view !== view) return;
          open.pasteError = message;
          report();
        },
      ),
      EditorView.updateListener.of((update) => {
        if (!update.docChanged || !open) return;
        report();
        revisions.textChanged(update.changes);
        // While mdame is away, the last preview stays: a reconnection
        // renders it again.
        if (!isHeld()) preview.update(open.path, () => update.state.doc.toString());
      }),
    ],
  });
  const host = document.createElement("div");
  host.className = "mdame-editor";
  host.append(view.dom);
  const divider = document.createElement("div");
  divider.className = "mdame-divider";
  const previewPane = document.createElement("div");
  previewPane.className = "mdame-preview";
  const split = document.createElement("div");
  split.className = "mdame-split";
  // Another tab may have changed it.
  previewOn = load("mdame:preview", previewOn);
  split.classList.toggle("preview-hidden", !previewOn);
  split.append(host, divider, previewPane);
  setupResize(split, divider, {
    label: "Editor width",
    key: "mdame:split",
    min: 0.2,
    max: 0.8,
    initial: 0.5,
    step: 0.05,
    scale: 100,
    sizeAt: (x, width) => x / width,
    apply: (fraction) => split.style.setProperty("--split", String(fraction)),
  });
  el.replaceChildren(split);
  // The file may have lost lines since the view showed it.
  const line = opening.line === undefined ? 0 : Math.min(opening.line, view.state.doc.lines);
  if (line > 0) {
    const at = view.state.doc.line(line).from;
    view.dispatch({
      selection: { anchor: at },
      effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 0 }),
    });
  }
  preview.onRender(linkScroll(view, previewPane));
  if (previewOn) preview.show(previewPane, path, source.content);
  open = {
    path,
    view,
    split,
    previewPane,
    base: source.version,
    saved: view.state.doc,
    gone: false,
    modified: source.modified,
    lineBreak: lineBreakOf(source.content),
    queue: serial(reportError),
    error: null,
    pasteError: null,
    top: line,
  };
  // Side by side hides the editor, without a scroll event: the line that
  // it showed must be known by then.
  view.scrollDOM.addEventListener("scroll", () => {
    if (open?.view === view) measureTop(open);
  });
  report();
  view.focus();
  if (opening.revisions) toggleRevisions();
  if (missed) check(open);
}

/**
 * Keeps the two panes on the same part of the document: scrolling one
 * scrolls the other. Returns the function that aligns the preview with
 * the editor, for after a render.
 */
function linkScroll(view: EditorView, pane: HTMLElement): () => void {
  const scroller = view.scrollDOM;
  // The position that this code set last on each pane: its own scroll
  // event must not move the other pane back.
  const set = new Map<HTMLElement, number>();
  /** The anchors, read once per render or change of the preview's size,
   * not at each scroll: a dense 1 MB file has 30,000 blocks. */
  let read: { table: Anchor[]; width: number; height: number } | null = null;
  // The pane for its width, its article for its height: an image that
  // loads, a `<details>` that opens. A render reads the anchors after it
  // changes the article, so the sizes then match.
  const resized = new ResizeObserver(() => {
    if (read && (pane.clientWidth !== read.width || pane.scrollHeight !== read.height)) read = null;
  });
  resized.observe(pane);

  function table(): Anchor[] {
    if (!read) {
      const origin = pane.getBoundingClientRect().top - pane.scrollTop;
      const blocks = [...pane.querySelectorAll("[data-sourcepos]")]
        // The content of a closed <details> may keep a box, laid out as if
        // the block were open: its top would be an anchor out of order.
        .filter(isShown)
        .map((el) => ({
          line: parseInt(el.getAttribute("data-sourcepos")!),
          top: el.getBoundingClientRect().top - origin,
        }));
      const height = pane.scrollHeight;
      read = { table: anchorTable(blocks, view.state.doc.lines, height), width: pane.clientWidth, height };
    }
    return read.table;
  }

  /** The source line at the top of the editor, fractional. */
  function editorLine(): number {
    const height = topHeight(view);
    const block = view.lineBlockAtHeight(height);
    const fraction = Math.min(1, Math.max(0, (height - block.top) / block.height));
    return view.state.doc.lineAt(block.from).number + fraction;
  }

  function scrollEditorTo(line: number) {
    const doc = view.state.doc;
    const number = Math.min(doc.lines, Math.max(1, Math.floor(line)));
    const block = view.lineBlockAt(doc.line(number).from);
    // Where the document starts, in the scroller's own coordinates.
    const start = view.documentTop - scroller.getBoundingClientRect().top + scroller.scrollTop;
    setScroll(scroller, start + block.top + (line - number) * block.height);
  }

  function setScroll(el: HTMLElement, top: number) {
    el.scrollTop = top;
    set.set(el, el.scrollTop);
  }

  function follow(source: HTMLElement, sync: () => void) {
    let frame = 0;
    source.addEventListener("scroll", () => {
      if (Math.abs(source.scrollTop - (set.get(source) ?? -1)) < 1) return;
      set.delete(source);
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(sync);
    });
  }

  const alignPreview = () => setScroll(pane, lineToTop(table(), editorLine()));
  follow(scroller, alignPreview);
  follow(pane, () => scrollEditorTo(topToLine(table(), pane.scrollTop)));
  return () => {
    read = null;
    const article = pane.querySelector(":scope > article");
    if (article) resized.observe(article);
    alignPreview();
  };
}

/** The height of the editor's top edge in its document. */
function topHeight(view: EditorView): number {
  return view.scrollDOM.getBoundingClientRect().top - view.documentTop;
}

/** The line at the top of the editor: 0 at the top of its text, where the
 * view shows its top too, whatever the `#…` of the address. While side by
 * side hides the editor, the line that it showed last. None if no editor
 * is open. */
export function topLine(): number | undefined {
  if (!open) return undefined;
  measureTop(open);
  return open.top;
}

/** Keeps the line at the top of the editor of `current`, if it has a box:
 * without one, its scrollTop reads 0. */
function measureTop(current: Open) {
  const { view } = current;
  if (!isShown(view.dom)) return;
  // 1 px down: the line that the editor scrolled to the top may start a
  // fraction of a pixel below the edge.
  current.top =
    view.scrollDOM.scrollTop === 0
      ? 0
      : view.state.doc.lineAt(view.lineBlockAtHeight(topHeight(view) + 1).from).number;
}

/** The file moved to `to`: the editor follows it, with its text, its
 * unsaved edits and its undo history. The revisions stay under the old
 * name, so diff mode closes. */
export function rename(to: string) {
  if (!open) return;
  open.path = to;
  // Both render the preview again: it resolves relative links and images
  // from the path. Another program made the rename: the focus stays.
  if (revisions.isShown()) closeRevisions(false);
  else if (!isHeld()) refreshPreview();
  report();
}

/** Renders the preview again, after a reconnection: a render that failed
 * while mdame was away left its error on screen. */
export function refreshPreview() {
  if (!open || !previewOn || revisions.isShown()) return;
  preview.show(open.previewPane, open.path, open.view.state.doc.toString());
}

export function togglePreview() {
  if (!open) return;
  previewOn = !previewOn;
  store("mdame:preview", previewOn);
  open.split.classList.toggle("preview-hidden", !previewOn);
  if (!previewOn) preview.stop();
  else if (!isHeld()) preview.show(open.previewPane, open.path, open.view.state.doc.toString());
  report();
}

export function unmount() {
  if (open && !open.gone) {
    const { path, saved, lineBreak } = open;
    editorClosed(path, saved.sliceString(0, saved.length, lineBreak));
  }
  mounts.abort();
  revisions.hide();
  preview.stop();
  // Its listener holds the closed editor and its whole text.
  preview.onRender(() => {});
  open?.view.destroy();
  open = null;
}

/** Diff mode: the text against a revision, with the list of revisions in
 * the place of the preview. */
export function toggleRevisions() {
  const current = open;
  if (!current) return;
  if (revisions.isShown()) {
    closeRevisions();
    return;
  }
  preview.stop();
  current.split.classList.add("diff-mode");
  const actions = {
    close: closeRevisions,
    restore: (id: string, content: string) => restore(current, id, content),
    saved: () => current.saved,
    lastSeen: () => lastSeen(current.path),
    look,
    notice: () => current.view.dom.querySelector(".mdame-disk-notice") !== null,
  };
  current.split.append(revisions.show(current.view, current.path, actions));
  report();
}

export function closeRevisions(focus = true) {
  const current = open;
  if (!current || !revisions.isShown()) return;
  revisions.hide();
  current.split.classList.remove("diff-mode");
  if (!isHeld()) refreshPreview();
  report();
  if (focus) current.view.focus();
}

export function revisionsShown(): boolean {
  return revisions.isShown();
}

/** The path in the editor, or null when it is closed. */
export function openPath(): string | null {
  return open?.path ?? null;
}

export function isDirty(): boolean {
  return open !== null && (open.gone || !open.view.state.doc.eq(open.saved));
}

export function focus() {
  open?.view.focus();
}

/** Ctrl+S and the Save button. With no edit, nothing is written: a save
 * writes one line break on each line, so it would rewrite a file with
 * mixed line breaks. */
export function save() {
  if (open && isDirty()) write(open);
}

let closer: () => void = () => {};

/** `:q` and `:wq` of vim mode close the editor through `close`. */
export function onClose(close: () => void) {
  closer = close;
}

let follower: (path: string, base: string) => Promise<boolean> = async () => false;

/** `follow` runs when a check finds the file gone, with the version that
 * the text started from. It tells whether the editor followed the file to
 * a new path: on macOS, a rename comes as a removal and a creation. */
export function onGone(follow: (path: string, base: string) => Promise<boolean>) {
  follower = follow;
}

setVimCommands({
  save,
  close: () => closer(),
  // Closes after the save: if it fails, the edits are unsaved, and the
  // close asks first.
  saveAndClose: () => {
    if (!open) return;
    save();
    open.queue("close", async () => closer());
  },
});

onVimFailure((reason) => {
  if (!open) return;
  open.error = reason;
  report();
});

/** In vim mode, Esc in the editor goes back to normal mode: it does not
 * close the editor. Without the code of vim mode, Esc closes it. */
export function ownsEscape(): boolean {
  return !!open?.view.hasFocus && vimApplied(open.view.state);
}

/** If a write is asked for during another one, it runs next. A dropped
 * write would lose the text typed meanwhile, and Overwrite would move the
 * base without a write. */
function write(current: Open) {
  current.queue("save", async () => {
    const doc = current.view.state.doc;
    try {
      const response = await send(
        "PUT",
        `/api/file?path=${encodeURIComponent(current.path)}`,
        { content: doc.sliceString(0, doc.length, current.lineBreak) },
        { "If-Match": current.base },
      );
      const saved: { modified: number } = await response.json();
      // The text typed during the save is still unsaved.
      current.base = etagOf(response);
      current.saved = doc;
      current.gone = false;
      current.modified = saved.modified;
      current.error = null;
      current.pasteError = null;
      if (open === current) {
        setNotice(current, null);
        revisions.refresh();
      }
    } catch (error) {
      const { code, message } = error as ApiError;
      // The file changed or went away on disk: the notice tells which.
      if (code === "precondition_failed") await compare(current, true);
      else current.error = message;
    }
    if (open === current) report();
  });
}

/** Writes the entry `id` of the list over the file, then takes its text as
 * Reload does: Ctrl+Z brings back the text from before, unsaved edits too. */
function restore(current: Open, id: string, content: string) {
  // Per entry: the queue drops a waiting task asked for again.
  current.queue(`restore ${id}`, async () => {
    try {
      const { method, url, body, headers } = revisions.restoreRequest(
        current.path,
        id,
        content,
        current.base,
      );
      const response = await send(method, url, body, headers);
      const restored: { modified: number } = await response.json();
      if (open !== current) return;
      reload(current, { content, version: etagOf(response), modified: restored.modified });
      setNotice(current, null);
      current.error = null;
    } catch (error) {
      current.error = (error as ApiError).message;
    }
    if (open !== current) return;
    // The text from before the restore is now the newest revision.
    revisions.refresh();
    report();
  });
}

/** Compares the file on disk with the editor's text, after an event about it. */
export function checkDisk() {
  // With no mount waiting, the next mount clears it.
  if (open) check(open);
  else missed = true;
}

function check(current: Open) {
  current.queue("check", () => compare(current, false));
}

/** `refused`: the server refused a save with 412 just before. */
async function compare(current: Open, refused: boolean) {
  const path = current.path;
  let disk: Source | null = null;
  try {
    disk = await fetchSource(path);
  } catch (error) {
    if ((error as ApiError).code !== "not_found") {
      current.error = (error as ApiError).message;
      if (open === current) report();
      return;
    }
  }
  if (open !== current) return;
  // Before the notice, which would show for a moment.
  if (disk === null && !current.gone && (await follower(path, current.base))) {
    if (refused) current.error = "Save again: the file moved on disk during the save.";
    report();
    return;
  }
  // The file moved meanwhile: the move asks for a check of its new path.
  if (open !== current || current.path !== path) return;
  current.gone = disk === null;
  const reaction = reactToDisk(disk, current.base, isDirty());
  if (reaction.kind === "reload") reload(current, reaction.disk);
  setNotice(current, reaction.kind === "notice" ? noticePanel(current, reaction.disk) : null);
  // The same text came back on disk, by a rename for example: no notice,
  // but the save did not happen.
  if (refused && reaction.kind === "ignore") {
    current.error = "Save again: the file was replaced on disk during the save.";
  }
  // A save from another tab adds a revision.
  revisions.refresh();
  report();
}

/** Ctrl+Z undoes the reload alone, which brings back the unsaved edits. */
function reload(current: Open, disk: Source) {
  const { view } = current;
  view.dispatch({
    changes: reloadChanges(view.state.doc.toString(), disk.content),
    annotations: isolateHistory.of("full"),
  });
  current.base = disk.version;
  current.saved = view.state.doc;
  current.modified = disk.modified;
  current.lineBreak = lineBreakOf(disk.content);
  report();
}

function setNotice(current: Open, panel: Panel | null) {
  current.view.dispatch({
    effects: notice.reconfigure(panel ? showPanel.of(() => panel) : []),
  });
  if (panel) revisions.showInline();
}

/** `disk` is null when the file is gone: Recreate takes the place of Reload
 * and Overwrite. */
function noticePanel(current: Open, disk: Source | null): Panel {
  const dom = document.createElement("div");
  dom.className = "mdame-disk-notice";
  dom.setAttribute("role", "alert");
  const text = document.createElement("span");
  text.textContent = disk ? "This file changed on disk." : "This file was deleted on disk.";
  dom.append(text);
  if (disk) {
    const reloadButton = noticeButton(
      "Reload",
      "Replace your edits with the file on disk. Ctrl+Z brings them back.",
    );
    reloadButton.addEventListener("click", () => {
      reload(current, disk);
      setNotice(current, null);
      // "Last seen" compares with the text on disk.
      revisions.refresh();
      current.view.focus();
    });
    const overwrite = noticeButton(
      "Overwrite",
      "Save your text over the file on disk. Its current text is kept as a revision.",
    );
    overwrite.addEventListener("click", () => {
      current.base = disk.version;
      write(current);
      current.view.focus();
    });
    dom.append(reloadButton, overwrite);
  } else {
    const recreateButton = noticeButton("Recreate", "Create the file again with your text.");
    recreateButton.addEventListener("click", () => {
      recreate(current);
      current.view.focus();
    });
    dom.append(recreateButton);
  }
  return { dom, top: true };
}

function recreate(current: Open) {
  current.queue("recreate", async () => {
    try {
      const created = await send("POST", "/api/file", { path: current.path });
      current.base = etagOf(created);
      // The file on disk is empty: the text is unsaved until the save lands,
      // so leaving asks first.
      current.saved = Text.empty;
      current.gone = false;
    } catch (error) {
      current.error = (error as ApiError).message;
      if (open === current) report();
      return;
    }
    // Asked for once the file exists. If a save was queued before this
    // task, an earlier call would merge into it, and that save runs too
    // early.
    if (open === current) write(current);
  });
}

function noticeButton(label: string, title: string): HTMLButtonElement {
  const button = document.createElement("button");
  button.className = "mdame-status-button";
  button.textContent = label;
  button.title = title;
  return button;
}

addEventListener("beforeunload", (event) => {
  if (isDirty()) event.preventDefault();
});

// Cmd/Ctrl+S saves from anywhere on the page, not only from the editor,
// and never opens the browser's own save dialog. Caps Lock gives "S".
addEventListener("keydown", (event: KeyboardEvent) => {
  if (!open || event.key.toLowerCase() !== "s" || !(event.ctrlKey || event.metaKey)) return;
  if (event.altKey || event.shiftKey) return;
  event.preventDefault();
  save();
});
