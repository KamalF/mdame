import type { Bindings } from "./keys.ts";

/** What `/api/state` answers. */
export interface State {
  version: string;
  workspace: Workspace;
  /** The built-ins, then the user themes. */
  themes: string[];
  /** `--read-only`: the routes that write answer 403. */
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

/** Whether the file behind `url` exists: a file too large or unreadable
 * to serve still does. */
export async function exists(url: string): Promise<boolean> {
  return request(url, { method: "HEAD" }).then(
    (response) => response.status !== 404,
    () => false,
  );
}
