import assert from "node:assert/strict";
import { test } from "node:test";
import { isOutside, moved, slotAt } from "./reorder.ts";

const tiles = [0, 1, 2, 3].map((i) => ({ left: (i % 2) * 100, top: Math.floor(i / 2) * 100, width: 90, height: 90 }));

test("место под указателем", () => {
  assert.equal(slotAt(10, 10, tiles), 0);
  assert.equal(slotAt(150, 10, tiles), 1);
  assert.equal(slotAt(150, 150, tiles), 3);
  assert.equal(slotAt(95, 10, tiles), null);
  assert.equal(slotAt(500, 500, tiles), null);
});

test("перестановка не теряет значки", () => {
  assert.deepEqual(moved(["a", "b", "c", "d"], 0, 2), ["b", "c", "a", "d"]);
  assert.deepEqual(moved(["a", "b", "c", "d"], 3, 0), ["d", "a", "b", "c"]);
  assert.deepEqual(moved(["a", "b"], 0, 99), ["b", "a"]);
  assert.deepEqual(moved(["a", "b"], 5, 0), ["a", "b"]);
});

test("вынесли из папки", () => {
  assert.equal(isOutside(50, 50, 300, 300), false);
  assert.equal(isOutside(-5, 50, 300, 300), false);
  assert.equal(isOutside(-40, 50, 300, 300), true);
  assert.equal(isOutside(50, 340, 300, 300), true);
});
