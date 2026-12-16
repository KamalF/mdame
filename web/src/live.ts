/** What `/ws` sends. */
export type LiveEvent =
  | { type: "changed" | "removed"; path: string }
  | { type: "created"; path: string; id?: string }
  | { type: "renamed"; from: string; to: string }
  | { type: "resync" };

export function isWithin(open: string, path: string): boolean {
  return open === path || open.startsWith(path + "/");
}

/** Where `open` is after `from` moved to `to`, or null if it did not move. */
export function movedPath(open: string, from: string, to: string): string | null {
  return isWithin(open, from) ? to + open.slice(from.length) : null;
}

/** Whether a change to `path` can hide or show entries of the tree. */
function isIgnoreFile(path: string): boolean {
  const name = path.slice(path.lastIndexOf("/") + 1);
  return name === ".gitignore" || name === ".ignore";
}

/** Whether `event` can change the tree. `dated(path)` tells whether a change
 * to `path` can move it in the sort. */
export function changesTree(event: LiveEvent, dated: (path: string) => boolean): boolean {
  return event.type !== "changed" || dated(event.path) || isIgnoreFile(event.path);
}

/** Where `events` moved `open`, or null. Not when they moved a file onto
 * `open`: an editor that saves through a backup renames the backup back. */
export function movedTo(events: readonly LiveEvent[], open: string): string | null {
  let path = open;
  for (const event of events) {
    if (event.type !== "renamed" || isWithin(path, event.to)) continue;
    path = movedPath(path, event.from, event.to) ?? path;
  }
  return path === open ? null : path;
}

/** A file that the page loaded. `id` stays the same when the file moves. */
export interface Loaded {
  path: string;
  id: string | null;
}

/** `event`, or the rename of `open` that it stands for. FSEvents never
 * tells the side of a rename: on macOS, it comes as the removal of the old
 * path and the creation of the new one, in either order, maybe in two
 * batches. */
export function asRename(event: LiveEvent, open: Loaded | undefined): LiveEvent {
  if (event.type !== "created" || !open?.id || event.id !== open.id || event.path === open.path) {
    return event;
  }
  return { type: "renamed", from: open.path, to: event.path };
}

/** Whether `event` can change the file at `open`. A removal counts too: the
 * file may be back already, after a save or a folder moved in. */
export function concerns(event: LiveEvent, open: string): boolean {
  if (event.type === "resync") return false;
  const paths = event.type === "renamed" ? [event.from, event.to] : [event.path];
  return paths.some((path) => isWithin(open, path));
}

const FIRST_RETRY_MS = 500;
const MAX_RETRY_MS = 10_000;

export function retryDelay(failures: number): number {
  return Math.min(FIRST_RETRY_MS * 2 ** failures, MAX_RETRY_MS);
}

/**
 * Keeps a connection to `/ws` open. `onReconnect` runs once a connection
 * opens after one was lost or failed: events sent meanwhile are gone.
 * `onClose` runs each time a connection closes or fails to open. The
 * promise settles when the first attempt opens or fails: the server only
 * sends the events that follow its subscription.
 */
export function connect({
  onEvent,
  onReconnect,
  onClose,
}: {
  onEvent: (event: LiveEvent) => void;
  onReconnect: () => void;
  onClose: () => void;
}): Promise<void> {
  let failures = 0;
  let firstAttempt: () => void;
  const settled = new Promise<void>((resolve) => (firstAttempt = resolve));
  function open() {
    const scheme = location.protocol === "https:" ? "wss:" : "ws:";
    const socket = new WebSocket(`${scheme}//${location.host}/ws`);
    socket.addEventListener("open", () => {
      firstAttempt();
      if (failures > 0) onReconnect();
      failures = 0;
    });
    socket.addEventListener("message", (message) => onEvent(JSON.parse(message.data)));
    socket.addEventListener("close", () => {
      firstAttempt();
      onClose();
      setTimeout(open, retryDelay(failures++));
    });
  }
  open();
  return settled;
}
