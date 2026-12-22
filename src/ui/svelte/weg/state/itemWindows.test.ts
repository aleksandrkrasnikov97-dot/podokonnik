import assert from "node:assert/strict";
import { test } from "node:test";
import type { AppOrFileWegItem } from "../types.ts";
import { getWindowsForItem } from "./itemWindows.ts";

function item(path: string, umid: string | null = null): AppOrFileWegItem {
  return {
    type: "AppOrFile",
    id: "x",
    displayName: "x",
    umid,
    path,
    pinned: true,
    preventPinning: false,
    relaunch: null,
  } as unknown as AppOrFileWegItem;
}

function win(id: string, umid: string | null, path: string | null) {
  return { id, umid, process: { path } };
}

const explorerWindow = win("1", "Microsoft.Windows.Explorer", "C:\\Windows\\explorer.exe");
const chromeApp = win("2", "Chrome._crx_abc", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe");
const notepad = win("3", null, "C:\\Windows\\System32\\notepad.exe");

test("pinned Explorer (path, no umid) groups Explorer windows", () => {
  const found = getWindowsForItem(item("C:\\Windows\\explorer.exe"), [explorerWindow, chromeApp, notepad]);
  assert.deepEqual(found.map((w) => w.id), ["1"]);
});

test("Explorer umid only maps to explorer.exe items", () => {
  assert.equal(getWindowsForItem(item("C:\\Windows\\System32\\notepad.exe"), [explorerWindow]).length, 0);
});

test("windows with another umid are not grouped by path", () => {
  const chrome = item("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe");
  assert.equal(getWindowsForItem(chrome, [chromeApp]).length, 0);
});

test("items with a umid still match exactly", () => {
  assert.equal(getWindowsForItem(item("C:\\x.exe", "Chrome._crx_abc"), [chromeApp]).length, 1);
  assert.equal(getWindowsForItem(item("C:\\Windows\\explorer.exe", "Other"), [explorerWindow]).length, 0);
});

test("windows without umid match by path", () => {
  assert.equal(getWindowsForItem(item("c:\\windows\\system32\\NOTEPAD.exe"), [notepad]).length, 1);
});
