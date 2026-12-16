import { expect, test } from "bun:test";
import fc from "fast-check";
import { workspacePath } from "./arbitrary.ts";
import { viewUrl } from "./sidebar.ts";
import { copiesContent, type FileView, rawUrl, viewHref } from "./view.ts";

test("rawUrl encodes each part and keeps the slashes", () => {
  expect(rawUrl("docs/a b#1.md")).toBe("/raw/docs/a%20b%231.md");
});

test("viewHref sends links to /raw/ to the app", () => {
  fc.assert(fc.property(workspacePath, (path) => viewHref(rawUrl(path)) === viewUrl(path)));
  expect(viewHref("/raw/docs/a%20b.md#usage")).toBe("/view/docs/a%20b.md#usage");
});

test("Copy content leaves out an image, and a file too large to show", () => {
  const file: FileView = {
    html: "",
    source: "# A\n",
    id: "1-2",
    family: "markdown",
    modified: 0,
    size: 4,
    too_large: false,
    editable: true,
  };
  expect(copiesContent(file)).toBe(true);
  expect(copiesContent({ ...file, family: "image", source: null })).toBe(false);
  expect(copiesContent({ ...file, source: null, size: 9 << 20, too_large: true })).toBe(false);
});
