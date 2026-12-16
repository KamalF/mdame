import { load, store } from "./storage.ts";

interface Options {
  label: string;
  /** Where the browser stores the size. */
  key: string;
  min: number;
  max: number;
  initial: number;
  /** What an arrow key adds. */
  step: number;
  /** The factor of the sizes that a screen reader reads: 100 turns a
   * fraction into a percentage. */
  scale?: number;
  /** The size for a pointer `x` px from the left of a box `width` px wide. */
  sizeAt: (x: number, width: number) => number;
  apply: (size: number) => void;
}

export function clamp(size: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, size));
}

/** Makes `handle` resize a pane of `box`, with the mouse and the arrow
 * keys. The browser remembers the size. */
export function setupResize(
  box: HTMLElement,
  handle: HTMLElement,
  { label, key, min, max, initial, step, scale = 1, sizeAt, apply }: Options,
) {
  let size = initial;

  function resize(next: number) {
    size = clamp(next, min, max);
    apply(size);
    handle.setAttribute("aria-valuenow", String(Math.round(size * scale)));
  }

  handle.setAttribute("role", "separator");
  handle.setAttribute("aria-orientation", "vertical");
  handle.setAttribute("aria-label", label);
  handle.setAttribute("aria-valuemin", String(min * scale));
  handle.setAttribute("aria-valuemax", String(max * scale));
  handle.tabIndex = 0;
  resize(Number(load(key, initial)) || initial);

  // The browser must not start a drag of its own: of the link of a row of
  // the sidebar, which would then drop into the editor, or of a selection
  // of the text that the pointer passes over.
  handle.addEventListener("mousedown", (event) => event.preventDefault());

  handle.addEventListener("pointerdown", (event) => {
    // Capture keeps the moves coming while the pointer is over the content.
    handle.setPointerCapture(event.pointerId);
    const { left, width } = box.getBoundingClientRect();
    const move = (moved: PointerEvent) => resize(sizeAt(moved.clientX - left, width));
    handle.addEventListener("pointermove", move);
    // Fires after pointerup and after pointercancel.
    handle.addEventListener(
      "lostpointercapture",
      () => {
        handle.removeEventListener("pointermove", move);
        store(key, size);
      },
      { once: true },
    );
  });

  handle.addEventListener("keydown", (event) => {
    const direction = ({ ArrowLeft: -1, ArrowRight: 1 } as Record<string, number>)[event.key];
    if (!direction) return;
    event.preventDefault();
    resize(size + direction * step);
    store(key, size);
  });
}
