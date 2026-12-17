import assert from "node:assert/strict";
import { test } from "node:test";

import { cpuPercent, gpuPercent, memPercent, netRates, pushHistory, sky, sparkPath, speed, temp } from "./stats.ts";

const U: [string, string, string] = ["Кбит/с", "Мбит/с", "Гбит/с"];

test("load numbers", () => {
  assert.equal(cpuPercent([]), null);
  assert.equal(cpuPercent([{ usage: 10 }, { usage: 30 }] as never), 20);
  assert.equal(memPercent({ total: 16, free: 4, swapTotal: 0, swapFree: 0 }), 75);
  assert.equal(memPercent({ total: 0, free: 0, swapTotal: 0, swapFree: 0 }), null);
  assert.equal(gpuPercent([]), null);
  assert.equal(gpuPercent([{ usage: 5 }, { usage: 140 }] as never), 100);
});

test("network takes the busiest adapter, skips loopback", () => {
  const r = netRates([
    { name: "Wi-Fi", received: 1_000_000, transmitted: 50_000 },
    { name: "Radmin VPN", received: 990_000, transmitted: 60_000 },
    { name: "Loopback Pseudo-Interface 1", received: 9e9, transmitted: 9e9 },
  ] as never);
  assert.deepEqual(r, { down: 1_000_000, up: 60_000 });
});

test("speed in bits like providers", () => {
  assert.deepEqual(speed(0, "ru-RU", U), ["0", "Кбит/с"]);
  assert.deepEqual(speed(12_500, "ru-RU", U), ["100", "Кбит/с"]);
  assert.deepEqual(speed(1_550_000, "ru-RU", U), ["12,4", "Мбит/с"]);
  assert.deepEqual(speed(25_000_000, "ru-RU", U), ["200", "Мбит/с"]);
  assert.deepEqual(speed(150_000_000, "en-US", U), ["1.2", "Гбит/с"]);
});

test("history and sparkline", () => {
  assert.deepEqual(pushHistory([1, 2, 3], 4, 3), [2, 3, 4]);
  assert.equal(sparkPath([5], 100, 10), "");
  assert.equal(sparkPath([0, 10], 100, 10), "M0.0 10.0 L100.0 0.0");
});

test("weather helpers", () => {
  assert.equal(sky(0), "clear");
  assert.equal(sky(0, false), "night");
  assert.equal(sky(63), "rain");
  assert.equal(sky(75), "snow");
  assert.equal(sky(96), "storm");
  assert.equal(temp(4.6), "+5°");
  assert.equal(temp(-3.2), "−3°");
  assert.equal(temp(-0.3), "0°");
});
