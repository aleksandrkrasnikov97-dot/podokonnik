import assert from "node:assert/strict";
import { test } from "node:test";
import { type PauseInput, planPause } from "./pausePlan.ts";

const A = { id: "A", rect: { left: 0, top: 0, right: 1920, bottom: 1080 } };
const B = { id: "B", rect: { left: 1920, top: 0, right: 3840, bottom: 1080 } };
const base: PauseInput = {
  monitors: [A, B],
  windows: [],
  threshold: 0.8,
  performanceMode: "Disabled",
  power: {
    powerMode: "Balanced",
    hasBattery: false,
    acLineStatus: 1,
    config: { default: "Disabled", onBattery: "Minimal", onEnergySaver: "Extreme" },
  },
  focused: { isFullscreened: false, monitor: "A" },
};
const plan = (over: Partial<PauseInput>) => {
  const { paused, hidden } = planPause({ ...base, ...over });
  return [[...paused].join(""), [...hidden].join("")];
};

test("a game on one monitor does not touch the other one", () => {
  const game = { performanceMode: "Extreme", focused: { isFullscreened: true, monitor: "A" } };
  assert.deepEqual(plan(game), ["A", "A"]);
  // «Игровой режим» Windows
  assert.deepEqual(plan({ ...game, power: { ...base.power, powerMode: "GameMode" } }), ["A", "A"]);
  // щёлкнули на второй экран: игра всё ещё закрывает свой
  assert.deepEqual(plan({ windows: [{ monitor: "A", rect: A.rect }] }), ["A", "A"]);
});

test("one monitor works as before", () => {
  const one = { monitors: [A] };
  assert.deepEqual(plan(one), ["", ""]);
  assert.deepEqual(plan({ ...one, performanceMode: "Extreme", focused: { isFullscreened: true, monitor: null } }), ["A", "A"]);
});

test("saving power pauses every monitor but keeps the picture", () => {
  const power = { ...base.power, hasBattery: true, acLineStatus: 0 };
  assert.deepEqual(plan({ power, performanceMode: "Minimal" }), ["AB", ""]);
  assert.deepEqual(plan({ monitors: [A], power, performanceMode: "Minimal" }), ["A", ""]);
  assert.deepEqual(plan({ power: { ...base.power, powerMode: "BatterySaver" } }), ["AB", ""]);
});

test("a big window pauses the wallpaper, but a visible strip keeps it alive", () => {
  const rect = { ...B.rect, bottom: 1000 };
  assert.deepEqual(plan({ windows: [{ monitor: "B", rect }] }), ["B", ""]);
});
