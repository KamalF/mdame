import "../styles/fonts.css";
import "../styles/base.css";
import "../styles/layout.css";
import "../styles/components.css";
import { api, errorFrom, exists, isBusy, isHeld, request, setHold, type State } from "./api.ts";
import { ChangeList, changesItem } from "./changelist.ts";
import { copyButton, copyFailure, writeClipboard } from "./copy.ts";
import { askNewFile, confirmDiscard } from "./dialogs.ts";
import type { EditorState, Opening } from "./editor.ts";
import { applyFont } from "./font.ts";
import { icon, iconButton } from "./icons.ts";
import { bindKeys, firstKey, hint, isPlainClick, setBindings } from "./keys.ts";
import * as live from "./live.ts";
import * as moves from "./moves.ts";
import { copiedNote, selectionQuote } from "./quote.ts";
import { reloadReason } from "./reload.ts";
import { openSearch } from "./search.ts";
import { openHelp } from "./shortcuts.ts";
import * as sidebar from "./sidebar.ts";
import * as theme from "./theme.ts";
import { viewTopLine } from "./topline.ts";
import * as view from "./view.ts";
import { applyWidth } from "./width.ts";
import { articleWords, PER_MINUTE, wordLabel } from "./words.ts";

// The editor and CodeMirror load on the first edit: they are more than
// half of the page's code. Until then, nothing is open in the editor.
let editor: typeof import("./editor.ts") | undefined;
let editorLoad: Promise<typeof import("./editor.ts")> | undefined;

function loadEditor() {
  editorLoad ??= import("./editor.ts").then(
    (module) => {
      module.onClose(stopEditing);
      module.onGone((path, base) =>
        pairing.gone(editorFollower, path, (found) => found.version === base),
      );
      return (editor = module);
    },
    (error) => {
      // The next edit tries again: mdame may be back.
      editorLoad = undefined;
      throw error;
    },
  );
  return editorLoad;
}

/** The path of the file open in the editor, if any. */
function editedPath(): string | null {
  return editor?.openPath() ?? null;
}

const app = document.getElementById("mdame-app") as HTMLElement;
const status = document.getElementById("mdame-status") as HTMLElement;

const fileStatus = document.createElement("span");
fileStatus.className = "mdame-file-status";

const changes = new ChangeList();
const changesStatus = changesItem(
  openFile,
  () => {
    changes.clear();
    changesStatus.update(changes.paths);
  },
);

function showStatus(state: State) {
  const workspace = document.createElement("span");
  workspace.textContent = state.workspace.root;
  const version = document.createElement("span");
  version.className = "mdame-version";
  version.textContent = state.version;
  status.replaceChildren(
    workspace,
    fileStatus,
    changesStatus.el,
    version,
    iconButton(
      "Keyboard shortcuts",
      "keyboard",
      () => openHelp(state.version, readOnly),
      hint("Keyboard shortcuts", "help"),
    ),
    theme.themeButton(state.themes, state.read_only),
  );
}

/** The last word count, which stays on screen while a live update counts
 * again. */
let counted: { path: string; label: string | null } | undefined;

function showWords(words: HTMLElement, label: string | null) {
  words.textContent = label;
  words.hidden = label === null;
}

