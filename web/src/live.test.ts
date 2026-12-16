import { expect, test } from "bun:test";
import { asRename, changesTree, concerns, type LiveEvent, isWithin, movedPath, movedTo, retryDelay } from "./live.ts";

test("retryDelay doubles from 500 ms and stops at 10 s", () => {
  expect([0, 1, 2, 3, 4, 5, 6].map(retryDelay)).toEqual([
    500, 1000, 2000, 4000, 8000, 10000, 10000,
  ]);
});

test("isWithin matches the path itself and what a folder holds", () => {
  expect(isWithin("docs/a.md", "docs/a.md")).toBe(true);
  expect(isWithin("docs/a.md", "docs")).toBe(true);
  expect(isWithin("docs-old/a.md", "docs")).toBe(false);
  expect(isWithin("docs", "docs/a.md")).toBe(false);
});

test("movedPath follows a file and a file inside a moved folder", () => {
  expect(movedPath("a.md", "a.md", "b.md")).toBe("b.md");
  expect(movedPath("docs/sub/a.md", "docs", "guide")).toBe("guide/sub/a.md");
  expect(movedPath("docs-old/a.md", "docs", "guide")).toBe(null);
});

test("the tree changes, unless a change to a file keeps the sort", () => {
  const changed = (path: string): LiveEvent => ({ type: "changed", path });
  expect(changesTree(changed("a.md"), () => false)).toBe(false);
  expect(changesTree(changed("a.md"), () => true)).toBe(true);
  expect(changesTree({ type: "created", path: "a.md" }, () => false)).toBe(true);
  for (const path of [".gitignore", "docs/.ignore"]) expect(changesTree(changed(path), () => false)).toBe(true);
  expect(changesTree(changed("docs/a.gitignore"), () => false)).toBe(false);
});

test("movedTo follows the renames of a batch away from the file, not onto it", () => {
  const renamed = (from: string, to: string): LiveEvent => ({ type: "renamed", from, to });
  expect(movedTo([renamed("a.md", "b.md")], "a.md")).toBe("b.md");
  expect(movedTo([renamed("docs", "guide")], "docs/a.md")).toBe("guide/a.md");
  expect(movedTo([renamed("a.md", "b.md"), renamed("b.md", "c.md")], "a.md")).toBe("c.md");
  // A save through a temporary file, and one through a backup, which comes back.
  expect(movedTo([renamed("a.md.tmp", "a.md")], "a.md")).toBe(null);
  expect(movedTo([renamed("a.md", "a.md~"), renamed("a.md~", "a.md")], "a.md")).toBe(null);
  expect(movedTo([renamed("b.md", "c.md"), { type: "removed", path: "a.md" }], "a.md")).toBe(null);
});

test("concerns names the open file, a folder holding it, and either end of a rename", () => {
  const cases: [LiveEvent, boolean][] = [
    [{ type: "changed", path: "docs/a.md" }, true],
    [{ type: "removed", path: "docs" }, true],
    [{ type: "renamed", from: "docs/a.md", to: "b.md" }, true],
    [{ type: "renamed", from: "docs/a.md.tmp", to: "docs/a.md" }, true],
    [{ type: "changed", path: "docs/b.md" }, false],
    [{ type: "resync" }, false],
  ];
  for (const [event, expected] of cases) {
    expect(concerns(event, "docs/a.md")).toBe(expected);
  }
});

test("asRename takes a creation of the open file at another path as its rename", () => {
  const open = { path: "a.md", id: "1-2" };
  const created = (path: string, id?: string): LiveEvent => ({ type: "created", path, id });
  expect(asRename(created("docs/b.md", "1-2"), open)).toEqual({ type: "renamed", from: "a.md", to: "docs/b.md" });
  // A copy, a save of the file itself, a file system with no birth time, no file open.
  expect(asRename(created("b.md", "3-4"), open).type).toBe("created");
  expect(asRename(created("a.md", "1-2"), open).type).toBe("created");
  expect(asRename(created("b.md"), { path: "a.md", id: null }).type).toBe("created");
  expect(asRename(created("b.md", "1-2"), undefined).type).toBe("created");
});
