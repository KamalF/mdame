import { placeBars } from "./bars.ts";
import { placeOutline, readTops } from "./outline.ts";
import { layoutWide } from "./wide.ts";

let watched: HTMLElement | undefined;
// Made at the first article: the tests run with no DOM.
let observer: ResizeObserver | undefined;

/** Lays out the article on screen. Each step moves what the next ones
 * read: the outline moves the column, a wide block takes the room beside
 * the column, and a bar follows its block. */
export function layout() {
  if (!watched?.isConnected) return;
  placeOutline(watched);
  layoutWide(watched);
  placeBars(watched);
  readTops();
}

/** Lays out `article`, which is in its pane, now and whenever it or the
 * pane changes size: the window, the width choice, a font, an image that
 * loads or a `<details>` that opens. The observer also runs once after the
 * first layout. That costs little: a layout with nothing to move writes
 * nothing, so the browser does not lay the text out again. */
export function watchLayout(article: HTMLElement) {
  observer ??= new ResizeObserver(layout);
  observer.disconnect();
  watched = article;
  observer.observe(article.parentElement!);
  observer.observe(article);
  layout();
}
