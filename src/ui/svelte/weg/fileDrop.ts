// Подоконник 6.1.4: файлы, которые тащат на док, — как в панели задач Windows.
// Задержали файл над иконкой открытой программы — её окно выходит вперёд (можно бросить файл прямо в окно).
// Бросили файл на иконку программы — он открывается этой программой. Бросили на пустое место — закрепляется в доке.

import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { AppOrFileWegItem } from "./types.ts";
import { dockState } from "./state/items.svelte.ts";
import { getWindowsForItem, windowsState } from "./state/windows.svelte.ts";

const HOVER_MS = 600;

let hoverId: string | null = null;
let hoverTimer: ReturnType<typeof setTimeout> | undefined;

function itemAt(x: number, y: number): AppOrFileWegItem | null {
  const dpr = window.devicePixelRatio || 1;
  const el = document.elementFromPoint(x / dpr, y / dpr);
  const id = el?.closest<HTMLElement>("[data-item-id]")?.dataset.itemId;
  if (!id) return null;
  const item = dockState.items.find((i) => i.id === id);
  return item?.type === "AppOrFile" ? (item as AppOrFileWegItem) : null;
}

function resetHover() {
  clearTimeout(hoverTimer);
  hoverTimer = undefined;
  hoverId = null;
}

/** курсор с файлом над доком */
export function onFileDragOver(x: number, y: number) {
  const item = itemAt(x, y);
  if (!item) {
    resetHover();
    return;
  }
  if (item.id === hoverId) return;
  resetHover();
  hoverId = item.id;
  hoverTimer = setTimeout(() => {
    const win = getWindowsForItem(item, windowsState.dockWindows)[0];
    if (win) {
      invoke(SeelenCommand.WegToggleWindowState, { id: win.id, wasFocused: false }).catch(console.error);
    }
  }, HOVER_MS);
}

export function onFileDragLeave() {
  resetHover();
}

function quote(p: string) {
  return p.includes(" ") && !p.startsWith('"') ? `"${p}"` : p;
}

function isExe(p: string | null | undefined) {
  return !!p && p.toLowerCase().endsWith(".exe");
}

/** бросили файлы; false — бросили не на программу (тогда файлы закрепляются в доке) */
export async function onFileDrop(x: number, y: number, paths: string[]): Promise<boolean> {
  resetHover();
  const item = itemAt(x, y);
  if (!item || paths.length === 0) return false;

  const r = item.relaunch;
  if (r && isExe(r.command)) {
    const args = Array.isArray(r.args)
      ? [...r.args, ...paths]
      : [r.args ?? "", ...paths.map(quote)].filter(Boolean).join(" ");
    await invoke(SeelenCommand.Run, { program: r.command, args, workingDir: r.workingDir, elevated: false });
    return true;
  }
  if (isExe(item.path)) {
    await invoke(SeelenCommand.Run, { program: item.path, args: paths, workingDir: null, elevated: false });
    return true;
  }
  return false;
}