function showFileStatus(path: string, file: view.FileView) {
  const name = document.createElement("span");
  name.textContent = path;
  const modified = document.createElement("span");
  modified.textContent = new Date(file.modified * 1000).toLocaleString();
  const copyPath = copyButton({ label: "Copy path", iconName: "link", text: () => path });
  fileStatus.replaceChildren(name, modified);
  const article = content.querySelector<HTMLElement>(":scope > article");
  // A file too large to show holds only the notice.
  if (file.family === "markdown" && !file.too_large && article) {
    const words = document.createElement("span");
    words.title = `Reading time at ${PER_MINUTE} words a minute`;
    showWords(words, counted?.path === path ? counted.label : null);
    fileStatus.append(words);
    // After the paint: counting 1 MB of text blocks the tab when the file
    // opens.
    requestAnimationFrame(() =>
      setTimeout(() => {
        // Another status replaced this one.
        if (!words.isConnected) return;
        counted = { path, label: wordLabel(articleWords(article)) };
        showWords(words, counted.label);
      }),
    );
  }
  fileStatus.append(copyPath);
  if (file.editable) {
    fileStatus.append(
      iconButton("Edit", "pencil", () => startEditing(path), hint("Edit", "edit")),
      iconButton("Revisions", "recent", () => startEditing(path, true), hint("Revisions", "revisions")),
    );
  }
  if (view.copiesContent(file)) {
    const content = async () => {
      const response = await request(view.rawUrl(path));
      if (!response.ok) throw errorFrom(response.status, null);
      return response.text();
    };
    fileStatus.append(copyButton({ label: "Copy content", iconName: "copy", text: content }));
  }
}

function showEditStatus(state: EditorState) {
  const name = document.createElement("span");
  name.textContent = state.path;
  const dot = document.createElement("span");
  dot.className = "mdame-unsaved";
  dot.textContent = "●";
  dot.title = "Unsaved changes";
  dot.hidden = !state.dirty;
  const modified = document.createElement("span");
  modified.textContent = new Date(state.modified * 1000).toLocaleString();
  const error = document.createElement("span");
  error.className = "mdame-status-error";
  error.setAttribute("role", "alert");
  error.textContent = state.error ?? "";
  const label = state.preview ? "Hide preview" : "Show preview";
  const preview = iconButton(label, "columns", () => editor?.togglePreview());
  preview.setAttribute("aria-pressed", String(state.preview));
  const revisions = iconButton(
    "Revisions",
    "recent",
    () => editor?.toggleRevisions(),
    hint("Revisions", "revisions"),
  );
  revisions.setAttribute("aria-pressed", String(state.revisions));
  const save = document.createElement("button");
  save.className = "mdame-status-button";
  save.title = "Save (Ctrl+S)";
  save.textContent = "Save";
  save.addEventListener("click", () => editor?.save());
  fileStatus.replaceChildren(name, dot, modified, error);
  // The revisions take the place of the preview.
  if (!state.revisions) fileStatus.append(preview);
  fileStatus.append(revisions, save);
}

const content = document.createElement("div");
content.id = "mdame-content";

let fileCount = 0;

/** `--read-only`: the page offers no editor. */
let readOnly = false;

function route(): { path: string | null; editing: boolean } {
  const edited = sidebar.pathFromUrl(location.pathname, "/edit/");
  if (edited !== null) return { path: edited, editing: true };
  return { path: sidebar.pathFromUrl(location.pathname), editing: false };
}

function editUrl(path: string): string {
  return "/edit/" + sidebar.encodePath(path);
}

let routes = 0;

/** The sidebar and the list of changes mark `path` as the open file. */
function markOpen(path: string | null) {
  sidebar.setCurrent(path);
  if (!path) return;
  changes.opened(path);
  changesStatus.update(changes.paths);
}

/** Shows what the address names: the editor, as `opening` asks, or the
 * view. */
function showRoute(opening: Opening = {}) {
  if (readOnly && route().editing) {
    history.replaceState(null, "", sidebar.viewUrl(route().path!) + location.hash);
  }
  const { path, editing } = route();
  const id = ++routes;
  markOpen(path);
  if (editing && path) {
    fileStatus.replaceChildren();
    loadEditor().then(
      (loaded) => {
        // Another route may have come during the first load.
        if (id !== routes) return;
        // Before `forget`: the editor of another file leaves it.
        loaded.unmount();
        view.forget(path);
        loaded.mount(content, path, showEditStatus, opening);
      },
      () => {
        if (id !== routes) return;
        view.forget(path);
        view.message(content, "Reload the page once mdame is back: the editor did not load.");
      },
    );
  } else {
    closeEditor();
    showContent(path);
  }
}

