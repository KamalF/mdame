import { expect, test } from "bun:test";
import { formatKeys } from "./format.ts";
import { ACTIONS, type Bindings } from "./keys.ts";
import { HELP, helpFor, keyLabel } from "./shortcuts.ts";

const DEFAULTS: Bindings = {
  edit: ["e"],
  revisions: ["h", "r"],
  new_file: ["n"],
  quote: ["q"],
  search: ["s"],
  filter: ["/"],
  sidebar: ["b"],
  help: ["?"],
};

const listed = (help: ReturnType<typeof helpFor>) =>
  help.flatMap(({ shortcuts }) => shortcuts.flatMap(({ keys }) => keys));

test("every action of bindKeys and every key of the editor keymap is in the help", () => {
  const actions = HELP.flatMap(({ shortcuts }) => shortcuts.map(({ keys }) => keys));
  for (const action of ACTIONS) expect(actions).toContain(action);
  const editor = formatKeys.flatMap(({ key, shift }) => (shift ? [key!, `Shift-${key}`] : [key!]));
  for (const key of editor) expect(listed(helpFor(false, DEFAULTS))).toContain(key);
});

test("the help shows the keys of the bindings", () => {
  const keys = listed(helpFor(false, { ...DEFAULTS, edit: ["i"] }));
  expect(keys).toContain("i");
  expect(keys).not.toContain("e");
});

test("a read-only mdame lists no key of the editor", () => {
  const keys = listed(helpFor(true, DEFAULTS));
  for (const key of ["e", "h", "n", "Mod-s", "Mod-b"]) expect(keys).not.toContain(key);
  for (const key of ["s", "/", "?", "q"]) expect(keys).toContain(key);
});

test("macos shows ⌘ and the others ctrl", () => {
  expect(keyLabel("Mod-s", true)).toBe("⌘S");
  expect(keyLabel("Mod-s", false)).toBe("Ctrl+S");
  expect(keyLabel("Shift-Tab", true)).toBe("⇧Tab");
  expect(keyLabel("Shift-Tab", false)).toBe("Shift+Tab");
  // A key with no modifier shows with no symbol.
  expect(keyLabel("e", true)).toBe("e");
  expect(keyLabel("Escape", false)).toBe("Esc");
});

test("a key of one character shows as itself, a dash too", () => {
  for (const mac of [true, false]) {
    for (const key of ["-", "+", "e", "?"]) expect(keyLabel(key, mac)).toBe(key);
  }
});

test("with Vim keys on, the help says that Esc stays in the editor", () => {
  const esc = (vim: boolean) =>
    helpFor(false, DEFAULTS, vim)
      .find(({ group }) => group === "Editor")!
      .shortcuts.find(({ keys }) => keys.includes("Escape"))!.action;
  expect(esc(false)).toBe("Close a panel, or the editor");
  expect(esc(true)).toBe("Go back to normal mode; :q closes the editor");
});

test("with Vim keys on, the help says that Tab indents in insert mode only", () => {
  const tab = (vim: boolean) =>
    helpFor(false, DEFAULTS, vim)
      .find(({ group }) => group === "Editor")!
      .shortcuts.find(({ keys }) => keys.includes("Tab"))!.action;
  expect(tab(false)).toBe("Indent, or indent less");
  expect(tab(true)).toBe("Indent, or indent less, in insert mode");
});
