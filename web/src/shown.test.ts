import { expect, test } from "bun:test";
import { isShown } from "./shown.ts";

const boxes = (count: number) => () => ({ length: count });

test("checkVisibility decides where the browser has it", () => {
  // The content of a closed <details> may keep a box.
  expect(isShown({ checkVisibility: () => false, getClientRects: boxes(1) })).toBe(false);
  expect(isShown({ checkVisibility: () => true, getClientRects: boxes(1) })).toBe(true);
});

test("without checkVisibility, as in Safari before 17.4, an element with a box shows", () => {
  expect(isShown({ getClientRects: boxes(0) })).toBe(false);
  expect(isShown({ getClientRects: boxes(2) })).toBe(true);
});