/** The line at the top of the editor that closed last, 0 at the top of its
 * text: the view of its file starts there. */
let closedAt: { path: string; line: number } | null = null;

/** Closes the editor and keeps its top line for the view. It also
 * cancels a mount that waits for its file. */
function closeEditor() {
  const path = editedPath();
  if (path !== null) {
    const line = editor!.topLine();
    closedAt = line === undefined ? null : { path, line };
  }
  editor?.unmount();
}

async function mayLeaveEditor(): Promise<boolean> {
  return !editor?.isDirty() || (await confirmDiscard());
}

/** Set when `e` opened the editor over the view of the same file: closing
 * goes back to that view rather than adding to the history. */
let editingFromView = false;

function startEditing(path: string, withRevisions = false) {
  const line = view.shownPath() === path ? viewTopLine(content) : undefined;
  history.pushState(null, "", editUrl(path));
  editingFromView = true;
  showRoute({ revisions: withRevisions, line });
}

/** The file that the view shows, if the editor may open it: as the Edit
 * button. */
function editableShown(): string | null {
  const { path, editing } = route();
  if (!path || editing || view.shownPath() !== path || !view.shownFile()?.editable) return null;
  return path;
}

/** `h` and `r`: diff mode, from the view too. */
function toggleRevisions() {
  if (route().editing) {
    editor?.toggleRevisions();
    return;
  }
  const path = editableShown();
  if (path) startEditing(path, true);
}

async function stopEditing() {
  const { path, editing } = route();
  if (!editing || !path || !(await mayLeaveEditor())) return;
  // A rename during the dialog moved the editor.
  const closed = editedPath() ?? path;
  closeEditor();
  if (editingFromView) {
    editingFromView = false;
    history.back();
  } else {
    history.replaceState(null, "", sidebar.viewUrl(closed));
    showRoute();
  }
}

function showContent(path: string | null) {
  // While the discard dialog of a Back is open, the address already names
  // the next page but the editor is still on screen.
  if (editedPath() !== null) return;
  const line = closedAt?.path === path ? closedAt.line : undefined;
  closedAt = null;
  fileStatus.replaceChildren();
  if (path) view.showFile(content, path, line).then((file) => file && showFileStatus(path, file));
  else view.showNothing(content, fileCount === 0, sidebar.refusal());
}

function refreshContent(path: string) {
  if (editedPath() !== null) return;
  view.refreshFile(content, path).then((file) => {
    if (file) showFileStatus(path, file);
    // Not found now: the old time and copy buttons would be wrong.
    else if (view.shownPath() === undefined && path === sidebar.pathFromUrl(location.pathname)) {
      fileStatus.replaceChildren();
    }
  });
}

let contentTimer: ReturnType<typeof setTimeout> | undefined;
/** One of the events of the coming render removed the open file, or a
 * folder that holds it. */
let removedSoon = false;

/** A save often arrives as several events in one batch: they share one
 * render. */
function refreshContentSoon(path: string, removed: boolean) {
  clearTimeout(contentTimer);
  removedSoon ||= removed;
  contentTimer = setTimeout(() => {
    const gone = removedSoon;
    removedSoon = false;
    if (path !== sidebar.pathFromUrl(location.pathname)) return;
    if (gone) refreshOrFollow(path);
    else refreshContent(path);
  }, 50);
}

/** On macOS, a rename comes as a removal and a creation. */
const pairing = new moves.Moves((path) => exists(view.rawUrl(path)));

const shownFollower: moves.Follower = {
  path: () => sidebar.pathFromUrl(location.pathname),
  follow: showMoved,
};

const editorFollower: moves.Follower = {
  path: editedPath,
  follow: (from, to) => {
    moveEditor(from, to);
    checkDiskSoon();
  },
};

/** After a removal of the open file: if it is gone, and one new file holds
 * the text on screen, the view follows it there, as after a rename. */
