import { afterAll, afterEach, expect, test } from "bun:test";
import { ApiError, Latest, request, send, setHold, whileBusy } from "./api.ts";

const realFetch = globalThis.fetch;
const fetched: string[] = [];
let lastInit: RequestInit | undefined;
globalThis.fetch = (async (url: string, init?: RequestInit) => {
  fetched.push(url);
  lastInit = init;
  return new Response("{}");
}) as typeof fetch;

afterEach(() => {
  setHold(null);
  fetched.length = 0;
});
afterAll(() => {
  globalThis.fetch = realFetch;
});

test("a held page sends only the state request, and says why", async () => {
  setHold("Try again once mdame is back.");
  await expect(request("/api/file?path=a.md")).rejects.toThrow("Try again once mdame is back.");
  await request("/api/state");
  expect(fetched).toEqual(["/api/state"]);
});

test("a request with a body keeps the caller's headers", async () => {
  await send("PUT", "/api/file?path=a.md", { content: "a" }, { "If-Match": '"v"' });
  expect(lastInit?.headers).toEqual({ "If-Match": '"v"', "content-type": "application/json" });
});

test("a busy mdame gets the same request again, after pauses that grow", async () => {
  const pauses: number[] = [];
  let asked = 0;
  const tree = await whileBusy(
    async () => {
      asked++;
      if (asked < 3) throw new ApiError("busy", "try again in a moment");
      return "tree";
    },
    async (ms) => {
      pauses.push(ms);
    },
  );
  expect(tree).toBe("tree");
  expect(pauses).toEqual([500, 1000]);
});

test("another error stops the requests at once", async () => {
  let asked = 0;
  const failed = whileBusy(
    async () => {
      asked++;
      throw new ApiError("internal", "the walk failed");
    },
    async () => {},
  );
  await expect(failed).rejects.toThrow("the walk failed");
  expect(asked).toBe(1);
});

test("a newer request aborts the one before, and abort the newest", () => {
  const latest = new Latest();
  const first = latest.next();
  const second = latest.next();
  expect([first.aborted, second.aborted]).toEqual([true, false]);
  latest.abort();
  expect(second.aborted).toBe(true);
});

test("a request aborted while mdame is busy is not sent again", async () => {
  const latest = new Latest();
  const signal = latest.next();
  let sent = 0;
  const asked = whileBusy(
    async () => {
      signal.throwIfAborted();
      sent++;
      throw new ApiError("busy", "try again in a moment");
    },
    async () => void latest.next(),
  );
  await expect(asked).rejects.toThrow();
  expect(sent).toBe(1);
});
