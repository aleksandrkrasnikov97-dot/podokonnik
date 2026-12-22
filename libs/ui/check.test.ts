import assert from "node:assert/strict";
import { test } from "node:test";
import { z } from "zod";
import { is, nullish, optional, shape } from "./check.ts";

test("behaves like the zod schemas it replaces", () => {
  const ours = shape<any>(
    { style: is.record, name: is.string, tip: nullish(is.string), n: optional(is.number) },
    () => ({ style: {} }),
  );
  const theirs = z.object({
    style: z.record(z.string(), z.any()).default({}),
    name: z.string(),
    tip: z.string().nullish(),
    n: z.number().optional(),
  });
  const cases: unknown[] = [
    { name: "a" },
    { name: "a", extra: 1, tip: null },
    { name: "a", style: { color: "red" }, n: 2 },
    { name: 5 },
    {},
    { name: "a", style: null },
    { name: "a", style: [] },
    { name: "a", n: null },
    { name: "a", n: NaN },
    { name: "a", tip: 3 },
    null,
    undefined,
    "text",
    [],
  ];
  for (const value of cases) {
    assert.deepEqual(ours.tryParse(value), theirs.safeParse(value).data, JSON.stringify(value));
  }
  assert.throws(() => ours.parse({}));
});

test("defaults are not shared between results", () => {
  const s = shape<{ style: Record<string, string> }>({ style: is.record }, () => ({ style: {} }));
  s.parse({}).style["a"] = "1";
  assert.deepEqual(s.parse({}).style, {});
});
