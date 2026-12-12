import type { Bindings } from "./keys.ts";
import { retryDelay } from "./live.ts";

/** What `/api/state` answers. */
export interface State {
  version: string;
  workspace: Workspace;
  /** The built-ins, then the user themes. */
  themes: string[];
  /** `--read-only`: the routes that write, and the preview and the
   * revisions of the editor, answer 403. The source answers 413 over
   * 1 MB. */
  read_only: boolean;
  /** The keys of each action of the page. */
  keys: Bindings;
}

export interface Workspace {
  root: string;
  start: string | null;
}

interface ErrorBody {
  error?: { code?: unknown; message?: unknown };
}

export class ApiError extends Error {
  code: string;

  constructor(code: string, message: string) {
    super(message);
    this.code = code;
  }
}

/** Turns a failed response into an ApiError, whatever its body holds. */
export function errorFrom(status: number, body: ErrorBody | null): ApiError {
  const error = body?.error;
  if (typeof error?.code === "string" && typeof error?.message === "string") {
    return new ApiError(error.code, error.message);
  }
  return new ApiError("http_" + status, `the server answered ${status}`);
}

/** Whether mdame answered 503: too many requests wait to walk the folder
 * or to render a file, so the same request may pass a moment later. */
export function isBusy(error: unknown): boolean {
  return error instanceof ApiError && error.code === "busy";
}

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/** What `ask` gives. While mdame is busy, asks again after a pause that
 * grows. */
export async function whileBusy<T>(ask: () => Promise<T>, pause = sleep): Promise<T> {
  for (let failures = 0; ; failures++) {
    try {
      return await ask();
    } catch (error) {
      if (!isBusy(error)) throw error;
      await pause(retryDelay(failures));
    }
  }
}

/** Requests of which only the newest counts, such as the view of the file
 * on screen. Each one aborts the one before: its connection closes, so it
 * leaves the queue of mdame and keeps no place there. */
export class Latest {
  private inFlight: AbortController | null = null;

  /** What `ask` gives, as `whileBusy` does, or null once a newer request
   * or `abort` replaced it. */
  async ask<T>(ask: (signal: AbortSignal) => Promise<T>, pause = sleep): Promise<T | null> {
    this.abort();
    const controller = new AbortController();
    this.inFlight = controller;
    const { signal } = controller;
    try {
      const answer = await whileBusy(() => {
        signal.throwIfAborted();
        return ask(signal);
      }, pause);
      return signal.aborted ? null : answer;
    } catch (error) {
      if (signal.aborted) return null;
      throw error;
    } finally {
      if (this.inFlight === controller) this.inFlight = null;
    }
  }

  abort() {
    this.inFlight?.abort();
    this.inFlight = null;
  }
}

/** Why the page sends no request but the state's, or null when it may.
 * From a lost connection until the page sees its workspace on the server
 * again: a mdame started meanwhile on another folder would take the writes
 * into its own files. */
let held: string | null = null;

export function setHold(reason: string | null) {
  held = reason;
}

export function isHeld(): boolean {
  return held !== null;
}

/** `fetch`, unless the page holds its requests. */
export function request(url: string, init?: RequestInit): Promise<Response> {
  // The state request is how the page learns that it may send again.
  if (held !== null && url !== "/api/state") {
    return Promise.reject(new ApiError("held", held));
  }
  return fetch(url, init);
}

export async function api<T>(
  method: string,
  path: string,
  body?: unknown,
  signal?: AbortSignal,
): Promise<T> {
  const response = await send(method, path, body, {}, signal);
  return response.json().catch(() => null);
}

/** Like `api`, but gives the response, for its headers. */
export async function send(
  method: string,
  path: string,
  body?: unknown,
  headers: Record<string, string> = {},
  signal?: AbortSignal,
): Promise<Response> {
  const options: RequestInit = { method, headers, signal };
  if (body instanceof Blob) {
    options.headers = { ...headers, "content-type": body.type };
    options.body = body;
  } else if (body !== undefined) {
    options.headers = { ...headers, "content-type": "application/json" };
    options.body = JSON.stringify(body);
  }
  const response = await request(path, options);
  if (!response.ok) {
    throw errorFrom(response.status, await response.json().catch(() => null));
  }
  return response;
}

/** What `/api/source` answers, with its `ETag` as the version. */
export interface Source {
  content: string;
  version: string;
  modified: number;
}

export async function fetchSource(path: string): Promise<Source> {
  const response = await send("GET", `/api/source?path=${encodeURIComponent(path)}`);
  return { ...(await response.json()), version: etagOf(response) };
}

/** Quotes included: a save sends it back as it is. */
export function etagOf(response: Response): string {
  return response.headers.get("ETag")!;
}

/** Whether the file behind `url` exists: a file that mdame may not read
 * still does. */
export async function exists(url: string): Promise<boolean> {
  return request(url, { method: "HEAD" }).then(
    (response) => response.status !== 404,
    () => false,
  );
}
