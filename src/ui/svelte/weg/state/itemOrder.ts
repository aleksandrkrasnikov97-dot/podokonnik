import type { WegItem } from "@seelen-ui/lib/types";
import { EXPLORER_UMID, isExplorerPath } from "./itemWindows.ts";

/**
 * Подоконник 6.1.4: незакреплённые программы исчезают с дока, когда их закрыли, и после перезагрузки вставали
 * в порядке запуска — расставленный мышью порядок «рассыпался». Порядок, который человек расставил сам, помним
 * отдельно: открытая снова программа возвращается на своё место.
 */
const STORAGE_KEY = "pk-dock-order";
const MAX_KEYS = 300;

/** Одно и то же для программы до и после перезапуска (id у незакреплённых временный). */
export function orderKey(item: WegItem): string {
  if (item.type !== "AppOrFile") return `id:${item.id}`;
  if (item.umid) return `app:${item.umid.toLowerCase()}`;
  if (isExplorerPath(item.path)) return `app:${EXPLORER_UMID}`;
  return `app:${item.path.toLowerCase()}`;
}

/** Новый порядок + программы, которых сейчас нет на доке: каждая остаётся за своим прежним соседом слева. */
export function mergeOrder(memory: string[], current: string[]): string[] {
  const result = [...new Set(current)];
  const present = new Set(result);
  let anchor = -1;
  for (const key of memory) {
    if (present.has(key)) {
      anchor = result.indexOf(key);
      continue;
    }
    anchor += 1;
    result.splice(anchor, 0, key);
    present.add(key);
  }
  return result.slice(0, MAX_KEYS);
}

/** Куда вставить программу, чтобы она встала на своё место; null — места не помним. */
export function rememberedIndex(memory: string[], current: string[], key: string): number | null {
  const at = memory.indexOf(key);
  if (at === -1) return null;
  for (let i = at - 1; i >= 0; i--) {
    const idx = current.indexOf(memory[i]!);
    if (idx !== -1) return idx + 1;
  }
  for (let i = at + 1; i < memory.length; i++) {
    const idx = current.indexOf(memory[i]!);
    if (idx !== -1) return idx;
  }
  return null;
}

/** Добавляет открытые программы: на запомненные места, а незнакомые — перед `fallbackId`, как раньше. */
export function insertByOrder(items: WegItem[], added: WegItem[], memory: string[], fallbackId: string): WegItem[] {
  const result = [...items];
  for (const item of added) {
    const remembered = rememberedIndex(memory, result.map(orderKey), orderKey(item));
    const fallback = result.findIndex((i) => i.id === fallbackId);
    result.splice(remembered ?? (fallback === -1 ? result.length : fallback), 0, item);
  }
  return result;
}

export function readOrder(): string[] {
  try {
    const value = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    return Array.isArray(value) ? value.filter((k) => typeof k === "string") : [];
  } catch {
    return [];
  }
}

export function saveOrder(items: WegItem[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(mergeOrder(readOrder(), items.map(orderKey))));
  } catch {
    // нет хранилища — порядок просто не запомнится
  }
}
