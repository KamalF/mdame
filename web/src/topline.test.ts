import { expect, test } from "bun:test";
import { topBlock, type Box } from "./topline.ts";

/** The index that `topBlock` gives for a view from 0 down to 800. */
function top(boxes: Box[]): number {
  return topBlock(boxes.length, (index) => boxes[index], 0, 800);
}

test("the first block whose top is in the view wins", () => {
  expect(top([{ top: -300, bottom: -100 }, { top: -100, bottom: 40 }, { top: 60, bottom: 90 }, { top: 100, bottom: 130 }])).toBe(2);
  expect(top([{ top: 0, bottom: 30 }, { top: 40, bottom: 70 }])).toBe(0);
});

test("a block taller than the view holds the top, even with blocks below the view", () => {
  // A code block of 200 lines, then paragraphs that start below the view.
  const boxes = [{ top: -1600, bottom: -1560 }, { top: -1500, bottom: 1800 }, { top: 1830, bottom: 1860 }, { top: 1880, bottom: 1910 }];
  expect(top(boxes)).toBe(1);
});

test("the innermost block that holds the top wins", () => {
  // A list item, then a paragraph in it, then the next item below the view.
  const boxes = [{ top: -2000, bottom: 1200 }, { top: -2000, bottom: 1000 }, { top: 1000, bottom: 1200 }];
  expect(top(boxes)).toBe(1);
});

test("a hidden block never counts", () => {
  expect(top([{ top: -100, bottom: 900 }, undefined, { top: 900, bottom: 930 }])).toBe(0);
  expect(top([undefined, { top: 50, bottom: 80 }])).toBe(1);
});

test("no block in or across the view gives none", () => {
  expect(top([])).toBe(-1);
  expect(top([{ top: -300, bottom: -100 }, { top: 900, bottom: 930 }])).toBe(-1);
});
