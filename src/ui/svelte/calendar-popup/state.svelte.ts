import { Settings } from "@seelen-ui/lib";
import type { Settings as SettingsType, StartOfWeek } from "@seelen-ui/lib/types";
import { locale } from "./i18n/index.ts";
import moment from "moment";
import { untrack } from "svelte";
import { loadMomentLocale, momentLocaleOf } from "libs/ui/svelte/utils/momentLocale.ts";

let settings = $state<SettingsType>(await Settings.getAsync());
Settings.onChange((s) => (settings = s));

// Local reactive state
let viewMode = $state<"month" | "year">("month");

const startDayMap: Record<StartOfWeek, number> = {
  Sunday: 0,
  Monday: 1,
  Saturday: 6,
};

let momentLang = $state("en");

async function applyMomentLocale(lang: string, startOfWeek: StartOfWeek) {
  await loadMomentLocale(lang);
  if (settings.language !== lang) return;
  const name = momentLocaleOf(lang);
  moment.updateLocale(name, {
    week: { dow: startDayMap[startOfWeek] ?? 0 },
    postformat: (str: string) => str,
  });
  momentLang = name;
}
const initial = untrack(() => settings);
await applyMomentLocale(initial.language, initial.startOfWeek);

$effect.root(() => {
  $effect(() => {
    const lang = settings.language;
    locale.set(lang);
    applyMomentLocale(lang, settings.startOfWeek);
  });
});

class State {
  get viewMode() {
    return viewMode;
  }
  set viewMode(value: "month" | "year") {
    viewMode = value;
  }
  get settings() {
    return settings;
  }
  get momentLang() {
    return momentLang;
  }
}

export const globalState = new State();
