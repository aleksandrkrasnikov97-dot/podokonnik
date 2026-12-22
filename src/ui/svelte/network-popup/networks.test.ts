import assert from "node:assert/strict";
import { test } from "node:test";
import type { WlanBssEntry } from "@seelen-ui/lib/types";
import { KEEP_MISSING_MS, mergeScan, sortBySignal } from "./networks.ts";

const e = (ssid: string | null, signal: number, connected = false) =>
  ({ ssid, signal, connected, known: false }) as unknown as WlanBssEntry;
const names = (l: { ssid: string }[]) => l.map((n) => n.ssid);

test("first scan is sorted by signal, next ones do not move rows", () => {
  const first = mergeScan([], [e("a", 30), e("b", 90), e("c", 60)], 0, null);
  assert.deepEqual(names(first), ["b", "c", "a"]);
  const second = mergeScan(first, [e("a", 99), e("b", 10), e("c", 50), e("new", 100)], 2000, null);
  assert.deepEqual(names(second), ["b", "c", "a", "new"]);
  assert.equal(second[2]!.entries[0]!.signal, 99);
  assert.deepEqual(names(sortBySignal(second)), ["new", "a", "c", "b"]);
});

test("a network missing from a scan stays for a while, the selected one stays always", () => {
  const first = mergeScan([], [e("a", 30, true), e("b", 90)], 0, null);
  const soon = mergeScan(first, [], 5000, null);
  assert.deepEqual(names(soon), ["b", "a"]);
  assert.equal(soon[1]!.entries[0]!.connected, false);
  assert.deepEqual(names(mergeScan(soon, [], KEEP_MISSING_MS + 1, "a")), ["a"]);
});

test("access points of a network are grouped, hidden networks share one group", () => {
  const list = mergeScan([], [e("a", 30), e("a", 80), e(null, 10), e(null, 20)], 0, null);
  assert.deepEqual(names(list), ["a", ""]);
  assert.deepEqual(list.map((n) => n.entries.map((x) => x.signal)), [[80, 30], [20, 10]]);
});
