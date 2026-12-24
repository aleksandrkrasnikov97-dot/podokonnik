<script lang="ts">
  // Подоконник: веб-обои (папка с index.html — каталог Подоконника, обои Wallpaper Engine «web» и сцены)
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import { SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
  import type { AudioWaveform, MediaPlayer } from "@seelen-ui/lib/types";
  import { monitors } from "libs/ui/svelte/runes/monitors.svelte.ts";
  import type { DefinedWallProps } from "../types";

  let { definition, onLoad, paused, hidden, muted, mouseFollow }: DefinedWallProps = $props();
  let frame = $state<HTMLIFrameElement>();
  let loaded = $state(false);
  // Подоконник 6.1.4: звук и музыку шлём только тем обоям, которые их попросили
  let wantAudio = $state(false);
  let wantMedia = $state(false);

  function post(msg: Record<string, unknown>) {
    frame?.contentWindow?.postMessage(msg, "*");
  }

  /** глобальные координаты экрана → доли ширины и высоты этих обоев */
  function toFraction(px: number, py: number): [number, number] | null {
    if (!frame) return null;
    const r = frame.getBoundingClientRect();
    if (!r.width || !r.height) return null;
    const d = monitors.desktopRect;
    return [(px - d.left - r.left) / r.width, (py - d.top - r.top) / r.height];
  }

  // просьбы страницы обоев (обои Wallpaper Engine и сцены)
  $effect(() => {
    const onMessage = (e: MessageEvent) => {
      if (!frame || e.source !== frame.contentWindow) return;
      const cmd = (e.data as { cmd?: string } | null)?.cmd;
      if (cmd === "want-audio") wantAudio = true;
      else if (cmd === "want-media") wantMedia = true;
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  });

  // курсор — сценам для параллакса (как в 5.x) и страницам Wallpaper Engine
  $effect(() => {
    if (!frame) return;
    let last = 0;
    const un = subscribe(SeelenEvent.GlobalMouseMove, ({ payload }) => {
      const now = performance.now();
      if (now - last < 33) return;
      last = now;
      const f = toFraction(payload[0], payload[1]);
      if (f) post({ cmd: "mouse", x: f[0], y: f[1] });
    });
    return () => {
      un.then((f) => f());
    };
  });

  // клик по рабочему столу над этими обоями — кнопки и игрушки на обоях Wallpaper Engine
  $effect(() => {
    if (!frame) return;
    const un = subscribe(SeelenEvent.PodokonnikDesktopClick, ({ payload }) => {
      const f = toFraction(payload[0], payload[1]);
      if (!f || f[0] < 0 || f[0] > 1 || f[1] < 0 || f[1] > 1) return;
      post({ cmd: "click", x: f[0], y: f[1], down: payload[2] === 1 });
    });
    return () => {
      un.then((f) => f());
    };
  });

  // пауза (обои закрыты окнами, игра) и звук — сценам и страницам Wallpaper Engine
  $effect(() => {
    if (!loaded) return;
    post(paused ? { cmd: "pause", hidden: !!hidden } : { cmd: "play" });
  });
  $effect(() => {
    if (!loaded || muted === undefined) return;
    post({ cmd: "mute", value: muted });
  });
  // 6.1.4: насколько сильно сцены и обои из Студии следят за мышью
  $effect(() => {
    if (!loaded) return;
    post({ cmd: "mouse-follow", value: mouseFollow ?? 1 });
  });

  /** спектр (128 полос в dBFS, от низких к высоким) → 64 полосы левого и 64 правого канала, 0…1 */
  function toWeSpectrum(db: number[]): number[] {
    const out = new Array<number>(128);
    for (let i = 0; i < 64; i++) {
      const a = Math.max(db[i * 2] ?? -120, db[i * 2 + 1] ?? -120);
      const v = Math.min(1.2, Math.max(0, (a + 70) / 45));
      out[i] = v;
      out[64 + i] = v;
    }
    return out;
  }

  $effect(() => {
    if (!frame || !loaded || !wantAudio || paused) return;
    // запрос сам запускает захват звука в программе
    invoke(SeelenCommand.GetMediaWaveform).catch(() => {});
    const un = subscribe(SeelenEvent.MediaWaveform, ({ payload }) => {
      const w = payload as AudioWaveform;
      if (w?.frequencies?.length) post({ cmd: "audio", a: toWeSpectrum(w.frequencies) });
    });
    return () => {
      un.then((f) => f());
      post({ cmd: "audio", a: new Array(128).fill(0) });
    };
  });

  function sendMedia(players: MediaPlayer[]) {
    const p = players.find((x) => x.default) ?? players.find((x) => x.playing) ?? players[0];
    if (!p) {
      post({ cmd: "media", title: "" });
      return;
    }
    const t = p.timeline;
    post({
      cmd: "media",
      title: p.title,
      artist: p.author,
      thumbnail: p.thumbnail ? convertFileSrc(p.thumbnail) : "",
      playing: p.playing,
      position: t ? Number(t.position) / 1e9 : 0,
      duration: t ? Number(t.end - t.start) / 1e9 : 0,
    });
  }

  $effect(() => {
    if (!frame || !loaded || !wantMedia) return;
    invoke<MediaPlayer[]>(SeelenCommand.GetMediaSessions).then(sendMedia).catch(() => {});
    const un = subscribe(SeelenEvent.MediaSessions, ({ payload }) => sendMedia(payload as MediaPlayer[]));
    return () => {
      un.then((f) => f());
    };
  });

  function handleLoad() {
    loaded = true;
    onLoad?.();
  }

  // по сегментам, а не целиком: иначе относительные ссылки внутри страницы (script.js, img/…) не найдутся
  const src = $derived.by(() => {
    const full = definition.metadata.path + "/" + (definition.filename ?? "index.html");
    return convertFileSrc("") + full.split(/[\\/]+/).map(encodeURIComponent).join("/");
  });
</script>

<iframe
  bind:this={frame}
  id={definition.id}
  class="wallpaper"
  title=""
  {src}
  onload={handleLoad}
  sandbox="allow-scripts allow-same-origin"
></iframe>

<style>
  .wallpaper {
    position: relative;
    width: 100%;
    height: 100%;
    border: 0;
    pointer-events: none;
  }
</style>
