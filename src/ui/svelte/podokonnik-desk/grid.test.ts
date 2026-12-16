import assert from "node:assert/strict";
import { test } from "node:test";
import { snapToFreeCell } from "./grid.ts";

const area = { x: 0, y: 0, w: 1920, h: 1040 };

test("встаёт на сетку", () => {
    const p = snapToFreeCell({ x: 103, y: 61, w: 168, h: 168 }, area, [], [], 24);
    assert.equal(p.x % 24, 0);
    assert.equal(p.y % 24, 0);
    assert.ok(Math.abs(p.x - 103) <= 12);
  });

test("не ложится на другой виджет и оставляет зазор", () => {
    const other = { x: 96, y: 48, w: 168, h: 168 };
    const p = snapToFreeCell({ x: 100, y: 50, w: 168, h: 168 }, area, [other], [], 24);
    const r = { ...p, w: 168, h: 168 };
    const gapOk = r.x >= other.x + other.w + 24 || r.x + r.w + 24 <= other.x || r.y >= other.y + other.h + 24 || r.y + r.h + 24 <= other.y;
    assert.equal(gapOk, true);
  });

test("не закрывает значки рабочего стола", () => {
    const icons = [{ x: 1830, y: 30, w: 76, h: 100 }];
    const p = snapToFreeCell({ x: 1700, y: 24, w: 168, h: 168 }, area, [], icons, 24);
    const r = { ...p, w: 168, h: 168 };
    const hit = r.x < 1830 + 76 && 1830 < r.x + r.w && r.y < 30 + 100 && 30 < r.y + r.h;
    assert.equal(hit, false);
  });

test("не вылезает за рабочую область", () => {
    const p = snapToFreeCell({ x: 1900, y: 1000, w: 360, h: 168 }, area, [], [], 24);
    assert.ok(p.x + 360 <= 1920);
    assert.ok(p.y + 168 <= 1040);
  });

test("масштаб 150 %: шаг 36", () => {
    const p = snapToFreeCell({ x: 500, y: 500, w: 252, h: 252 }, { x: 0, y: 0, w: 2880, h: 1560 }, [], [], 36);
    assert.equal(p.x % 36, 0);
    assert.equal(p.y % 36, 0);
  });