async function refreshOrFollow(path: string) {
  const source = view.shownPath() === path ? view.shownFile()?.source : null;
  // A file with no source is an image, or too large to compare.
  if (typeof source !== "string" || (await exists(view.rawUrl(path)))) {
    refreshContent(path);
    return;
  }
  const followed = await pairing.gone(shownFollower, path, (found) => found.content === source);
  if (!followed && path === sidebar.pathFromUrl(location.pathname)) refreshContent(path);
}

let diskTimer: ReturnType<typeof setTimeout> | undefined;

/** The events of one save share one check. */
function checkDiskSoon() {
  clearTimeout(diskTimer);
  diskTimer = setTimeout(() => editor?.checkDisk(), 50);
}

let treeTimer: ReturnType<typeof setTimeout> | undefined;

/** Each request walks the whole folder: the events of one batch, which
 * arrive together, share one. */
function refreshTree() {
  clearTimeout(treeTimer);
  treeTimer = setTimeout(() => {
    sidebar.refreshTree().then(
      (count) => {
        if (count === null) return;
        fileCount = count;
        // The empty-workspace page and "Choose a file" depend on the count.
        if (!route().path) showContent(null);
      },
      (error) => {
        // The tree keeps what it shows, and the next event asks again.
        if (!isBusy(error)) throw error;
      },
    );
  }, 50);
}

/** Keeps showing the open file, or a file in a folder, after a rename. */
async function follow(moved: string) {
  // As in showContent: the editor may still be on screen.
  if (editedPath() !== null) return;
  const current = sidebar.pathFromUrl(location.pathname);
  if (!current) return;
  // An editor that saves by renaming the file to a backup writes it again
  // at once, possibly in the next batch: the page stays on the file.
  const stayed = await exists(view.rawUrl(current));
  if (sidebar.pathFromUrl(location.pathname) !== current) return;
  if (stayed) {
    refreshContent(current);
    return;
  }
  showMoved(current, moved);
}

/** The view shows `to`, where its file `from` moved. */
function showMoved(from: string, to: string) {
  // The old address names nothing now: replace it rather than add to Back.
  history.replaceState(null, "", sidebar.viewUrl(to) + location.hash);
  // Not shown when it went before the move was found: the view shows "Not
  // found".
  if (view.shownPath() === from) view.renameShown(to);
  else view.renameSeen(from, to);
  markOpen(to);
  refreshContent(to);
}

/** Keeps the file of the editor after a rename, as `follow` does for the
 * view. */
async function followEditor(from: string, to: string) {
  // An editor that saves by renaming the file to a backup writes it again
  // at once, possibly in the next batch: the editor stays on the file.
  const stayed = await exists(view.rawUrl(from));
  if (editedPath() !== from) return;
  if (!stayed) moveEditor(from, to);
  checkDiskSoon();
}

/** The editor follows its file from `from` to `to`. */
function moveEditor(from: string, to: string) {
  // While the discard dialog of a Back is open, the address already names
  // the next page.
  const { path, editing } = route();
  if (editing && path === from) {
    history.replaceState(null, "", editUrl(to) + location.hash);
    markOpen(to);
    // Closing would go back to the view of the old name.
    editingFromView = false;
  }
  view.renameSeen(from, to);
  editor?.rename(to);
}

function onEvent(event: live.LiveEvent) {
  // Until the state check after a reconnection: it refetches everything.
  if (isHeld()) return;
  changes.apply(event, route().path);
  changesStatus.update(changes.paths);
  const current = sidebar.pathFromUrl(location.pathname);
  const reaction = live.react(event, current, sidebar.orderDependsOn);
  if (reaction.kind === "reload") {
    refresh();
    return;
  }
  if (reaction.tree) refreshTree();
  pairing.take(event);
  view.refreshImages(content);
  const edited = editedPath();
  const editedTo = edited === null ? null : live.movedTo(event, edited);
  // An editor that is still mounting has no path yet, but its file may
  // change after the mount read it.
  const { path, editing } = route();
  const checked = edited ?? (editing ? path : null);
  if (edited !== null && editedTo !== null) followEditor(edited, editedTo);
  else if (checked !== null && live.concerns(event, checked)) checkDiskSoon();
  if (reaction.followTo) follow(reaction.followTo);
  else if (reaction.refresh && current) refreshContentSoon(current, event.type === "removed");
}

