import { expect, test } from "bun:test";
import type { State } from "./api.ts";
import type { Bindings } from "./keys.ts";
import { reloadReason } from "./reload.ts";

const keys: Bindings = {
  edit: ["e"],
  revisions: ["h", "r"],
  new_file: ["n"],
  quote: ["q"],
  search: ["s"],
  filter: ["/"],
  sidebar: ["b"],
  help: ["?"],
};

const shown: State = {
  version: "0.3.0",
  workspace: { root: "/home/me/notes", start: "README.md" },
  themes: ["light", "dark"],
  read_only: false,
  keys,
};

test("the same folder with the same options needs no reload", () => {
  expect(reloadReason(shown, structuredClone(shown))).toBeNull();
  // The starting file and the themes are read again without a reload.
  const other = { ...shown, workspace: { ...shown.workspace, start: null }, themes: ["light"] };
  expect(reloadReason(shown, other)).toBeNull();
});

test("another folder needs a reload", () => {
  const other = { ...shown, workspace: { ...shown.workspace, root: "/home/me/code" } };
  expect(reloadReason(shown, other)).toBe("mdame now shows another folder");
});

test("--read-only, given or dropped, needs a reload", () => {
  expect(reloadReason(shown, { ...shown, read_only: true })).toBe("mdame now runs with other options");
  expect(reloadReason({ ...shown, read_only: true }, shown)).toBe("mdame now runs with other options");
});

test("another version needs a reload", () => {
  expect(reloadReason(shown, { ...shown, version: "0.3.1" })).toBe("mdame now runs another version");
});

test("a mdame older than 0.3.0, which sends no keys, needs a reload", () => {
  const { read_only: _, keys: __, ...older } = { ...shown, version: "0.2.3" };
  expect(reloadReason(shown, older as State)).toBe("mdame now runs another version");
});

test("other keys need a reload", () => {
  const cases: Partial<Bindings>[] = [{ edit: ["i"] }, { revisions: ["h"] }, { revisions: ["r", "h"] }];
  for (const changed of cases) {
    expect(reloadReason(shown, { ...shown, keys: { ...keys, ...changed } })).toBe("mdame now runs with other options");
  }
});
