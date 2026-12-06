import { afterAll, beforeEach, expect, test } from "bun:test";
import type { LiveEvent } from "./live.ts";
import { Arrivals, type Follower, Moves, onlyMatch, pending, WINDOW_MS } from "./moves.ts";

const created = (path: string): LiveEvent => ({ type: "created", path });

test("a path created before or after the file went is a candidate", () => {
  const arrivals = new Arrivals();
  arrivals.take(created("b.md"), 1000);
  // a.md goes in a later batch than the creation of b.md.
  expect(arrivals.candidates("a.md", 1000 + WINDOW_MS)).toEqual(["b.md"]);
  // c.md comes after a.md went.
  arrivals.take(created("c.md"), 1000 + 2 * WINDOW_MS);
  expect(arrivals.candidates("a.md", 1000 + WINDOW_MS)).toEqual(["b.md", "c.md"]);
});

test("a path created out of the window is no candidate", () => {
  const arrivals = new Arrivals();
  arrivals.take(created("b.md"), 1000);
  expect(arrivals.candidates("a.md", 1000 + WINDOW_MS + 1)).toEqual([]);
  expect(arrivals.candidates("a.md", 1000 - WINDOW_MS - 1)).toEqual([]);
});

test("a vim save gives no candidate but its backup", () => {
  const arrivals = new Arrivals();
  // removed a.md, created a.md~, created a.md, removed a.md~
  arrivals.take({ type: "removed", path: "a.md" }, 1000);
  arrivals.take(created("a.md~"), 1000);
  arrivals.take(created("a.md"), 1000);
  arrivals.take({ type: "removed", path: "a.md~" }, 1000);
  // The backup is no file that mdame shows: its fetch matches nothing.
  expect(arrivals.candidates("a.md", 1000)).toEqual(["a.md~"]);
});

test("the file itself and a folder that holds it are no candidates", () => {
  const arrivals = new Arrivals();
  for (const path of ["docs", "docs/a.md", "docs-old/a.md"]) arrivals.take(created(path), 1000);
  expect(arrivals.candidates("docs/a.md", 1000)).toEqual(["docs-old/a.md"]);
});

test("the new path of a rename is a candidate, and the other events are not", () => {
  const arrivals = new Arrivals();
  expect(arrivals.take({ type: "renamed", from: ".b.md.tmp", to: "b.md" }, 1000)).toBe(true);
  expect(arrivals.take({ type: "changed", path: "c.md" }, 1000)).toBe(false);
  expect(arrivals.take({ type: "removed", path: "d.md" }, 1000)).toBe(false);
  expect(arrivals.take({ type: "resync" }, 1000)).toBe(false);
  expect(arrivals.candidates("a.md", 1000)).toEqual(["b.md"]);
});

test("a path created twice counts once, at its last time", () => {
  const arrivals = new Arrivals();
  arrivals.take(created("b.md"), 1000);
  arrivals.take(created("b.md"), 1000 + 2 * WINDOW_MS);
  expect(arrivals.candidates("a.md", 1000 + 3 * WINDOW_MS)).toEqual(["b.md"]);
  expect(arrivals.candidates("a.md", 1000 - WINDOW_MS)).toEqual([]);
});

test("the paths older than two windows are dropped", () => {
  const arrivals = new Arrivals();
  arrivals.take(created("old.md"), 0);
  arrivals.take(created("b.md"), 2 * WINDOW_MS + 1);
  // A file that went at WINDOW_MS pairs with nothing that appears from now
  // on, so old.md can go.
  expect(arrivals.candidates("a.md", WINDOW_MS)).toEqual([]);
  expect(arrivals.candidates("a.md", 2 * WINDOW_MS)).toEqual(["b.md"]);
});

test("over ten candidates, only those with the name of the file count", () => {
  const arrivals = new Arrivals();
  // A folder moved on macOS: each of its files is created.
  for (let i = 0; i < 12; i++) arrivals.take(created(`guide/${i}.md`), 1000);
  arrivals.take(created("guide/a.md"), 1000);
  expect(arrivals.candidates("docs/a.md", 1000)).toEqual(["guide/a.md"]);
  expect(arrivals.candidates("docs/z.md", 1000)).toEqual([]);
});

test("pending: a path that appears may pair with a file gone up to the window before", () => {
  expect(pending(1000, 1000 + WINDOW_MS)).toBe(true);
  expect(pending(1000, 1000 + WINDOW_MS + 1)).toBe(false);
});

test("onlyMatch follows one match, and none of several", () => {
  expect(onlyMatch([])).toBe(null);
  expect(onlyMatch(["b.md"])).toBe("b.md");
  expect(onlyMatch(["b.md", "c.md"])).toBe(null);
});

// The files on disk, as `/api/source` serves them.
const disk = new Map<string, string>();
const realFetch = globalThis.fetch;
globalThis.fetch = (async (url: string) => {
  const path = new URL(url, "http://mdame").searchParams.get("path")!;
  const content = disk.get(path);
  if (content === undefined) return new Response("{}", { status: 404 });
  return new Response(JSON.stringify({ content }), { headers: { ETag: `"${content.length}"` } });
}) as typeof fetch;
afterAll(() => {
  globalThis.fetch = realFetch;
});

let open: string | null;
const followed: [string, string][] = [];
const follower: Follower = {
  path: () => open,
  follow: (from, to) => {
    followed.push([from, to]);
    open = to;
  },
};
const sameText = (found: { content: string }) => found.content === "text";

beforeEach(() => {
  disk.clear();
  followed.length = 0;
  open = "a.md";
});

function track(): Moves {
  return new Moves(async (path) => disk.has(path));
}

test("Moves follows a file created before the removal", async () => {
  const moves = track();
  disk.set("b.md", "text");
  moves.take(created("b.md"));
  expect(await moves.gone(follower, "a.md", sameText)).toBe(true);
  expect(followed).toEqual([["a.md", "b.md"]]);
});

test("Moves follows a file created after the removal", async () => {
  const moves = track();
  expect(await moves.gone(follower, "a.md", sameText)).toBe(false);
  disk.set("b.md", "text");
  moves.take(created("b.md"));
  await Bun.sleep(150);
  expect(followed).toEqual([["a.md", "b.md"]]);
});

test("Moves follows neither of two copies, nor a file with other content", async () => {
  const moves = track();
  disk.set("b.md", "text").set("c.md", "text").set("d.md", "other");
  for (const path of ["b.md", "c.md", "d.md"]) moves.take(created(path));
  expect(await moves.gone(follower, "a.md", sameText)).toBe(false);
  expect(followed).toEqual([]);
});

test("Moves stays on a file that came back", async () => {
  const moves = track();
  await moves.gone(follower, "a.md", sameText);
  disk.set("a.md", "new text").set("b.md", "text");
  moves.take(created("b.md"));
  await Bun.sleep(150);
  expect(followed).toEqual([]);
});

test("Moves forgets a file that the follower left", async () => {
  const moves = track();
  await moves.gone(follower, "a.md", sameText);
  open = "other.md";
  disk.set("b.md", "text");
  moves.take(created("b.md"));
  await Bun.sleep(150);
  expect(followed).toEqual([]);
});