function go(url: string) {
  editingFromView = false;
  history.pushState(null, "", url);
  sidebar.closeSidebarOverlay();
  showRoute();
}

async function openFile(path: string, hash = "") {
  if (await mayLeaveEditor()) go(sidebar.viewUrl(path) + hash);
}

/** Opens the search panel. A line that the user picks opens in the view,
 * scrolled to its block. */
function search() {
  openSearch((path, line) => openFile(path, `#L${line}`));
}

/** Shows `text` in the status bar for a moment. */
function flash(text: string) {
  fileStatus.querySelector(".mdame-flash")?.remove();
  const note = document.createElement("span");
  note.className = "mdame-flash";
  note.setAttribute("role", "status");
  note.textContent = text;
  fileStatus.append(note);
  setTimeout(() => note.remove(), 2500);
}

/** `q`: copies the lines that the selection covers as a markdown quote,
 * with their path and numbers, to paste into an agent. */
async function copyQuote() {
  const path = view.shownPath();
  const file = view.shownFile();
  const article = content.querySelector<HTMLElement>(":scope > article");
  if (route().editing || !path || file?.family !== "markdown" || !file.source || !article) return;
  const quote = selectionQuote(article, path, file.source);
  if (quote === null) {
    flash(`Select text of the file, then press ${firstKey("quote")}`);
    return;
  }
  try {
    await writeClipboard(quote.text);
    flash(copiedNote(quote.range));
  } catch {
    flash(copyFailure());
  }
}

/** Asks for the path of a new file, creates it and opens it in the editor. */
async function newFile(folder: string) {
  if (!(await mayLeaveEditor())) return;
  const path = await askNewFile(folder);
  if (path !== null) go(editUrl(path));
}

// Links to `/view/…` open without a page load, as sidebar rows do.
content.addEventListener("click", (event) => {
  if (!isPlainClick(event)) return;
  const link = (event.target as Element).closest<HTMLAnchorElement>("a[href]");
  if (!link) return;
  const url = new URL(link.href);
  const path = url.origin === location.origin ? sidebar.pathFromUrl(url.pathname) : null;
  if (path === null) return;
  event.preventDefault();
  openFile(path, url.hash);
});

async function showWorkspace(state: State) {
  const { root, start } = state.workspace;
  if (start && location.pathname === "/") {
    history.replaceState(null, "", sidebar.viewUrl(start));
  }
  const current = route().path;
  const nav = document.createElement("nav");
  nav.id = "mdame-sidebar";
  nav.setAttribute("aria-label", "Files");
  const handle = document.createElement("div");
  handle.className = "mdame-resize";
  const backdrop = document.createElement("div");
  backdrop.className = "mdame-backdrop";
  const frame = document.createElement("div");
  frame.className = "mdame-frame";
  frame.append(nav, handle, content, backdrop);
  app.replaceChildren(frame);
  const button = document.createElement("button");
  button.className = "mdame-icon-button";
  button.append(icon("panel"));
  status.prepend(button);
  sidebar.setupLayout({ frame, nav, handle, backdrop, button });
  bindKeys({
    sidebar: sidebar.toggleSidebar,
    filter: sidebar.focusFilter,
    edit: () => {
      const path = editableShown();
      if (path) startEditing(path);
    },
    revisions: toggleRevisions,
    new_file: () => {
      if (!readOnly) newFile(sidebar.focusedFolder() ?? sidebar.folderOf(route().path ?? ""));
    },
    quote: copyQuote,
    search,
    help: () => openHelp(state.version, readOnly),
  });
  const mounted = sidebar.mount(nav, {
    root,
    current,
    onOpen: openFile,
    onNewFile: readOnly ? undefined : newFile,
    onSearch: search,
  });
  // Only the empty-workspace page needs the tree: a file shows at once.
  if (current) showRoute();
  fileCount = await mounted;
  if (!current) showContent(current);
}

