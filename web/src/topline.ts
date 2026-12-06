import { blocksOf } from "./bars.ts";
import { blockAt } from "./search.ts";

/** The element of the block to show for source line `line` in `article`,
 * if the article has blocks: other types have none. */
export function blockFor(article: Element | null, line: number): HTMLElement | undefined {
  const { blocks, elements } = blocksOf(article);
  return elements[blockAt(blocks, line)];
}

/** The source line of the first block whose top is in the view of
 * `pane`. Inside the last block, where no block starts in the view, the
 * line of the innermost block that holds the top edge. None at the top of
 * the view, where front matter shows, and for a file with no block. */
export function viewTopLine(pane: HTMLElement): number | undefined {
  if (pane.scrollTop === 0) return undefined;
  const { blocks, elements } = blocksOf(pane.querySelector(":scope > article"));
  // 1 px up: a block scrolled to the top may start a fraction of a pixel
  // above the edge.
  const edge = pane.getBoundingClientRect().top - 1;
  const index = elements.findIndex(
    (element) => element.checkVisibility() && element.getBoundingClientRect().top >= edge,
  );
  if (index !== -1) return blocks[index].start;
  const holder = elements.findLastIndex((element) => {
    const { top, bottom } = element.getBoundingClientRect();
    return element.checkVisibility() && top < edge && bottom > edge;
  });
  return holder === -1 ? undefined : blocks[holder].start;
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
  while (element && element !== pane && !element.checkVisibility()) element = element.parentElement;
  if (element) pane.scrollTop += element.getBoundingClientRect().top - pane.getBoundingClientRect().top;
}
