import { HideMode, WegAttentionReveal, WindowAttention } from "@seelen-ui/lib/types";
import { virtualDesktops } from "./getters.svelte.ts";
import { settingsState } from "./settings.svelte.ts";
import { systemState } from "./system.svelte.ts";
import { focused, widgetStatuses, windowsState } from "./windows.svelte.ts";
import { isThisWebviewFocused, isTouchPrimary } from "libs/ui/svelte/utils";

const isSwitchingWorkspace = $derived(virtualDesktops.value.switching);

// Подоконник 6.0.9: Steam и некоторые другие программы «мигают» постоянно — док выезжал и прятался без конца
// («панель прыгает»). Теперь окно, которое просит внимания, показывает док один раз и не дольше 8 секунд;
// снова — только если оно перестало просить внимания хотя бы на минуту.
const ATTENTION_SHOW_MS = 8000;
const ATTENTION_FORGET_MS = 60000;
const attentionSince = new Map<string, number>();
const attentionLast = new Map<string, number>();
let attentionTick = $state(0);
setInterval(() => {
  if (attentionSince.size) attentionTick++;
}, 1000);

/** a window shown on this dock asks for attention and the user wants to see it */
const isRevealedByAttention = $derived.by(() => {
  attentionTick;
  const reveal = settingsState.value.revealOnAttention;
  if (reveal === WegAttentionReveal.Never) return false;

  const now = Date.now();
  let show = false;
  for (const w of windowsState.dockWindows) {
    const asking = reveal === WegAttentionReveal.WhileFlashing
      ? w.attention === WindowAttention.Flashing
      : w.attention === WindowAttention.Highlighted;
    if (!asking) continue;
    const id = String(w.id);
    attentionLast.set(id, now);
    if (!attentionSince.has(id)) attentionSince.set(id, now);
    if (now - attentionSince.get(id)! < ATTENTION_SHOW_MS) show = true;
  }
  for (const [id, last] of attentionLast) {
    if (now - last > ATTENTION_FORGET_MS) {
      attentionLast.delete(id);
      attentionSince.delete(id);
    }
  }
  return show;
});

// Подоконник 6.0.9: открыли «Пуск» (свой или Windows) — спрятанный док выезжает, как панель задач Windows
const START_EXES = ["SearchHost.exe", "StartMenuExperienceHost.exe"];
const isStartOpen = $derived(
  START_EXES.some((p) => (focused.value?.exe || "").endsWith(p)) ||
    widgetStatuses.value.some((w) => w.widgetId === "@seelen/apps-menu" && w.webviewWindowId === focused.value?.id),
);

let _hiddenByAutohide = $state(false);
let _isDraggingItem = $state(false);

export const dockShouldBeHidden = {
  get value() {
    return _hiddenByAutohide;
  },
};

export function setDockIsDraggingItem(isDragging: boolean): void {
  _isDraggingItem = isDragging;
}

export const dockIsDragging = {
  get value() {
    return _isDraggingItem;
  },
};

$effect.root(() => {
  let timeout: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    if (isSwitchingWorkspace) {
      if (timeout) {
        clearTimeout(timeout);
        timeout = null;
      }
      return;
    }

    const { delayToHide, delayToShow, hideMode, position } = settingsState;
    const isMouseOverEdge = systemState.mouseAtEdge === position;

    let hidden = false;
    let flush = false;

    switch (hideMode) {
      case HideMode.Never:
        hidden = false;
        flush = true;
        break;
      case HideMode.Always:
        hidden = !isTouchPrimary.value && !isThisWebviewFocused.value && !isMouseOverEdge;
        flush = isTouchPrimary.value;
        break;
      case HideMode.OnOverlap:
        hidden = !isTouchPrimary.value &&
          windowsState.isDockOverlapped &&
          !isThisWebviewFocused.value &&
          !isMouseOverEdge;
        flush = isTouchPrimary.value;
        break;
    }

    if (_isDraggingItem) {
      hidden = false;
      flush = true;
    }

    if (hidden && isRevealedByAttention) {
      hidden = false;
    }

    if (hidden && isStartOpen) {
      hidden = false;
      flush = true;
    }

    if (hidden) {
      timeout = setTimeout(() => {
        _hiddenByAutohide = true;
      }, delayToHide);
    } else {
      if (flush) {
        _hiddenByAutohide = false;
      } else {
        timeout = setTimeout(() => {
          _hiddenByAutohide = false;
        }, delayToShow);
      }
    }

    return () => {
      if (timeout) {
        clearTimeout(timeout);
        timeout = null;
      }
    };
  });
});
