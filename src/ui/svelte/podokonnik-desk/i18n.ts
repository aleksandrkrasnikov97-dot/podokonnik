// небольшие подписи виджета; язык — как у системы (Подоконник в основном на русском)
const RU = {
  move: "Перетащить",
  lock: "Закрепить",
  unlock: "Открепить",
  settings: "Настроить виджеты",
  resize: "Изменить размер",
  note_ph: "Заметка…",
  today: "Сегодня",
};

const EN: typeof RU = {
  move: "Drag",
  lock: "Pin in place",
  unlock: "Unpin",
  settings: "Widget settings",
  resize: "Resize",
  note_ph: "Note…",
  today: "Today",
};

const lang = (globalThis.navigator?.language || "ru").toLowerCase();
export const locale = /^(ru|uk|be|kk)/.test(lang) ? "ru-RU" : lang;
const dict = /^(ru|uk|be|kk)/.test(lang) ? RU : EN;

export function tr(key: keyof typeof RU): string {
  return dict[key];
}
