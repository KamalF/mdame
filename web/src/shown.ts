/** What `isShown` reads of an element. */
export interface Shown {
  checkVisibility?(): boolean;
  getClientRects(): { length: number };
}

/** Whether `element` shows on screen. `checkVisibility()` also hides the
 * content of a closed `<details>`, which may keep a box, laid out as if
 * the block were open. Safari has it from 17.4 only: before, an element
 * shows if it has a box. */
export function isShown(element: Shown): boolean {
  return element.checkVisibility ? element.checkVisibility() : element.getClientRects().length > 0;
}