addEventListener("popstate", async () => {
  const left = editedPath();
  const fromView = editingFromView;
  editingFromView = false;
  const next = route();
  // A `#…` link in the preview: mounting the editor again would drop the edits.
  if (left !== null && next.editing && next.path === left) return;
  // The address has already changed: put the editor's back if the user
  // keeps editing. It takes the place of the entry that the user left.
  if (left !== null && !(await mayLeaveEditor())) {
    // A rename during the dialog moved the editor: the view of the old
    // name is gone.
    const kept = editedPath() ?? left;
    history.pushState(null, "", editUrl(kept));
    if (kept !== left) sidebar.setCurrent(kept);
    editingFromView = fromView && kept === left;
    return;
  }
  showRoute();
});

// Esc reaches the page from inside CodeMirror too: bindKeys ignores it there.
addEventListener("keydown", (event: KeyboardEvent) => {
  // An input method uses Esc to cancel what it composes.
  if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return;
  if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
  // Esc in a dialog or a menu closes it.
  // Focus may have left the dialog for the page, after a click on its text.
  if (document.querySelector("dialog[open], :popover-open")) return;
  // With the overlay open, Esc only closes it: the sidebar's own listener,
  // which runs after this one, does it.
  if (!route().editing || sidebar.isOverlayOpen() || editor?.ownsEscape()) return;
  // Otherwise the browser applies this Esc to the dialog that it opens,
  // which closes at once.
  event.preventDefault();
  if (editor?.revisionsShown()) editor.closeRevisions();
  else stopEditing();
});

/** The state that the page shows, from its load on. */
let shown: State | undefined;

function show(state: State) {
  // After a reconnection, the workspace is already on screen.
  if (shown) return;
  shown = state;
  readOnly = state.read_only;
  setBindings(state.keys);
  showStatus(state);
  showWorkspace(state);
}

/** Goes up at each close of the WebSocket: an answer from before a close
 * is stale. */
let closes = 0;

/** Refetches everything on screen, after events may have been missed.
 * `failures` counts the state checks that failed in a row. */
async function refresh(failures = 0) {
  const closed = closes;
  let state: State;
  try {
    state = await api<State>("GET", "/api/state");
  } catch {
    // Until a check passes, the page holds its requests. While this socket
    // stays open, no reconnection asks again.
    setTimeout(() => {
      if (closes === closed) refresh(failures + 1);
    }, live.retryDelay(failures));
    return;
  }
  // The answer may come from the mdame that is gone since.
  if (closes !== closed) return;
  // The server restarted on another folder, or with other options.
  const reason = shown && reloadReason(shown, state);
  if (reason) {
    // The leave-page warning lets the user stay, to copy unsaved edits.
    setHold(`Copy your text, then reload the page: ${reason}.`);
    location.reload();
    return;
  }
  setHold(null);
  show(state);
  refreshTree();
  view.refreshImages(content);
  const current = sidebar.pathFromUrl(location.pathname);
  if (current) refreshContent(current);
  // The editor that failed to load meanwhile shows why. Without
  // `editorLoad`, its code failed to load.
  if (route().editing && (editor ? editor.mountFailed() : !editorLoad)) showRoute();
  editor?.checkDisk();
  editor?.refreshPreview();
}

applyFont();
applyWidth();

// The code or the token in the address has done its work: the cookie now
// stands for it, and a reload must not send it again.
if (location.search) history.replaceState(null, "", location.pathname + location.hash);

await live.connect({
  onEvent,
  onReconnect: refresh,
  onClose: () => {
    closes++;
    setHold("Try again once mdame is back.");
  },
});

const state = await api<State>("GET", "/api/state");
show(state);
