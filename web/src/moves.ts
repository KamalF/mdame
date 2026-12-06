import { fetchSource, type Source } from "./api.ts";
import { isWithin, type LiveEvent } from "./live.ts";

/**
 * On macOS, FSEvents never tells the side of a rename, so a rename reaches
 * the page as the removal of the old path and the creation of the new one,
 * in either order, maybe in two batches. The page pairs them itself: when
 * the open file goes, a path that appeared this long before or after may
 * be where it moved.
 */
export const WINDOW_MS = 2000;

/** Over this many candidates, only those with the name of the file count:
 * a folder that moves on macOS gives a `created` for each file in it. */
const MAX_CANDIDATES = 10;

/** The paths that live events created lately, each with its time. */
export class Arrivals {
  /** In the order of their times: `at` only grows, and a path that comes
   * again moves to the end. */
  #times = new Map<string, number>();

  /** Keeps the path that `event` created, at `at`. A rename creates its
   * new path too: a program can write a file through a temporary file. */
  take(event: LiveEvent, at: number): boolean {
    const path = event.type === "created" ? event.path : event.type === "renamed" ? event.to : null;
    if (path === null) return false;
    // A file that went WINDOW_MS ago may have moved to a path that
    // appeared WINDOW_MS before it went.
    for (const [kept, time] of this.#times) {
      if (at - time <= 2 * WINDOW_MS) break;
      this.#times.delete(kept);
    }
    this.#times.delete(path);
    this.#times.set(path, at);
    return true;
  }

  /** The paths where `gone`, which went at `at`, may have moved. */
  candidates(gone: string, at: number): string[] {
    const near = [...this.#times]
      .filter(([, time]) => Math.abs(time - at) <= WINDOW_MS)
      .map(([path]) => path)
      // The file itself, or a folder that holds it, came back: no move.
      .filter((path) => !isWithin(gone, path));
    if (near.length <= MAX_CANDIDATES) return near;
    const named = near.filter((path) => nameOf(path) === nameOf(gone));
    return named.length <= MAX_CANDIDATES ? named : [];
  }
}

function nameOf(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** Whether a path that appears at `now` may still be where the file that
 * went at `at` moved. */
export function pending(at: number, now: number): boolean {
  return now - at <= WINDOW_MS;
}

/** The candidate that holds the content of the file that went. With
 * several, the page cannot tell which one is the file: none. */
export function onlyMatch(matches: string[]): string | null {
  return matches.length === 1 ? matches[0] : null;
}

/** The view or the editor: the path of its file, and how it follows the
 * file to a new path. */
export interface Follower {
  path(): string | null;
  follow(from: string, to: string): void;
}

interface Gone {
  path: string;
  at: number;
  /** Whether a candidate holds what the follower showed. */
  same: (found: Source) => boolean;
}

/** Pairs the removal of the open file with the creation of a new path. */
export class Moves {
  #arrivals = new Arrivals();
  /** The file that each follower found gone, while a path that appears
   * may still be where it moved. */
  #gone = new Map<Follower, Gone>();
  #timer: ReturnType<typeof setTimeout> | undefined;
  #exists: (path: string) => Promise<boolean>;

  constructor(exists: (path: string) => Promise<boolean>) {
    this.#exists = exists;
  }

  /** Takes in a live event: a path that it creates may be where a file
   * that went moved. */
  take(event: LiveEvent) {
    if (this.#arrivals.take(event, performance.now()) && this.#gone.size > 0) this.#checkSoon();
  }

  /** `follower` found its file at `path` gone. It follows the one new file
   * that `same` accepts, now or once that file appears. Gives whether it
   * followed now. */
  gone(follower: Follower, path: string, same: (found: Source) => boolean): Promise<boolean> {
    const gone = { path, at: performance.now(), same };
    this.#gone.set(follower, gone);
    return this.#follow(follower, gone);
  }

  async #follow(follower: Follower, gone: Gone): Promise<boolean> {
    const candidates = this.#arrivals.candidates(gone.path, gone.at);
    const to = await findMove(candidates, gone.same);
    // The follower may have left the file meanwhile.
    if (to === null || this.#gone.get(follower) !== gone || follower.path() !== gone.path) {
      return false;
    }
    this.#gone.delete(follower);
    follower.follow(gone.path, to);
    return true;
  }

  /** The events of one batch share one check. */
  #checkSoon() {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      const now = performance.now();
      for (const [follower, gone] of this.#gone) {
        if (!pending(gone.at, now) || follower.path() !== gone.path) this.#gone.delete(follower);
        else this.#followIfGone(follower, gone);
      }
    }, 50);
  }

  async #followIfGone(follower: Follower, gone: Gone) {
    // The file may have come back since.
    if (!(await this.#exists(gone.path))) this.#follow(follower, gone);
  }
}

/** Where the file went: the one candidate whose `/api/source` `same`
 * accepts. A path that is gone, a folder, an image or no file that mdame
 * shows, matches nothing. */
async function findMove(paths: string[], same: (found: Source) => boolean): Promise<string | null> {
  const found = await Promise.all(paths.map((path) => fetchSource(path).catch(() => null)));
  return onlyMatch(
    paths.filter((_, index) => {
      const one = found[index];
      return one !== null && same(one);
    }),
  );
}
