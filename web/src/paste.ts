import { Annotation, type ChangeDesc, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { api, type ApiError } from "./api.ts";
import { MARKDOWN } from "./changelist.ts";

/** The image types that mdame shows, with the extension of each. */
const TYPES: Record<string, string> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
  "image/svg+xml": "svg",
};

/** A pasted image has no name of its own: it gets the local date and time. */
export function pastedName(date: Date, type: string): string {
  const two = (n: number) => String(n).padStart(2, "0");
  const day = `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
  const time = `${two(date.getHours())}${two(date.getMinutes())}${two(date.getSeconds())}`;
  return `pasted-${day}-${time}.${TYPES[type]}`;
}

/** A dropped file keeps its name, with the extension of its type if the
 * name has none that mdame knows. */
export function droppedName(name: string, type: string): string {
  return /\.(png|jpe?g|gif|webp|svg)$/i.test(name) ? name : `${name}.${TYPES[type]}`;
}

/** The markdown of an image of the same folder. Markdown and URLs give a
 * meaning to most signs, such as `(`, `#`, `:`, `&` or `\`: each sign and
 * each space is escaped. Letters and digits of any script stay. */
export function imageLink(name: string): string {
  const target = name.replace(/[^\p{L}\p{M}\p{N}._~-]/gu, (c) =>
    // encodeURIComponent leaves `!'()*` as they are.
    encodeURIComponent(c).replace(/[!'()*]/g, (sign) => `%${sign.charCodeAt(0).toString(16).toUpperCase()}`),
  );
  return `![](${target})`;
}

/** How far past the cursor a new image goes: with the cursor still in the
 * empty alt text of an image, past that image, or the second of two pastes
 * would land in the alt text of the first. `before` and `after` are the
 * text around the cursor. */
export function skipEmptyAlt(before: string, after: string): number {
  if (!before.endsWith("![")) return 0;
  return after.match(/^\]\([^\s()]*\)/)?.[0].length ?? 0;
}

/** Saves `file` at `path`, and gives the path that it took. */
async function upload(path: string, file: File): Promise<string> {
  const saved = await api<{ path: string }>("POST", `/api/image?path=${encodeURIComponent(path)}`, file);
  return saved.path;
}

/** Where the links of an upload go. */
export interface Place {
  from: number;
  to: number;
  /** The place is right after the links of an earlier paste: its links
   * start on a line of their own. */
  newline?: boolean;
}

/**
 * Where `place` goes through `changes`, the edits made during its upload.
 * Text typed at the edges of a selection stays out of it, and text typed
 * at a cursor goes after the links. Text typed over the whole selection
 * replaces it: the links go before that text. `links` is the place of an
 * earlier paste, up to where its links end, that `changes` filled: a
 * place at it or over it goes after those links, so that the pastes keep
 * their order and their lines.
 */
export function mapPlace(place: Place, changes: ChangeDesc, links?: { from: number; to: number }): Place {
  let { from, to } = place;
  let covered = false;
  changes.iterChangedRanges((fromA, toA) => {
    covered ||= fromA <= from && to <= toA;
  });
  if (from === to || covered) {
    from = to = changes.mapPos(from, -1);
  } else {
    from = changes.mapPos(from, 1);
    to = Math.max(from, changes.mapPos(to, -1));
  }
  let newline = place.newline ?? false;
  if (links) {
    const start = changes.mapPos(links.from, -1);
    const end = changes.mapPos(links.to, 1);
    if (from <= end && (to > start || from === start)) {
      from = end;
      to = Math.max(end, to);
      newline = true;
    }
  }
  return { from, to, newline };
}

/** Marks the insertion of the links of a paste, with its place up to
 * where the links go: see `mapPlace`. */
const filled = Annotation.define<{ from: number; to: number }>();

/**
 * Saves the images of a paste or a drop beside the markdown file at
 * `path()`, and links them where they land, with the cursor in the alt
 * text of the first. `report` gets why an image was not saved, or null
 * once a paste or a drop saved all its images. `path` is a function: a
 * rename of the file changes it.
 */
export function pasteImages(path: () => string, report: (error: string | null) => void): Extension {
  /** The uploads in progress: the edits made meanwhile move their places. */
  const pending = new Set<Place>();
  /** Ends when the last paste has inserted its links: the links go in the
   * order of the pastes, whatever upload ends first. */
  let turn = Promise.resolve();

  /** The links of `files`, saved in `folder`, until one fails. */
  async function save(folder: string, files: File[], name: (file: File) => string): Promise<string[]> {
    const links: string[] = [];
    try {
      for (const file of files) {
        const saved = await upload(folder + name(file), file);
        links.push(imageLink(saved.slice(folder.length)));
      }
      report(null);
    } catch (error) {
      report((error as ApiError).message);
    }
    return links;
  }

  async function link(view: EditorView, files: File[], place: Place, name: (file: File) => string) {
    const markdown = path();
    const folder = markdown.slice(0, markdown.lastIndexOf("/") + 1);
    pending.add(place);
    const previous = turn;
    let done = () => {};
    turn = new Promise((resolve) => (done = resolve));
    const links = await save(folder, files, name);
    await previous;
    // Its own links do not move it.
    pending.delete(place);
    try {
      if (links.length > 0) insert(view, place, links);
    } finally {
      done();
    }
  }

  function insert(view: EditorView, place: Place, links: string[]) {
    const { state } = view;
    const { from, to } = place;
    const skip =
      from === to ? skipEmptyAlt(state.sliceDoc(Math.max(0, from - 2), from), state.sliceDoc(from, from + 1000)) : 0;
    const start = from + skip;
    const stop = skip > 0 ? start : to;
    const text = (skip > 0 || place.newline ? "\n" : "") + links.join("\n");
    view.dispatch({
      changes: { from: start, to: stop, insert: text },
      selection: { anchor: start + text.indexOf("![") + 2 },
      scrollIntoView: true,
      userEvent: "input.paste",
      annotations: filled.of({ from, to: stop }),
    });
    view.focus();
  }

  /** The images of `list` that mdame can save, or null when an image of
   * another type is among them. */
  function images(list: FileList | undefined): File[] | null {
    const files = [...(list ?? [])].filter((file) => file.type.startsWith("image/"));
    if (files.some((file) => !(file.type in TYPES))) {
      report("mdame saves PNG, JPEG, GIF, WebP and SVG images");
      return null;
    }
    return files;
  }

  const follow = EditorView.updateListener.of((update) => {
    if (!update.docChanged) return;
    const links = update.transactions.map((tr) => tr.annotation(filled)).find((range) => range);
    for (const place of pending) Object.assign(place, mapPlace(place, update.changes, links));
  });

  const handlers = EditorView.domEventHandlers({
    paste(event, view) {
      if (!MARKDOWN.test(path())) return false;
      const data = event.clipboardData;
      // A copied part of a web page brings its images with its text: the
      // text wins, as before.
      if (!data || data.types.includes("text/plain")) return false;
      const files = images(data.files);
      if (files?.length === 0) return false;
      event.preventDefault();
      if (files === null) return true;
      const now = new Date();
      const { from, to } = view.state.selection.main;
      link(view, files, { from, to }, (file) => pastedName(now, file.type));
      return true;
    },
    drop(event, view) {
      if (!MARKDOWN.test(path())) return false;
      const files = images(event.dataTransfer?.files);
      if (files?.length === 0) return false;
      // Even for an image of another type: CodeMirror would insert the
      // bytes of the file as text.
      event.preventDefault();
      if (files === null) return true;
      const at = view.posAtCoords({ x: event.clientX, y: event.clientY }) ?? view.state.selection.main.head;
      link(view, files, { from: at, to: at }, (file) => droppedName(file.name, file.type));
      return true;
    },
  });
  return [handlers, follow];
}
