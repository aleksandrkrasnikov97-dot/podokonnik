// Подоконник: настройки окон (стекло, выделение, панель задач и «Пуск» как в 5.x) — одно состояние на всю страницу
// «Оформление»: разделы сохраняют общий объект и не затирают изменения друг друга.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { PodokonnikWindows } from "@seelen-ui/lib/types";
import { signal } from "@preact/signals";

export const winSettings = signal<PodokonnikWindows | null>(null);
/** можно выбрать «Как в Подоконнике 5» (только Windows 11) */
export const xstyleSupported = signal(false);

/** при открытии страницы — свежие (защита от сбоев могла сама выключить панель в стиле 5.x) */
export function loadWin() {
  invoke(SeelenCommand.PodokonnikWindowsGet)
    .then((s) => (winSettings.value = s))
    .catch(() => {});
  invoke(SeelenCommand.PodokonnikXstyleSupported)
    .then((ok) => (xstyleSupported.value = ok))
    .catch(() => {});
}

/** только на экране (пока тянут ползунок) */
export function showWin(patch: Partial<PodokonnikWindows>) {
  if (winSettings.value) winSettings.value = { ...winSettings.value, ...patch };
}

export function saveWin(patch: Partial<PodokonnikWindows>) {
  const cur = winSettings.value;
  if (!cur) return;
  const next = { ...cur, ...patch };
  winSettings.value = next;
  invoke(SeelenCommand.PodokonnikWindowsSet, { settings: next }).catch(() => {});
}
