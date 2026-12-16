import { modal } from "./dialogs.ts";
import { icon } from "./icons.ts";
import { type Action, type Bindings, currentBindings } from "./keys.ts";
import { vimOn } from "./vim.ts";

const REPOSITORY = "https://github.com/KamalF/mdame";

/** Keys in CodeMirror's notation: "Mod-s" is ⌘S on macOS and Ctrl+S
 * elsewhere. */
interface Shortcut {
  /** The keys, or the action of the page whose keys the bindings give. */
  keys: string[] | Action;
  action: string;
  /** Needs the editor, which a read-only mdame does not offer. */
  edits?: true;
  /** What the key does instead with Vim keys on. */
  vimAction?: string;
}

interface Group {
  group: string;
  shortcuts: Shortcut[];
  edits?: true;
}

export const HELP: Group[] = [
  {
    group: "Outside the editor",
    shortcuts: [
      { keys: "edit", action: "Edit the file", edits: true },
      { keys: "revisions", action: "Compare with a revision", edits: true },
      { keys: "new_file", action: "New file, in the folder of the file or of the row", edits: true },
      { keys: "quote", action: "Copy the lines of the selection as a quote, with their path" },
      { keys: "search", action: "Search the contents of the files" },
      { keys: "filter", action: "Filter the files by name" },
      { keys: "sidebar", action: "Hide or show the sidebar" },
      { keys: "help", action: "Show this help" },
      { keys: ["Escape"], action: "Close a dialog or a panel" },
    ],
  },
  {
    group: "Editor",
    edits: true,
    shortcuts: [
      {
        keys: ["Escape"],
        action: "Close a panel, or the editor",
        vimAction: "Go back to normal mode; :q closes the editor",
      },
      { keys: ["Mod-s"], action: "Save" },
      { keys: ["Mod-b"], action: "Bold" },
      { keys: ["Mod-i"], action: "Italic" },
      {
        keys: ["Tab", "Shift-Tab"],
        action: "Indent, or indent less",
        vimAction: "Indent, or indent less, in insert mode",
      },
    ],
  },
  {
    group: "Sidebar tree",
    shortcuts: [
      { keys: ["ArrowDown"], action: "Go to the tree, from the empty filter" },
      { keys: ["ArrowUp", "ArrowDown"], action: "Move between the rows" },
      { keys: ["ArrowRight"], action: "Open a folder, or go into it" },
      { keys: ["ArrowLeft"], action: "Close a folder, or go to its parent" },
      { keys: ["Enter"], action: "Open the file" },
    ],
  },
  {
    group: "Filter and search",
    shortcuts: [
      { keys: ["ArrowUp", "ArrowDown"], action: "Choose a result" },
      { keys: ["Enter"], action: "Open the result" },
      { keys: ["Escape"], action: "Clear the filter, or close the search" },
    ],
  },
];

const NAMES: Record<string, string> = { Escape: "Esc" };

/** How `key` shows in the help: ⌘ and ⇧ on macOS, Ctrl and Shift
 * elsewhere. */
export function keyLabel(key: string, mac: boolean): string {
  // `[keys]` may give "-", the character that also joins a modifier to
  // its key.
  if (key.length === 1) return key;
  const modifiers = key.split("-");
  const name = modifiers.pop()!;
  if (modifiers.length === 0) return NAMES[name] ?? name;
  const symbols: Record<string, string> = mac
    ? { Mod: "⌘", Shift: "⇧" }
    : { Mod: "Ctrl", Shift: "Shift" };
  const shown = name.length === 1 ? name.toUpperCase() : name;
  return [...modifiers.map((modifier) => symbols[modifier]), shown].join(mac ? "" : "+");
}

/** The help with the keys of `bindings`, and without the keys of the
 * editor when mdame is read-only. */
export function helpFor(
  readOnly: boolean,
  bindings: Bindings,
  vim = false,
): { group: string; shortcuts: { keys: string[]; action: string }[] }[] {
  return HELP.filter(({ edits }) => !readOnly || !edits).map(({ group, shortcuts }) => ({
    group,
    shortcuts: shortcuts
      .filter(({ edits }) => !readOnly || !edits)
      .map(({ keys, action, vimAction }) => ({
        keys: typeof keys === "string" ? bindings[keys] : keys,
        action: vim && vimAction ? vimAction : action,
      })),
  }));
}

/** Opens the shortcut help, with `version` in its footer. */
export function openHelp(version: string, readOnly: boolean) {
  const mac = /Mac/.test(navigator.platform);
  const body: Node[] = [];
  for (const { group, shortcuts } of helpFor(readOnly, currentBindings(), vimOn())) {
    const title = document.createElement("h3");
    title.textContent = group;
    const list = document.createElement("dl");
    for (const { keys, action } of shortcuts) {
      const term = document.createElement("dt");
      for (const key of keys) term.append(keyElement(key, mac));
      const description = document.createElement("dd");
      description.textContent = action;
      list.append(term, description);
    }
    body.push(title, list);
  }
  const note = document.createElement("p");
  note.className = "mdame-dialog-note";
  const [find, undo] = [keyLabel("Mod-f", mac), keyLabel("Mod-z", mac)];
  note.textContent = readOnly
    ? "mdame is read-only: it offers no editor."
    : vimOn()
      ? "Vim keys are on: in the editor, :w saves, :q closes the editor, and Esc goes back to normal mode."
      : "The editor also keeps the keys of CodeMirror, such as " +
        `${find} to find and ${undo} to undo.`;
  const footer = document.createElement("p");
  footer.className = "mdame-dialog-note";
  footer.append(
    `mdame ${version} · `,
    link("Repository", REPOSITORY),
    " · ",
    link("Licences", "/assets/THIRD-PARTY-LICENSES.txt"),
  );
  const close = document.createElement("button");
  close.textContent = "Close";
  const dialog = modal("mdame-help-title", "Keyboard shortcuts", [...body, note, footer], [close]);
  dialog.classList.add("mdame-help");
  close.focus();
  // In a short window, the focus scrolled the help to its end.
  dialog.scrollTop = 0;
  dialog.addEventListener("close", () => dialog.remove());
}

function keyElement(key: string, mac: boolean): HTMLElement {
  const kbd = document.createElement("kbd");
  // Icons, not ← and →: the bundled IBM Plex Mono has only ↑ and ↓, so the
  // other two came from a smaller fallback font.
  const arrow = /^Arrow(\w+)$/.exec(key)?.[1];
  if (arrow) {
    const svg = icon(`arrow-${arrow.toLowerCase()}`);
    svg.removeAttribute("aria-hidden");
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", `${arrow} arrow`);
    kbd.append(svg);
  } else {
    kbd.textContent = keyLabel(key, mac);
  }
  return kbd;
}

function link(text: string, href: string): HTMLAnchorElement {
  const element = document.createElement("a");
  element.href = href;
  element.target = "_blank";
  element.rel = "noopener";
  element.textContent = text;
  return element;
}
