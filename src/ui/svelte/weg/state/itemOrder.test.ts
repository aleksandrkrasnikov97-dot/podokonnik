import assert from "node:assert/strict";
import { test } from "node:test";
import type { WegItem } from "@seelen-ui/lib/types";
import { insertByOrder, mergeOrder, orderKey, rememberedIndex } from "./itemOrder.ts";

const sep = (id: string) => ({ type: "Separator", id }) as unknown as WegItem;
const app = (umid: string | null, path = "") =>
  ({ type: "AppOrFile", id: `tmp-${Math.random()}`, umid, path, pinned: false }) as unknown as WegItem;
const names = (items: WegItem[]) => items.map((i) => (i.type === "AppOrFile" ? i.umid : i.id));

test("reboot: apps return to their places whatever order they are launched in", () => {
  const memory = [sep("L"), app("A"), app("B"), app("C"), sep("R")].map(orderKey);
  for (const launch of [["C", "A", "B"], ["B", "C", "A"], ["A", "B", "C"], ["C", "B", "A"]]) {
    let items = [sep("L"), sep("R")];
    for (const name of launch) items = insertByOrder(items, [app(name)], memory, "R");
    assert.deepEqual(names(items), ["L", "A", "B", "C", "R"]);
  }
});

test("unknown apps are added at the end of the center, as before", () => {
  const items = insertByOrder([sep("L"), app("A"), sep("R")], [app("X"), app("Y")], [], "R");
  assert.deepEqual(names(items), ["L", "A", "X", "Y", "R"]);
});

test("closed apps keep their place when others are reordered", () => {
  assert.deepEqual(mergeOrder(["L", "a", "b", "c", "R"], ["L", "c", "a", "R"]), ["L", "c", "a", "b", "R"]);
  assert.deepEqual(mergeOrder(["b", "L"], ["L", "a"]), ["b", "L", "a"]);
  assert.deepEqual(mergeOrder([], ["a", "a", "b"]), ["a", "b"]);
});

test("apps placed left of the separator stay there", () => {
  assert.equal(rememberedIndex(["start", "a", "L", "R"], ["start", "L", "R"], "a"), 1);
  assert.equal(rememberedIndex(["a", "L"], ["L"], "zzz"), null);
});

test("pinned Explorer (path) and its window (umid) share the key", () => {
  assert.equal(orderKey(app(null, "C:\\Windows\\explorer.exe")), orderKey(app("Microsoft.Windows.Explorer")));
});
