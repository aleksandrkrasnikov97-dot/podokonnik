import { test } from "node:test";
import assert from "node:assert/strict";
import type { ToolbarState, WegItems } from "@seelen-ui/lib/types";
import { BAR_BUTTONS, BAR_DATE, BAR_SEARCH, buttonsPlace, DOCK_BUTTONS, placeButtons } from "./buttons.ts";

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

import { barHas, barSet, DOCK_MEDIA, dockHas, dockSet } from "./buttons.ts";

test("док: включить и выключить плагин, медиаплеер и «Пуск»", () => {
  let w = weg();
  w = dockSet(w, "@default/weg-trash-bin", true, id);
  assert.equal((w.right.at(-1) as any).plugin, "@default/weg-trash-bin");
  assert.equal(dockSet(w, "@default/weg-trash-bin", true, id), w, "второй раз не добавляет");
  w = dockSet(w, DOCK_MEDIA, true, id);
  assert.equal((w.right.at(-1) as any).type, "Media");
  assert.ok(dockHas(w, DOCK_MEDIA));
  w = dockSet(w, DOCK_MEDIA, false);
  assert.ok(!dockHas(w, DOCK_MEDIA));
  w = dockSet(w, "@default/weg-start-menu", false);
  assert.equal(w.left.length, 0);
  w = dockSet(w, "@default/weg-start-menu", true, id);
  assert.equal((w.left[0] as any).plugin, "@default/weg-start-menu");
});

test("панель: выключить музыку и вернуть её на своё место", () => {
  let t = tb();
  const before = [...t.right];
  t = barSet(t, "@seelen/tb-media-popup", false);
  assert.ok(!barHas(t, "@seelen/tb-media-popup"));
  t = barSet(t, "@seelen/tb-media-popup", true);
  assert.deepEqual(t.right, before);
  t = barSet(t, "@default/cpu-usage", true);
  assert.equal(t.right.at(-1), "@default/cpu-usage");
});

test("поиск программ встаёт слева первым и убирается", () => {
  const on = barSet(tb(), BAR_SEARCH, true);
  assert.equal(on.left[0], BAR_SEARCH);
  assert.equal(on.left.length, 4);
  assert.deepEqual(on.right, tb().right);
  assert.deepEqual(barSet(on, BAR_SEARCH, true), on, "второй раз не добавляется");
  assert.deepEqual(barSet(on, BAR_SEARCH, false), tb());
});
