import { invoke, SeelenCommand } from "@seelen-ui/lib";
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
