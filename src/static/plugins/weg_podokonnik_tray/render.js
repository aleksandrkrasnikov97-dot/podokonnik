const ctx = canvas.getContext("2d");
if (!ctx) return;
const w = canvas.width;
const h = canvas.height;
const s = Math.min(w, h);
ctx.clearRect(0, 0, w, h);
ctx.strokeStyle = themeTokens.foregroundColor;
ctx.lineWidth = s * 0.08;
ctx.lineCap = "round";
ctx.lineJoin = "round";
// стрелка «^», как у скрытых значков на панели задач Windows
const cx = w / 2;
const cy = h / 2 + s * 0.06;
const a = s * 0.2;
ctx.beginPath();
ctx.moveTo(cx - a, cy + a * 0.5);
ctx.lineTo(cx, cy - a * 0.5);
ctx.lineTo(cx + a, cy + a * 0.5);
ctx.stroke();
