// Подоконник: скрытый проигрыватель музыки и радио. Что играть, решает фон (src/background/podokonnik/music.rs):
// он шлёт команды событием, а сюда приходят только «играй / стоп / пауза / громкость».
import { invoke, SeelenCommand, SeelenEvent, subscribe, Widget } from "@seelen-ui/lib";
import type { PodokonnikPlayerCommand } from "@seelen-ui/lib/types";
import { convertFileSrc } from "@tauri-apps/api/core";

const audio = new Audio();
audio.preload = "auto";

let urls: string[] = [];
let ui = 0;
let stream = false;
let want = false;
let retry = 0;
let stallTimer = 0;

const report = (state: string) => invoke(SeelenCommand.PodokonnikPlayerReport, { state }).catch(() => {});

function src(u: string) {
  return /^https?:\/\//i.test(u) ? u : convertFileSrc(u);
}

function tryNext() {
  if (!want) return;
  if (ui >= urls.length) {
    // ни один адрес не ответил
    report("error");
    if (stream && retry++ < 4) {
      setTimeout(() => {
        ui = 0;
        tryNext();
      }, 15000);
    }
    return;
  }
  audio.src = src(urls[ui]!);
  audio.play().catch(() => {
    ui++;
    tryNext();
  });
}

audio.addEventListener("playing", () => {
  retry = 0;
  report("playing");
});
audio.addEventListener("error", () => {
  if (!want) return;
  if (stream) {
    ui++;
    tryNext();
  } else {
    report("error");
  }
});
audio.addEventListener("ended", () => {
  if (!want) return;
  if (stream) {
    audio.load();
    audio.play().catch(() => {
      ui++;
      tryNext();
    });
  } else {
    report("ended");
  }
});
// 6.1.4: где сейчас мелодия — для полосы перемотки в «Музыке» (раз в секунду, только своя мелодия)
let lastTime = 0;
audio.addEventListener("timeupdate", () => {
  if (stream || !want) return;
  const now = performance.now();
  if (now - lastTime < 1000) return;
  lastTime = now;
  report(`time:${audio.currentTime.toFixed(1)}:${Number.isFinite(audio.duration) ? audio.duration.toFixed(1) : 0}`);
});

audio.addEventListener("stalled", () => {
  if (!stream) return;
  clearTimeout(stallTimer);
  stallTimer = setTimeout(() => {
    if (want && !audio.paused && audio.readyState < 3) {
      audio.load();
      audio.play().catch(() => {});
    }
  }, 8000) as unknown as number;
});

function handle(cmd: PodokonnikPlayerCommand) {
  audio.volume = Math.max(0, Math.min(1, cmd.volume));
  switch (cmd.action) {
    case "play": {
      const same = want && urls.join("\n") === cmd.urls.join("\n");
      urls = cmd.urls;
      stream = cmd.stream;
      want = true;
      if (same && !audio.paused) return;
      if (same && audio.paused && audio.src) {
        audio.play().catch(() => tryNext());
        return;
      }
      ui = 0;
      retry = 0;
      tryNext();
      break;
    }
    case "pause":
      audio.pause();
      break;
    case "resume":
      if (want) audio.play().catch(() => {});
      break;
    case "volume":
      break;
    case "seek":
      // 6.1.4: перемотка своей мелодии (радио не перематывается)
      if (!stream && audio.src && Number.isFinite(cmd.position)) {
        audio.currentTime = Math.max(0, Math.min(cmd.position, audio.duration || cmd.position));
        lastTime = 0;
      }
      break;
    default:
      want = false;
      urls = [];
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
  }
}

await subscribe(SeelenEvent.PodokonnikPlayer, ({ payload }) => handle(payload));
// проигрыватель остаётся на экране, пока его не закроют
await Widget.self.init({ hideOnOutsideClick: false });
await Widget.self.ready({ show: false });
report("ready");
