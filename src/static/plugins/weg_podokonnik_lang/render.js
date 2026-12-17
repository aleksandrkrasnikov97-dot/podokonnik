const ctx = canvas.getContext("2d");
if (!ctx) return;
const w = canvas.width;
const h = canvas.height;
ctx.clearRect(0, 0, w, h);
// РУС / ENG, как на панели задач Windows: две-три буквы кода языка
const code = activeLang && activeLang.code ? activeLang.code.split("-")[0].toUpperCase() : "";
const text = code === "RU" ? "РУС" : code === "EN" ? "ENG" : code.slice(0, 3);
ctx.fillStyle = themeTokens.foregroundColor;
ctx.textAlign = "center";
ctx.textBaseline = "middle";
let size = Math.min(w, h) * 0.36;
ctx.font = "600 " + size + "px 'Segoe UI Variable Text', 'Segoe UI', sans-serif";
while (size > 6 && ctx.measureText(text).width > w * 0.92) {
  size -= 1;
  ctx.font = "600 " + size + "px 'Segoe UI Variable Text', 'Segoe UI', sans-serif";
}
ctx.fillText(text, w / 2, h / 2);
