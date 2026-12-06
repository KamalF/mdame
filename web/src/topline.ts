import { blocksOf } from "./bars.ts";
import { blockAt } from "./search.ts";

/** The element of the block to show for source line `line` in `article`,
 * if the article has blocks: other types have none. */
export function blockFor(article: Element | null, line: number): HTMLElement | undefined {
  const { blocks, elements } = blocksOf(article);
  return elements[blockAt(blocks, line)];
}

/** The source line of the first block whose top is in the view of
 * `pane`. None at the top of the view, where front matter shows, and for
 * a file with no block. */
export function viewTopLine(pane: HTMLElement): number | undefined {
  if (pane.scrollTop === 0) return undefined;
  const { blocks, elements } = blocksOf(pane.querySelector(":scope > article"));
  // 1 px up: a block scrolled to the top may start a fraction of a pixel
  // above the edge.
  const edge = pane.getBoundingClientRect().top - 1;
  const index = elements.findIndex(
    (element) => element.checkVisibility() && element.getBoundingClientRect().top >= edge,
  );
  return index === -1 ? undefined : blocks[index].start;
}

/** Scrolls `pane` so that the block that holds source line `line` is at
 * its top. A file with no block stays where it is. */
export function showLine(pane: HTMLElement, line: number) {
  const element = blockFor(pane.querySelector(":scope > article"), line);
  if (element) pane.scrollTop += element.getBoundingClientRect().top - pane.getBoundingClientRect().top;
}
