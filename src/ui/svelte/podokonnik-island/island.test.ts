import assert from "node:assert/strict";
import { test } from "node:test";

import { barOffset, islandRect, mmss, pickNow, shouldShow } from "./island.ts";

const L = { unknown: "?", podokonnik: "Подоконник", radio: "Радио" };
const tl = (pos: number, end: number, upd = 0) => ({ start: 0, end, position: pos, minSeek: 0, maxSeek: end, lastUpdatedTime: upd });
const sess = (over: object) =>
  ({ umid: "a", title: "Song", author: "Artist", thumbnail: null, owner: { name: "Spotify" }, timeline: tl(10e9, 200e9), playing: false, default: true, ...over }) as never;
const music = (on: boolean, status = "playing") =>
  ({ settings: { on, radioOn: false }, title: on ? "Своя" : "", status }) as never;

test("prefers what plays in Windows, then own music, then the paused session", () => {
  const playing = pickNow([sess({ umid: "p", playing: true, timeline: tl(10e9, 200e9, 1000) })], music(true), 3000, L)!;
  assert.equal(playing.umid, "p");
  assert.equal(playing.pos, 10_000 + 2000);
  assert.equal(playing.end, 200_000);
  const own = pickNow([sess({})], music(true), 0, L)!;
  assert.equal(own.kind, "own");
  assert.equal(own.sub, "Подоконник");
  const paused = pickNow([sess({})], music(false), 0, L)!;
  assert.equal(paused.kind, "sys");
  assert.equal(paused.playing, false);
  assert.equal(pickNow([], null, 0, L), null);
});

test("shows while playing, a moment after pause, on hover; never over fullscreen", () => {
  const np = { playing: false } as never;
  assert.equal(shouldShow(np, { now: 10_000, lastPlaying: 5_000, hovered: false, fullscreen: false }), true);
  assert.equal(shouldShow(np, { now: 20_000, lastPlaying: 5_000, hovered: false, fullscreen: false }), false);
  assert.equal(shouldShow(np, { now: 20_000, lastPlaying: 5_000, hovered: true, fullscreen: false }), true);
  assert.equal(shouldShow({ playing: true } as never, { now: 0, lastPlaying: 0, hovered: false, fullscreen: true }), false);
  assert.equal(shouldShow(null, { now: 0, lastPlaying: 0, hovered: true, fullscreen: false }), false);
});

test("sits under a top bar, centered, in physical pixels", () => {
  assert.equal(barOffset({ enabled: true, position: "Top", itemSize: 20, padding: 4, margin: 2 }), 32);
  assert.equal(barOffset({ enabled: true, position: "Bottom", itemSize: 20 }), 0);
  assert.equal(barOffset({ enabled: false, position: "Top", itemSize: 20 }), 0);
  assert.deepEqual(islandRect({ left: 0, top: 0, right: 1920, bottom: 1080 }, 1.5, 40, 200, 40), {
    left: 810,
    top: 60,
    right: 1110,
    bottom: 120,
  });
  assert.equal(mmss(61_400), "1:01");
});
