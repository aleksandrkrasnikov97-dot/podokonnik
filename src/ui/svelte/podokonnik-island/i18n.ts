const RU = {
  unknown: "Без названия",
  podokonnik: "Подоконник",
  radio: "Радио",
  prev: "Назад",
  next: "Дальше",
  play: "Играть",
  pause: "Пауза",
};

const EN: typeof RU = {
  unknown: "Untitled",
  podokonnik: "Podokonnik",
  radio: "Radio",
  prev: "Previous",
  next: "Next",
  play: "Play",
  pause: "Pause",
};

const lang = (globalThis.navigator?.language || "ru").toLowerCase();
export const tr = /^(ru|uk|be|kk)/.test(lang) ? RU : EN;
