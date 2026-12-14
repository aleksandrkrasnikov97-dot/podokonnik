// подписи виджета; язык — как у системы (Подоконник в основном на русском)
const RU = {
  lock: "Закрепить на месте",
  settings: "Настроить этот виджет…",
  remove: "Убрать с рабочего стола",
  resize: "Изменить размер",
  size: "Размер",
  size_s: "Маленький",
  size_m: "Средний",
  size_l: "Большой",
  style: "Оформление",
  st_night: "Ночь",
  st_ocean: "Океан",
  st_glass: "Стекло",
  st_light: "Светлое",
  v_digital: "Цифровые часы",
  v_analog: "Стрелочные часы",
  v_month: "Месяц",
  v_date: "Сегодняшняя дата",
  note_title: "Заметка",
  note_ph: "Напишите что-нибудь…",
  error: "Ошибка",
  pl_unknown: "Без названия",
  pl_idle: "Ничего не играет",
  pl_radio: "Радио",
  pl_podokonnik: "Подоконник",
};

const EN: typeof RU = {
  lock: "Pin in place",
  settings: "Customize this widget…",
  remove: "Remove from desktop",
  resize: "Resize",
  size: "Size",
  size_s: "Small",
  size_m: "Medium",
  size_l: "Large",
  style: "Style",
  st_night: "Night",
  st_ocean: "Ocean",
  st_glass: "Glass",
  st_light: "Light",
  v_digital: "Digital clock",
  v_analog: "Analog clock",
  v_month: "Month",
  v_date: "Today's date",
  note_title: "Note",
  note_ph: "Write something…",
  error: "Error",
  pl_unknown: "Untitled",
  pl_idle: "Nothing playing",
  pl_radio: "Radio",
  pl_podokonnik: "Podokonnik",
};

const lang = (globalThis.navigator?.language || "ru").toLowerCase();
const isRu = /^(ru|uk|be|kk)/.test(lang);
export const locale = isRu ? "ru-RU" : lang;
const dict = isRu ? RU : EN;

export function tr(key: keyof typeof RU): string {
  return dict[key];
}
