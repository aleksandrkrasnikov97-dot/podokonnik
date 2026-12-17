const ctx = canvas.getContext("2d");
if (!ctx) return;

// «now» и «date» уже есть в области видимости (scope Date) — свои имена, иначе скрипт не запускается
const d = new Date();
const w = canvas.width;
const h = canvas.height;
const pad = (n) => (n < 10 ? "0" + n : "" + n);
const time = pad(d.getHours()) + ":" + pad(d.getMinutes());
const dateText = pad(d.getDate()) + "." + pad(d.getMonth() + 1) + "." + d.getFullYear();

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
  // горизонтальный док: время сверху, дата снизу — как на панели задач Windows
  fit(time, h * 0.34, "600", w * 0.94);
  ctx.fillText(time, w / 2, h * 0.32);
  ctx.globalAlpha = 0.85;
  fit(dateText, h * 0.26, "400", w * 0.94);
  ctx.fillText(dateText, w / 2, h * 0.7);
  ctx.globalAlpha = 1;
} else {
  // вертикальный док: часы и минуты в две строки, под ними день и месяц
  const day = pad(d.getDate()) + "." + pad(d.getMonth() + 1);
  fit("00", w * 0.42, "600", w * 0.9);
  ctx.fillText(pad(d.getHours()), w / 2, h * 0.22);
  ctx.fillText(pad(d.getMinutes()), w / 2, h * 0.5);
  ctx.globalAlpha = 0.85;
  fit(day, w * 0.28, "400", w * 0.92);
  ctx.fillText(day, w / 2, h * 0.8);
  ctx.globalAlpha = 1;
}
