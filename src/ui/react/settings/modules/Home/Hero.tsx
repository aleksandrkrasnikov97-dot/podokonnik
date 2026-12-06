import { useEffect, useRef } from "react";

/** окно-превью сезона (как в 5.x): на небе падает снег, лепестки, пух или листья, на окне копится слой */
export function HeroCanvas({ season }: { season: number }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const cv = ref.current;
    if (!cv) return;
    const ctx = cv.getContext("2d")!;
    let raf = 0;
    let w = 0;
    let h = 0;
    const resize = () => {
      w = cv.width = cv.clientWidth * devicePixelRatio;
      h = cv.height = cv.clientHeight * devicePixelRatio;
    };
    resize();
    const colors = [
      ["#ffffff"],
      ["#ffb7c5", "#ffcfda", "#f8a0ba"],
      ["#fafaf5"],
      ["#d6481e", "#ec7a20", "#f2b228", "#a65c2a"],
    ][season] ?? ["#fff"];
    const n = season === 0 ? 90 : season === 2 ? 25 : 40;
    const parts = Array.from({ length: n }, () => ({
      x: Math.random() * w,
      y: Math.random() * h,
      z: Math.random(),
      ph: Math.random() * 6.28,
      c: colors[Math.floor(Math.random() * colors.length)]!,
    }));
    const s = devicePixelRatio;
    let last = performance.now();
    const tick = (now: number) => {
      // Подоконник 6.0.9: 30 кадров хватает, а на слабых ПК окно настроек не тормозит
      if (now - last < 32) {
        raf = requestAnimationFrame(tick);
        return;
      }
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      ctx.clearRect(0, 0, w, h);
      for (const p of parts) {
        const speed = season === 0 ? 20 + 40 * p.z : season === 2 ? 8 + 8 * p.z : 25 + 25 * p.z;
        p.ph += dt * (season === 2 ? 0.6 : 1.4);
        p.y += speed * s * dt;
        p.x += Math.cos(p.ph) * 12 * s * dt;
        if (p.y > h + 10) {
          p.y = -10;
          p.x = Math.random() * w;
        }
        ctx.fillStyle = p.c;
        ctx.globalAlpha = 0.5 + 0.5 * p.z;
        if (season === 0 || season === 2) {
          ctx.beginPath();
          ctx.arc(p.x, p.y, (0.8 + 2 * p.z) * s * (season === 2 ? 1.6 : 1), 0, 6.283);
          ctx.fill();
        } else {
          ctx.save();
          ctx.translate(p.x, p.y);
          ctx.rotate(p.ph);
          ctx.beginPath();
          ctx.ellipse(0, 0, (3 + 3 * p.z) * s, (1.5 + 1.5 * p.z) * s, 0, 0, 6.283);
          ctx.fill();
          ctx.restore();
        }
      }
      ctx.globalAlpha = 1;
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    window.addEventListener("resize", resize);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", resize);
    };
  }, [season]);

  return <canvas ref={ref} />;
}
