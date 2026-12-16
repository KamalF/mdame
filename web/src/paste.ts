import { EditorSelection, type Extension, type SelectionRange } from "@codemirror/state";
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

/**
 * Saves the images of a paste or a drop beside the markdown file at
 * `path()`. Once they are saved, their links go in at the cursor, which
 * then goes in the alt text of the first. `report` gets why an image was
 * not saved, or null once a paste or a drop saved all its images. `path` is
 * a function: a rename of the file changes it.
 */
export function pasteImages(path: () => string, report: (error: string | null) => void): Extension {
  /** Ends when the last paste has inserted its links: one paste uploads at
   * a time, so the links go in the order of the pastes. */
  let last = Promise.resolve();

  function add(view: EditorView, files: File[], name: (file: File) => string) {
    const over = view.state.selection.main;
    const markdown = path();
    const folder = markdown.slice(0, markdown.lastIndexOf("/") + 1);
    const run = async () => {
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
      // After a failure, the images saved before it.
      if (links.length > 0) insert(view, over, links);
    };
    last = last.then(run).catch(reportError);
  }

  /** `over` is the selection at the paste, which the links replace if it is
   * still there. A text selected during the upload stays. */
  function insert(view: EditorView, over: SelectionRange, links: string[]) {
    const { state } = view;
    const { main } = state.selection;
    const { from, to } = main.eq(over) ? main : EditorSelection.cursor(main.head);
    const skip =
      from === to ? skipEmptyAlt(state.sliceDoc(Math.max(0, from - 2), from), state.sliceDoc(from, from + 1000)) : 0;
    const text = (skip > 0 ? "\n" : "") + links.join("\n");
    view.dispatch({
      changes: { from: from + skip, to: to + skip, insert: text },
      selection: { anchor: from + skip + text.indexOf("![") + 2 },
      scrollIntoView: true,
      userEvent: "input.paste",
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

  return EditorView.domEventHandlers({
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
      add(view, files, (file) => pastedName(now, file.type));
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
      const at = view.posAtCoords({ x: event.clientX, y: event.clientY });
      if (at !== null) view.dispatch({ selection: { anchor: at } });
      add(view, files, (file) => droppedName(file.name, file.type));
      return true;
    },
  });
}
