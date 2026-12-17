import { test } from "node:test";
import assert from "node:assert/strict";
import type { ToolbarState, WegItems } from "@seelen-ui/lib/types";
import { BAR_BUTTONS, BAR_DATE, buttonsPlace, DOCK_BUTTONS, placeButtons } from "./buttons.ts";

const inline = { id: "sep", template: 'return "|"' } as any;
const tb = (): ToolbarState => ({
  isReorderDisabled: false,
  left: ["@seelen/tb-user-menu", inline, "@default/focused-app"] as any,
  center: [BAR_DATE],
  right: [...BAR_BUTTONS.slice(0, 7), "@seelen/tb-power-menu", "@podokonnik/vpn", BAR_BUTTONS[7]] as any,
});
const weg = (): WegItems => ({
  isReorderDisabled: false,
  left: [{ type: "Plugin", id: "s", plugin: "@default/weg-start-menu" }] as any,
  center: [{ type: "AppOrFile", id: "a" } as any],
  right: [{ type: "Plugin", id: "t", plugin: "@podokonnik/weg-tray" }] as any,
});
let n = 0;
const id = () => `id${++n}`;

test("на док: кнопки уходят с панели и встают справа на доке по порядку, без повторов", () => {
  const r = placeButtons("dock", weg(), tb(), id);
  assert.deepEqual(r.weg.right.map((i: any) => i.plugin), DOCK_BUTTONS);
  assert.equal(r.weg.left.length, 1);
  assert.equal(r.weg.center.length, 1);
  assert.deepEqual(r.toolbar.center, []);
  assert.deepEqual(r.toolbar.right, ["@seelen/tb-power-menu", "@podokonnik/vpn"]);
  assert.equal(r.toolbar.left.length, 3, "левая часть и свои вставки не тронуты");
  assert.equal(buttonsPlace(r.weg), "dock");
});

test("обратно на панель: возвращаются на свои места, док очищается", () => {
  const onDock = placeButtons("dock", weg(), tb(), id);
  const r = placeButtons("bar", onDock.weg, onDock.toolbar, id);
  assert.deepEqual(r.toolbar, tb());
  assert.equal([...r.weg.left, ...r.weg.center, ...r.weg.right].some((i: any) => DOCK_BUTTONS.includes(i.plugin)), false);
  assert.equal(buttonsPlace(r.weg), "bar");
});

test("на панель второй раз ничего не дублирует; кнопку, которую перенесли влево, не дублирует", () => {
  const t = tb();
  t.right = t.right.filter((i) => i !== "@seelen/tb-system-tray");
  t.left.push("@seelen/tb-system-tray" as any);
  const r = placeButtons("bar", weg(), t, id);
  const all = [...r.toolbar.left, ...r.toolbar.center, ...r.toolbar.right].filter((i) => typeof i === "string");
  assert.equal(all.length, new Set(all).size);
  const again = placeButtons("bar", r.weg, r.toolbar, id);
  assert.deepEqual(again.toolbar, r.toolbar);
});
