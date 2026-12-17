import assert from "node:assert/strict";
import { test } from "node:test";
import type { Settings, ThemeId } from "@seelen-ui/lib/types";

import { applyStyle, parseStyles, sameLook, snapshot, upsert } from "./styles.ts";

const T = "@default/theme" as ThemeId;
const NAMES = ["--pk-panel-color", "--pk-glow", "--pk-round"];

function settings(): Settings {
  return {
    byTheme: { [T]: { "--pk-panel-color": "#112233", "--pk-glow": "0.4", "--other": "x" } },
    byWidget: {
      "@seelen/weg": { enabled: true, size: 40, spaceBetweenItems: 8, padding: 8, margin: 8, mode: "MinContent", position: "Bottom" },
      "@seelen/fancy-toolbar": { enabled: true, itemSize: 20, margin: 0, position: "Top" },
    },
  } as unknown as Settings;
}

test("snapshot takes our vars and dock/bar look, not other settings", () => {
  const st = snapshot("Ночь", settings(), T, NAMES);
  assert.deepEqual(st.vars, { "--pk-panel-color": "#112233", "--pk-glow": "0.4" });
  assert.equal(st.weg.size, 40);
  assert.equal(st.bar.position, "Top");
  assert.equal((st.weg as Record<string, unknown>).enabled, undefined);
});

test("applyStyle restores look and keeps everything else", () => {
  const st = snapshot("A", settings(), T, NAMES);
  const s2 = settings();
  s2.byTheme[T] = { "--pk-round": "2", "--other": "y" };
  (s2.byWidget["@seelen/weg"] as any).size = 64;
  (s2.byWidget["@seelen/weg"] as any).enabled = false;
  const out = applyStyle(s2, st, T, NAMES);
  assert.deepEqual(out.byTheme[T], { "--other": "y", "--pk-panel-color": "#112233", "--pk-glow": "0.4" });
  assert.equal((out.byWidget["@seelen/weg"] as any).size, 40);
  assert.equal((out.byWidget["@seelen/weg"] as any).enabled, false);
});

test("upsert replaces by name and puts newest first", () => {
  const a = { name: "A", vars: {}, weg: {}, bar: {} };
  const b = { name: "B", vars: {}, weg: {}, bar: {} };
  const a2 = { name: " a ", vars: { x: "1" }, weg: {}, bar: {} };
  assert.deepEqual(upsert(upsert([a], b), a2).map((x) => x.name), [" a ", "B"]);
});

test("parseStyles drops junk", () => {
  assert.deepEqual(parseStyles("oops", NAMES), []);
  const out = parseStyles(
    JSON.stringify([
      { name: "  Ночь ", vars: { "--pk-glow": "0.5", "--evil": "x" }, weg: { size: 48, position: "Left", padding: "9" }, bar: {} },
      { name: "" },
      5,
    ]),
    NAMES,
  );
  assert.deepEqual(out, [{ name: "Ночь", vars: { "--pk-glow": "0.5" }, weg: { size: 48, position: "Left" }, bar: {} }]);
});

test("sameLook ignores name and key order", () => {
  const a = { name: "A", vars: { "--pk-glow": "1", "--pk-round": "2" }, weg: { size: 4, margin: 1 }, bar: {} };
  const b = { name: "B", vars: { "--pk-round": "2", "--pk-glow": "1" }, weg: { margin: 1, size: 4 }, bar: {} };
  assert.equal(sameLook(a, b, NAMES), true);
  assert.equal(sameLook(a, { ...b, weg: { size: 5, margin: 1 } }, NAMES), false);
});
