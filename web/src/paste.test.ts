import { expect, test } from "bun:test";
import { ChangeSet } from "@codemirror/state";
import { droppedName, imageLink, mapPlace, pastedName, skipEmptyAlt } from "./paste.ts";

/** The change of a text of `length` characters that replaces `from`-`to`
 * with `insert`. */
const edit = (length: number, from: number, to: number, insert: string) =>
  ChangeSet.of({ from, to, insert }, length);

test("text typed at a cursor during an upload goes after the links", () => {
  expect(mapPlace({ from: 5, to: 5 }, edit(20, 5, 5, "ab"))).toEqual({ from: 5, to: 5, newline: false });
  expect(mapPlace({ from: 5, to: 5 }, edit(20, 2, 2, "ab"))).toEqual({ from: 7, to: 7, newline: false });
});

test("text typed at the edges of a selection stays out of it", () => {
  // "Hello world", with "world" selected.
  expect(mapPlace({ from: 6, to: 11 }, edit(11, 11, 11, "!"))).toEqual({ from: 6, to: 11, newline: false });
  expect(mapPlace({ from: 6, to: 11 }, edit(11, 6, 6, "ab"))).toEqual({ from: 8, to: 13, newline: false });
  // Inside, it is part of what the links replace.
  expect(mapPlace({ from: 6, to: 11 }, edit(11, 8, 8, "ab"))).toEqual({ from: 6, to: 13, newline: false });
  expect(mapPlace({ from: 6, to: 11 }, edit(11, 9, 11, ""))).toEqual({ from: 6, to: 9, newline: false });
});

test("text typed over the whole selection stays, after the links", () => {
  expect(mapPlace({ from: 6, to: 11 }, edit(11, 6, 11, "there"))).toEqual({ from: 6, to: 6, newline: false });
  expect(mapPlace({ from: 6, to: 11 }, edit(11, 5, 11, ""))).toEqual({ from: 5, to: 5, newline: false });
});

test("the links of an earlier paste at the same place go first, on their own line", () => {
  const a = "![](a.png)";
  // Two pastes at one cursor.
  expect(mapPlace({ from: 5, to: 5 }, edit(20, 5, 5, a), { from: 5, to: 5 })).toEqual({
    from: 15,
    to: 15,
    newline: true,
  });
  // Two pastes over one selection.
  expect(mapPlace({ from: 6, to: 11 }, edit(11, 6, 11, a), { from: 6, to: 11 })).toEqual({
    from: 16,
    to: 16,
    newline: true,
  });
  // The earlier paste went past the empty alt text of an image.
  expect(mapPlace({ from: 2, to: 2 }, edit(10, 10, 10, "\n" + a), { from: 2, to: 10 })).toEqual({
    from: 21,
    to: 21,
    newline: true,
  });
  // The place stays after them through the text typed there.
  expect(mapPlace({ from: 15, to: 15, newline: true }, edit(30, 15, 15, "x"))).toEqual({
    from: 15,
    to: 15,
    newline: true,
  });
});

test("the links of an earlier paste are never replaced", () => {
  const a = "![](a.png)";
  // A selection over the point of the earlier paste keeps what is before it.
  expect(mapPlace({ from: 0, to: 11 }, edit(11, 6, 6, a), { from: 6, to: 6 })).toEqual({
    from: 16,
    to: 21,
    newline: true,
  });
  // A selection that ends where they go, and a place further on, do not move.
  expect(mapPlace({ from: 0, to: 6 }, edit(11, 6, 6, a), { from: 6, to: 6 })).toEqual({
    from: 0,
    to: 6,
    newline: false,
  });
  expect(mapPlace({ from: 9, to: 9 }, edit(11, 6, 6, a), { from: 6, to: 6 })).toEqual({
    from: 19,
    to: 19,
    newline: false,
  });
});

test("a second paste skips the empty alt text of the first image", () => {
  expect(skipEmptyAlt("Some text.![", "](pasted-1.png) more")).toBe("](pasted-1.png)".length);
  expect(skipEmptyAlt("Some text.![", "](my%20shot.png)")).toBe("](my%20shot.png)".length);
  // Alt text that the user typed, or no image: the cursor stays.
  expect(skipEmptyAlt("![a red dot", "](dot.png)")).toBe(0);
  expect(skipEmptyAlt("Some text.", "](dot.png)")).toBe(0);
  expect(skipEmptyAlt("[", "](link)")).toBe(0);
});

test("a pasted image is named after the local date and time", () => {
  const date = new Date(2026, 10, 10, 9, 5, 7);
  expect(pastedName(date, "image/png")).toBe("pasted-2026-11-10-090507.png");
  expect(pastedName(date, "image/jpeg")).toBe("pasted-2026-11-10-090507.jpg");
});

test("a dropped image keeps its name, with an extension of its type", () => {
  expect(droppedName("Shot.PNG", "image/png")).toBe("Shot.PNG");
  expect(droppedName("photo.jpeg", "image/jpeg")).toBe("photo.jpeg");
  expect(droppedName("diagram", "image/svg+xml")).toBe("diagram.svg");
});

test("the link escapes what would end it or start an escape", () => {
  expect(imageLink("shot.png")).toBe("![](shot.png)");
  expect(imageLink("my shot (2).png")).toBe("![](my%20shot%20%282%29.png)");
  expect(imageLink("100%.png")).toBe("![](100%25.png)");
  expect(imageLink("Issue #42?.png")).toBe("![](Issue%20%2342%3F.png)");
  expect(imageLink("https:host.png")).toBe("![](https%3Ahost.png)");
  expect(imageLink("https&colon;&sol;&sol;host&sol;x.png")).toBe(
    "![](https%26colon%3B%26sol%3B%26sol%3Bhost%26sol%3Bx.png)",
  );
  expect(imageLink("a\\b!*'.png")).toBe("![](a%5Cb%21%2A%27.png)");
  expect(imageLink("été.png")).toBe("![](été.png)");
});
