import moment from "moment";

const ALIASES: Record<string, string> = { no: "nb" };

/** moment locale -> is it available; "en" is built in */
const loaded = new Map<string, boolean>([["en", true]]);

/** Имена locale в moment от точного к общему: «pt-PT» → pt-pt, pt */
export function momentCandidates(lang: string): string[] {
  const name = (ALIASES[lang] ?? lang).toLowerCase();
  const base = name.split("-")[0]!;
  return base === name ? [name] : [name, base];
}

/** Уже загруженная locale для языка; нет — английская */
export function momentLocaleOf(lang: string): string {
  return momentCandidates(lang).find((name) => loaded.get(name)) ?? "en";
}

export function isMomentLocaleSettled(lang: string): boolean {
  for (const name of momentCandidates(lang)) {
    const state = loaded.get(name);
    if (state === undefined) return false;
    if (state) return true;
  }
  return true;
}

/** Загружает даты только нужного языка (файлы делает scripts/build/steps/momentLocales.ts). Не бросает ошибок. */
export async function loadMomentLocale(
  lang: string,
  load: (name: string) => Promise<{ default: (m: typeof moment) => void }> = (name) => import(`/moment/${name}.js`),
): Promise<void> {
  for (const name of momentCandidates(lang)) {
    if (!loaded.has(name)) {
      try {
        (await load(name)).default(moment);
        loaded.set(name, true);
        // defining a locale also makes it the global one
        moment.locale("en");
      } catch {
        loaded.set(name, false);
      }
    }
    if (loaded.get(name)) return;
  }
}
