const ctx = canvas.getContext("2d");
if (!ctx) return;
const w = canvas.width;
const h = canvas.height;
ctx.clearRect(0, 0, w, h);
const color = themeTokens.foregroundColor;
ctx.strokeStyle = color;
ctx.fillStyle = color;
ctx.lineCap = "round";
ctx.lineJoin = "round";

// сеть, звук и (на ноутбуке) батарея в одной кнопке, как в углу панели задач Windows 11
const hasBattery = !!batteries && batteries.length > 0;
const n = hasBattery ? 3 : 2;
const cell = Math.min(w / n, h);
const s = cell * 0.7;
ctx.lineWidth = Math.max(1, s * 0.09);
const cy = h / 2;
const x0 = (w - cell * n) / 2 + cell / 2;

// --- сеть: Wi-Fi дугами, провод — экраном, нет сети — перечёркнутые дуги
const nx = x0;
const wifi = !!usingInterface && usingInterface.type === "IEEE80211";
if (online && !wifi) {
  const mw = s * 0.78;
  const mh = s * 0.5;
  ctx.beginPath();
  ctx.roundRect(nx - mw / 2, cy - mh / 2 - s * 0.1, mw, mh, s * 0.06);
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(nx, cy + mh / 2 - s * 0.1);
  ctx.lineTo(nx, cy + s * 0.3);
  ctx.moveTo(nx - s * 0.2, cy + s * 0.3);
  ctx.lineTo(nx + s * 0.2, cy + s * 0.3);
  ctx.stroke();
} else {
  const by = cy + s * 0.32;
  ctx.globalAlpha = online ? 1 : 0.45;
  for (let i = 1; i <= 3; i++) {
    const r = s * 0.2 * i;
    ctx.beginPath();
    ctx.arc(nx, by, r, Math.PI * 1.25, Math.PI * 1.75);
    ctx.stroke();
  }
  ctx.beginPath();
  ctx.arc(nx, by, ctx.lineWidth * 0.9, 0, Math.PI * 2);
  ctx.fill();
  ctx.globalAlpha = 1;
  if (!online) {
    ctx.beginPath();
    ctx.moveTo(nx - s * 0.4, cy - s * 0.35);
    ctx.lineTo(nx + s * 0.4, cy + s * 0.35);
    ctx.stroke();
  }
}

// --- звук: динамик и волны по громкости, без звука — крестик
const sx = x0 + cell;
const v = isMuted ? 0 : volume || 0;
ctx.beginPath();
ctx.moveTo(sx - s * 0.42, cy - s * 0.13);
ctx.lineTo(sx - s * 0.24, cy - s * 0.13);
ctx.lineTo(sx - s * 0.04, cy - s * 0.32);
ctx.lineTo(sx - s * 0.04, cy + s * 0.32);
ctx.lineTo(sx - s * 0.24, cy + s * 0.13);
ctx.lineTo(sx - s * 0.42, cy + s * 0.13);
ctx.closePath();
ctx.fill();
if (isMuted || v === 0) {
  ctx.beginPath();
  ctx.moveTo(sx + s * 0.1, cy - s * 0.14);
  ctx.lineTo(sx + s * 0.38, cy + s * 0.14);
  ctx.moveTo(sx + s * 0.38, cy - s * 0.14);
  ctx.lineTo(sx + s * 0.1, cy + s * 0.14);
  ctx.stroke();
} else {
  const waves = v < 0.34 ? 1 : v < 0.67 ? 2 : 3;
  for (let i = 1; i <= waves; i++) {
    ctx.beginPath();
    ctx.arc(sx - s * 0.04, cy, s * 0.15 * i, -Math.PI * 0.3, Math.PI * 0.3);
    ctx.stroke();
  }
}

// --- батарея: заполнение по заряду
if (hasBattery) {
  const bx = x0 + cell * 2;
  const pct = batteries.reduce((a, b) => a + b.percentage, 0) / batteries.length;
  const bw = s * 0.82;
  const bh = s * 0.46;
  const left = bx - bw / 2 - s * 0.04;
  ctx.beginPath();
  ctx.roundRect(left, cy - bh / 2, bw, bh, s * 0.08);
  ctx.stroke();
  ctx.beginPath();
  ctx.roundRect(left + bw + ctx.lineWidth * 0.6, cy - bh * 0.22, s * 0.07, bh * 0.44, s * 0.03);
  ctx.fill();
  const pad = ctx.lineWidth * 1.4;
  const fw = Math.max(0, (bw - pad * 2) * Math.min(100, Math.max(0, pct)) / 100);
  if (pct <= 15) ctx.fillStyle = "#e5484d";
  ctx.beginPath();
  ctx.roundRect(left + pad, cy - bh / 2 + pad, fw, bh - pad * 2, s * 0.03);
  ctx.fill();
}
