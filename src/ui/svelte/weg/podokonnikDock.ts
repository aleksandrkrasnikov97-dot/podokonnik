// Подоконник: док сообщает, где он виден на экране — на нём копится снег и ездит снегоуборщик,
// как раньше на панели задач Windows (Seelen её прячет).
import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";

export function reportDockRect(el: HTMLElement): () => void {
  const win = Widget.self.window;
  const id = win.label;
  let last = "";
  let timer: ReturnType<typeof setTimeout> | undefined;

  const send = async () => {
    let rect: number[] | null = null;
    const k = globalThis.devicePixelRatio || 1;
    // Подоконник 6.0.9: окно дока спрятано целиком (игра на весь экран и т.п.) — снегу не на чем лежать,
    // иначе он висел в воздухе там, где был док
    let visible = true;
    try {
      visible = await win.isVisible();
    } catch {
      visible = true;
    }
    if (visible && !el.classList.contains("hidden")) {
      try {
        const pos = await win.outerPosition();
        const r = el.getBoundingClientRect();
        if (r.width >= 4 && r.height >= 4) {
          rect = [
            Math.round(pos.x + r.left * k),
            Math.round(pos.y + r.top * k),
            Math.round(pos.x + r.right * k),
            Math.round(pos.y + r.bottom * k),
          ];
        }
      } catch {
        rect = null;
      }
    }
    const radius = (parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0) * k;
    const key = JSON.stringify([rect, Math.round(radius)]);
    if (key === last) return;
    last = key;
    invoke(SeelenCommand.PodokonnikDockRect, { id, rect, radius }).catch(() => {});
  };
  const soon = () => {
    clearTimeout(timer);
    timer = setTimeout(send, 150);
  };

  const ro = new ResizeObserver(soon);
  ro.observe(el);
  const mo = new MutationObserver(soon);
  mo.observe(el, { attributes: true, attributeFilter: ["class", "style", "data-size"] });
  el.addEventListener("transitionend", soon);
  // окно дока могли передвинуть (другой монитор, другая сторона)
  // раз в 3 с — даже без изменений: программа сама убирает доки, чьё окно спрятано, и должна узнать, что он снова виден
  const every = setInterval(() => {
    last = "";
    send();
  }, 3000);
  document.addEventListener("visibilitychange", soon);
  soon();

  return () => {
    ro.disconnect();
    mo.disconnect();
    el.removeEventListener("transitionend", soon);
    clearInterval(every);
    document.removeEventListener("visibilitychange", soon);
    clearTimeout(timer);
    invoke(SeelenCommand.PodokonnikDockRect, { id, rect: null, radius: 0 }).catch(() => {});
  };
}
