const ctx = canvas.getContext("2d");
if (!ctx) return;

// «now» и «date» уже есть в области видимости (scope Date) — свои имена, иначе скрипт не запускается.
// 6.1.4: время и дата — по формату часов из настроек (clockTime / clockDate); без них — как раньше
const d = new Date();
const w = canvas.width;
const h = canvas.height;
const pad = (n) => (n < 10 ? "0" + n : "" + n);
const hasFmt = typeof clockTime === "string" && (clockTime.length > 0 || clockDate.length > 0);
const time = hasFmt ? clockTime : pad(d.getHours()) + ":" + pad(d.getMinutes());
const dateText = hasFmt ? clockDate : pad(d.getDate()) + "." + pad(d.getMonth() + 1) + "." + d.getFullYear();

ctx.clearRect(0, 0, w, h);
ctx.fillStyle = themeTokens.foregroundColor;
ctx.textAlign = "center";
ctx.textBaseline = "middle";

const fit = (text, size, weight, maxW) => {
  let s = size;
  ctx.font = weight + " " + s + "px 'Segoe UI Variable Text', 'Segoe UI', sans-serif";
  while (s > 6 && ctx.measureText(text).width > maxW) {
    s -= 1;
    ctx.font = weight + " " + s + "px 'Segoe UI Variable Text', 'Segoe UI', sans-serif";
  }
};

if (w >= h) {
  if (time && dateText) {
    // горизонтальный док: время сверху, дата снизу — как на панели задач Windows
    fit(time, h * 0.34, "600", w * 0.94);
    ctx.fillText(time, w / 2, h * 0.32);
    ctx.globalAlpha = 0.85;
    fit(dateText, h * 0.26, "400", w * 0.94);
    ctx.fillText(dateText, w / 2, h * 0.7);
    ctx.globalAlpha = 1;
  } else {
    // только время (или только дата) — одной строкой, крупнее
    const one = time || dateText;
    fit(one, h * 0.42, "600", w * 0.94);
    ctx.fillText(one, w / 2, h / 2);
  }
} else {
  // вертикальный док: часы и минуты в две строки, под ними день и месяц
  const day = pad(d.getDate()) + "." + pad(d.getMonth() + 1);
  const parts = time ? time.split(/[:\s]+/).filter((p) => p.length > 0) : [];
  const lines = parts.length >= 2 ? parts.slice(0, 3) : [pad(d.getHours()), pad(d.getMinutes())];
  const step = lines.length === 3 ? 0.2 : 0.28;
  fit("00", w * (lines.length === 3 ? 0.36 : 0.42), "600", w * 0.9);
  for (let i = 0; i < lines.length; i++) {
    ctx.fillText(lines[i], w / 2, h * (0.22 + step * i) - (lines.length === 3 ? h * 0.05 : 0));
  }
  if (!hasFmt || dateText) {
    ctx.globalAlpha = 0.85;
    fit(day, w * 0.28, "400", w * 0.92);
    ctx.fillText(day, w / 2, h * 0.8);
    ctx.globalAlpha = 1;
  }
}
