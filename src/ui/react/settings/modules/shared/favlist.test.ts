import assert from "node:assert/strict";
import { test } from "node:test";

import { parseStore, toggled } from "./favlist.ts";

test("toggled adds to the front and removes", () => {
  const a = toggled([], { id: "a" });
  const ab = toggled(a, { id: "b", name: "B" });
  assert.deepEqual(ab.map((f) => f.id), ["b", "a"]);
  assert.deepEqual(toggled(ab, { id: "a" }).map((f) => f.id), ["b"]);
});

test("parseStore keeps only sane entries", () => {
  assert.deepEqual(parseStore("not json"), {});
  assert.deepEqual(parseStore("null"), {});
  const s = parseStore(JSON.stringify({
    cursors: [
      { id: "web-x", name: "X", pics: ["https://a/b.png", "javascript:alert(1)", 5] },
      { id: "web-x" },
      { nope: 1 },
    ],
    icons: "bad",
    other: [{ id: "z" }],
  }));
  assert.deepEqual(s, { cursors: [{ id: "web-x", name: "X", sub: undefined, pics: ["https://a/b.png"] }] });
});
