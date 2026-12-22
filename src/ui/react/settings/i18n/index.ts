import i18n from "i18next";
import yaml from "js-yaml";
import { initReactI18next } from "react-i18next";

i18n.use(initReactI18next).init(
  {
    lng: "en",
    fallbackLng: "en",
    interpolation: {
      escapeValue: false,
    },
    resources: {},
  },
  undefined,
);

const loading = new Map<string, Promise<void>>();

/**
 * Подоконник 6.1.4: переводы лежат отдельными файлами рядом со страницей, загружаем только нужный язык и английский
 * (запасной). Раньше все 72 языка — 2,7 МБ — были внутри страницы и разбирались при каждом открытии настроек.
 */
function loadTranslation(lang: string): Promise<void> {
  let task = loading.get(lang);
  if (!task) {
    task = (async () => {
      const response = await fetch(`./translations/${lang}.yml`);
      if (!response.ok) throw new Error(`${response.status}`);
      i18n.addResourceBundle(lang, "translation", yaml.load(await response.text()));
    })().catch((error) => {
      console.error(`No translation for "${lang}":`, error);
      loading.delete(lang);
    });
    loading.set(lang, task);
  }
  return task;
}

let wanted = "en";
export async function setLanguage(lang: string): Promise<void> {
  wanted = lang;
  await loadTranslation(lang);
  if (wanted === lang) {
    await i18n.changeLanguage(lang);
  }
}

await loadTranslation("en");
export default i18n;
