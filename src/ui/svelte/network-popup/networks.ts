import type { WlanBssEntry } from "@seelen-ui/lib/types";

/** Подоконник 6.1.4: сеть в списке; `ssid` пустой — все скрытые сети вместе. */
export interface TrackedNetwork {
  ssid: string;
  /** точки доступа сети, самая сильная первой */
  entries: WlanBssEntry[];
  seenAt: number;
}

/** Сеть часто выпадает из одного-двух сканирований подряд — сразу из списка её не убираем. */
export const KEEP_MISSING_MS = 25_000;

const strength = (n: TrackedNetwork) => n.entries[0]?.signal ?? 0;

export function sortBySignal(networks: TrackedNetwork[]): TrackedNetwork[] {
  return networks.toSorted((a, b) => strength(b) - strength(a));
}

/**
 * Новое сканирование не переставляет строки: список сортировался по силе сигнала каждые 2 секунды, сети прыгали
 * под мышью, и нажать на нужную не получалось. Знакомые сети остаются на местах, новые добавляются в конец.
 * `keep` — выбранная сеть (в ней вводят пароль), её не убираем, даже если она пропала.
 */
export function mergeScan(
  prev: TrackedNetwork[],
  scan: WlanBssEntry[],
  now: number,
  keep: string | null,
): TrackedNetwork[] {
  const groups = new Map<string, WlanBssEntry[]>();
  for (const entry of scan) {
    const ssid = entry.ssid ?? "";
    const group = groups.get(ssid);
    if (group) group.push(entry);
    else groups.set(ssid, [entry]);
  }
  for (const group of groups.values()) group.sort((a, b) => b.signal - a.signal);

  const result: TrackedNetwork[] = [];
  for (const network of prev) {
    const entries = groups.get(network.ssid);
    if (entries) {
      result.push({ ssid: network.ssid, entries, seenAt: now });
      groups.delete(network.ssid);
    } else if (network.ssid === keep || now - network.seenAt < KEEP_MISSING_MS) {
      result.push({ ...network, entries: network.entries.map((e) => ({ ...e, connected: false })) });
    }
  }
  const added = [...groups].map(([ssid, entries]) => ({ ssid, entries, seenAt: now }));
  return [...result, ...sortBySignal(added)];
}
