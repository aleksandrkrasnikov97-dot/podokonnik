import assert from "node:assert/strict";
import { test } from "node:test";

import { CLOCK_PRESETS, FACTORY_FORMAT, splitClockFormat } from "./clockFormat.ts";

test("time and date parts", () => {
  assert.deepEqual(splitClockFormat("HH:mm"), { time: "HH:mm", date: "" });
  assert.deepEqual(splitClockFormat("HH:mm:ss"), { time: "HH:mm:ss", date: "" });
  assert.deepEqual(splitClockFormat("ddd D MMM, HH:mm"), { time: "HH:mm", date: "ddd D MMM" });
  assert.deepEqual(splitClockFormat("dddd, D MMMM, HH:mm"), { time: "HH:mm", date: "dddd, D MMMM" });
  assert.deepEqual(splitClockFormat("DD.MM.YYYY, HH:mm"), { time: "HH:mm", date: "DD.MM.YYYY" });
  assert.deepEqual(splitClockFormat("h:mm A"), { time: "h:mm A", date: "" });
  assert.deepEqual(splitClockFormat("HH:mm · DD.MM"), { time: "HH:mm", date: "DD.MM" });
  assert.deepEqual(splitClockFormat("[Сейчас] HH:mm"), { time: "HH:mm", date: "" });
  assert.deepEqual(splitClockFormat("YYYY-MM-DD"), { time: "", date: "YYYY-MM-DD" });
});

test("factory format keeps the classic dock clock", () => {
  assert.deepEqual(splitClockFormat(FACTORY_FORMAT), { time: "HH:mm", date: "DD.MM.YYYY" });
});

test("every preset has a time part", () => {
  for (const p of CLOCK_PRESETS) assert.ok(splitClockFormat(p).time, p);
});
