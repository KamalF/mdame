import { Compartment, type EditorState, type Extension } from "@codemirror/state";
import { type EditorView, ViewPlugin } from "@codemirror/view";
import type { CodeMirror, getCM } from "@replit/codemirror-vim";
import { load, store } from "./storage.ts";

const KEY = "mdame:vim";
const compartment = new Compartment();
const views = new Set<EditorView>();

/** The extension of vim mode, once its code has loaded. */
let loaded: Extension | undefined;
let loading: Promise<Extension> | undefined;
let editorOf: typeof getCM | undefined;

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

let failed: (reason: string) => void = () => {};

/** Where the editor shows why the code of vim mode did not load. */
export function onVimFailure(report: (reason: string) => void) {
  failed = report;
}

/** A command that refuses a file name: in Vim, `:w other.md` writes
 * another file, and must not write over the open one here. The message
 * shows as those of vim mode do. An error thrown here would show too, but
 * the Enter of the command would then go into the text. */
function onOpenFile(run: () => void) {
  return (editor: Pick<CodeMirror, "openNotification">, { argString = "" }: { argString?: string }) => {
    if (["", "!"].includes(argString.trim())) {
      run();
      return;
    }
    const message = document.createElement("div");
    message.className = "cm-vim-message";
    message.style.color = "var(--danger)";
    message.textContent = "Type the command with no file name: it acts on the open file.";
    editor.openNotification(message, { bottom: true, duration: 15000 });
  };
}

/** The code of vim mode loads at its first use: most users never turn it
 * on. */
function loadVim(): Promise<Extension> {
  loading ??= import("@replit/codemirror-vim").then(
    ({ vim, Vim, getCM }) => {
      editorOf = getCM;
      Vim.defineEx("write", "w", onOpenFile(() => commands?.save()));
      Vim.defineEx("quit", "q", onOpenFile(() => commands?.close()));
      Vim.defineEx("wq", "wq", onOpenFile(() => commands?.saveAndClose()));
      Vim.defineEx("xit", "x", onOpenFile(() => commands?.saveAndClose()));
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

/** Whether vim mode runs in `state`: its code may have failed to load, or
 * not loaded yet. */
export function vimApplied(state: EditorState): boolean {
  return loaded !== undefined && compartment.get(state) === loaded;
}

/** Whether vim mode runs in `view` outside insert mode, where a key
 * types no text. */
export function vimOutsideInsert(view: EditorView): boolean {
  const vim = editorOf?.(view)?.state.vim;
  return vim ? !vim.insertMode : false;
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
        const reason = "Open the editor again once mdame is back: the code of Vim keys did not load.";
        loadVim().then(
          () => views.has(view) && apply(view),
          () => views.has(view) && failed(reason),
        );
      }
      return { destroy: () => views.delete(view) };
    }),
  ];
}

/** Turns vim mode on or off. If its code fails to load, the choice stays
 * off. */
export async function chooseVim(on: boolean) {
  if (on) {
    try {
      await loadVim();
    } catch {
      failed("Turn on Vim keys again once mdame is back: their code did not load.");
      return;
    }
  }
  store(KEY, on);
  for (const view of views) apply(view);
}
