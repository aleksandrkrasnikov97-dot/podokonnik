import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import type { PodokonnikFxSettings } from "@seelen-ui/lib/types";
import { signal } from "@preact/signals";

/** настройки живых эффектов Подоконника (снег, листопад, сугробы) */
export const fxSettings = signal<PodokonnikFxSettings | null>(null);

export async function loadFxSettings() {
  fxSettings.value = await invoke(SeelenCommand.PodokonnikGetFx);
}

export async function patchFxSettings(patch: Partial<PodokonnikFxSettings>) {
  if (!fxSettings.value) return;
  const next = { ...fxSettings.value, ...patch };
  fxSettings.value = next;
  await invoke(SeelenCommand.PodokonnikSetFx, { settings: next });
}

// программа сама поменяла настройки (пришла погода и т. п.)
subscribe(SeelenEvent.PodokonnikFxChanged, ({ payload }) => {
  fxSettings.value = payload;
});

/** «Найти» город для погоды «как на улице»; возвращает текст ошибки */
export async function setWeatherCity(city: string): Promise<string | null> {
  try {
    fxSettings.value = await invoke(SeelenCommand.PodokonnikWeatherCity, { city });
    return null;
  } catch (e) {
    return String(e);
  }
}
