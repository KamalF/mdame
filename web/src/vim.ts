import { Compartment, type Extension } from "@codemirror/state";
import { type EditorView, ViewPlugin } from "@codemirror/view";
import { load, store } from "./storage.ts";

const KEY = "mdame:vim";
const compartment = new Compartment();
const views = new Set<EditorView>();

/** The extension of vim mode, once its code has loaded. */
let loaded: Extension | undefined;
let loading: Promise<Extension> | undefined;

/** Off, unless the user turned it on. */
export function vimOn(): boolean {
  return load<unknown>(KEY, false) === true;
}

/** What `:w`, `:q` and `:wq` do. */
export interface VimCommands {
  save: () => void;
  close: () => void;
  saveAndClose: () => void;
}

let commands: VimCommands | undefined;

export function setVimCommands(given: VimCommands) {
  commands = given;
}

/** The code of vim mode loads at its first use: most users never turn it
 * on. */
function loadVim(): Promise<Extension> {
  loading ??= import("@replit/codemirror-vim").then(
    ({ vim, Vim }) => {
      Vim.defineEx("write", "w", () => commands?.save());
      Vim.defineEx("quit", "q", () => commands?.close());
      Vim.defineEx("wq", "wq", () => commands?.saveAndClose());
      Vim.defineEx("xit", "x", () => commands?.saveAndClose());
      loaded = vim({ status: true });
      return loaded;
    },
    (error) => {
      // The next choice tries again: mdame may be back.
      loading = undefined;
      throw error;
    },
  );
  return loading;
}

/** Vim mode if the user chose it and its code has loaded. */
function chosen(): Extension {
  return vimOn() && loaded ? loaded : [];
}

function apply(view: EditorView) {
  view.dispatch({ effects: compartment.reconfigure(chosen()) });
}

/** The extension of an editor, whose vim mode follows the choice. It goes
 * before the other keymaps, so that vim sees Esc first. */
export function vimMode(): Extension {
  return [
    compartment.of(chosen()),
    ViewPlugin.define((view) => {
      views.add(view);
      if (vimOn() && !loaded) {
        loadVim().then(
          () => views.has(view) && apply(view),
          () => {},
        );
      }
      return { destroy: () => views.delete(view) };
    }),
  ];
}

export async function chooseVim(on: boolean) {
  store(KEY, on);
  if (on) await loadVim();
  for (const view of views) apply(view);
}
