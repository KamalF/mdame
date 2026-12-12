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

test("a newer request aborts the one before, which gives null", async () => {
  const latest = new Latest();
  const signals: AbortSignal[] = [];
  const first = latest.ask(
    (signal) =>
      new Promise<string>((_, reject) => {
        signals.push(signal);
        signal.addEventListener("abort", () => reject(signal.reason));
      }),
  );
  const second = latest.ask(async (signal) => {
    signals.push(signal);
    return "second";
  });
  expect(await first).toBeNull();
  expect(await second).toBe("second");
  expect(signals.map((signal) => signal.aborted)).toEqual([true, false]);
});

test("an answer that comes after the abort gives null", async () => {
  const latest = new Latest();
  let answer = (_: string) => {};
  const first = latest.ask(() => new Promise<string>((resolve) => (answer = resolve)));
  latest.abort();
  answer("old");
  expect(await first).toBeNull();
});

test("a busy mdame gets the request again, until a newer one replaces it", async () => {
  const latest = new Latest();
  const pauses: (() => void)[] = [];
  let asked = 0;
  const first = latest.ask(
    async () => {
      asked++;
      throw new ApiError("busy", "try again in a moment");
    },
    () => new Promise<void>((resolve) => pauses.push(resolve)),
  );
  await Bun.sleep(0);
  expect(pauses.length).toBe(1);
  const second = latest.ask(async () => "tree");
  pauses[0]!();
  expect(await first).toBeNull();
  expect(asked).toBe(1);
  expect(await second).toBe("tree");
});

test("another error of the newest request goes to the caller", async () => {
  const failed = new Latest().ask(async () => {
    throw new ApiError("not_found", "no such file");
  });
  await expect(failed).rejects.toThrow("no such file");
});

test("under steady events, one tree request stays open, and the newest gives the tree", async () => {
  const latest = new Latest();
  const open = new Set<AbortSignal>();
  let most = 0;
  const answers: Promise<string | null>[] = [];
  let answer = (_: string) => {};
  for (let event = 1; event <= 10; event++) {
    const ask = (signal: AbortSignal) =>
      new Promise<string>((resolve, reject) => {
        open.add(signal);
        most = Math.max(most, open.size);
        signal.addEventListener("abort", () => {
          open.delete(signal);
          reject(signal.reason);
        });
        answer = resolve;
      });
    answers.push(latest.ask(ask));
  }
  answer("tree 10");
  expect(await Promise.all(answers)).toEqual([...Array(9).fill(null), "tree 10"]);
  expect(most).toBe(1);
});
