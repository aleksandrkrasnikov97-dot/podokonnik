const ctx = canvas.getContext("2d");
if (!ctx) return;
const w = canvas.width;
const h = canvas.height;
const s = Math.min(w, h) * 0.62;
ctx.clearRect(0, 0, w, h);
ctx.strokeStyle = themeTokens.foregroundColor;
ctx.fillStyle = themeTokens.foregroundColor;
ctx.lineWidth = Math.max(1, s * 0.09);
ctx.lineCap = "round";
ctx.lineJoin = "round";
const cx = w / 2;
const cy = h / 2;
// колокольчик; «не беспокоить» — колокольчик полупрозрачный и перечёркнут
ctx.globalAlpha = dndActive ? 0.5 : 1;
ctx.beginPath();
ctx.moveTo(cx - s * 0.36, cy + s * 0.22);
ctx.quadraticCurveTo(cx - s * 0.26, cy + s * 0.1, cx - s * 0.26, cy - s * 0.06);
ctx.quadraticCurveTo(cx - s * 0.26, cy - s * 0.38, cx, cy - s * 0.4);
ctx.quadraticCurveTo(cx + s * 0.26, cy - s * 0.38, cx + s * 0.26, cy - s * 0.06);
ctx.quadraticCurveTo(cx + s * 0.26, cy + s * 0.1, cx + s * 0.36, cy + s * 0.22);
ctx.closePath();
ctx.stroke();
ctx.beginPath();
ctx.arc(cx, cy + s * 0.32, s * 0.09, 0, Math.PI);
ctx.stroke();
ctx.globalAlpha = 1;
if (dndActive) {
  ctx.beginPath();
  ctx.moveTo(cx - s * 0.45, cy - s * 0.45);
  ctx.lineTo(cx + s * 0.45, cy + s * 0.45);
  ctx.stroke();
}
