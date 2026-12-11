import { blocksOf } from "./bars.ts";
import { blockAt } from "./search.ts";
import { isShown } from "./shown.ts";

/** The element of the block to show for source line `line` in `article`,
 * if the article has blocks: other types have none. */
export function blockFor(article: Element | null, line: number): HTMLElement | undefined {
  const { blocks, elements } = blocksOf(article);
  return elements[blockAt(blocks, line)];
}

/** The box of a block on screen, or none for a block that does not show. */
export type Box = { top: number; bottom: number } | undefined;

/** The index of the block for the top of a view that shows from `edge`
 * down to `end`: the first block whose top is in the view, or else the
 * innermost block that holds `edge`, as inside a block taller than the
 * view. -1 if none. `box` gives the box of each of the `count` blocks, in
 * the order of the source: an outer block comes before the blocks in it. */
export function topBlock(count: number, box: (index: number) => Box, edge: number, end: number): number {
  for (let index = 0; index < count; index++) {
    const shown = box(index);
    if (shown && shown.top >= edge && shown.top < end) return index;
  }
  for (let index = count - 1; index >= 0; index--) {
    const shown = box(index);
    if (shown && shown.top < edge && shown.bottom > edge) return index;
  }
  return -1;
}

/** The source line of the block at the top of the view of `pane`, as
 * `topBlock` takes it. None at the top of the view, where front matter
 * shows, and for a file with no block. */
export function viewTopLine(pane: HTMLElement): number | undefined {
  if (pane.scrollTop === 0) return undefined;
  const { blocks, elements } = blocksOf(pane.querySelector(":scope > article"));
  const view = pane.getBoundingClientRect();
  const box = (index: number) => {
    const element = elements[index];
    return isShown(element) ? element.getBoundingClientRect() : undefined;
  };
  // 1 px up: a block scrolled to the top may start a fraction of a pixel
  // above the edge.
  const index = topBlock(elements.length, box, view.top - 1, view.bottom);
  return index === -1 ? undefined : blocks[index].start;
}

/** Scrolls `pane` so that the block that holds source line `line` is at
 * its top. Line 0 is the top of the pane, where front matter shows. A file
 * with no block stays where it is. */
export function showLine(pane: HTMLElement, line: number) {
  if (line === 0) {
    pane.scrollTop = 0;
    return;
  }
  let element: Element | null | undefined = blockFor(pane.querySelector(":scope > article"), line);
  // The content of a closed <details> keeps a box, laid out as if the
  // block were open, far below what shows: the <details> stands for it.
  while (element && element !== pane && !isShown(element)) element = element.parentElement;
  if (element) pane.scrollTop += element.getBoundingClientRect().top - pane.getBoundingClientRect().top;
}
