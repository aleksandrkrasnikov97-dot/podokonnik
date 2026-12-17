<script lang="ts">
  import { invoke, SeelenCommand, SeelenEvent, Settings, subscribe, Widget } from "@seelen-ui/lib";
  import { ZOrder, type FocusedApp, type MediaPlayer, type PhysicalMonitor, type PodokonnikMusicState } from "@seelen-ui/lib/types";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { barOffset, islandRect, mmss, pickNow, shouldShow } from "./island.ts";
  import { tr } from "./i18n.ts";

  // размеры окна (логические пиксели): свёрнутый — плашка, раскрытый — плеер; вокруг 4 px под тень
  const SMALL = { w: 236, h: 44 };
  const BIG = { w: 380, h: 140 };
  const GAP = 6;

  let sessions = $state<MediaPlayer[]>([]);
  let music = $state<PodokonnikMusicState | null>(null);
  let monitors = $state<PhysicalMonitor[]>([]);
  let focused = $state<FocusedApp | null>(null);
  let bar = $state(0);
  let now = $state(Date.now());
  let lastPlaying = $state(0);
  let hovered = $state(false);
  let open = $state(false);

  onMount(() => {
    invoke(SeelenCommand.GetMediaSessions).then((s) => (sessions = s ?? [])).catch(() => {});
    invoke(SeelenCommand.PodokonnikMusicGet).then((m) => (music = m)).catch(() => {});
    invoke(SeelenCommand.SystemGetMonitors).then((m) => (monitors = m ?? [])).catch(() => {});
    invoke(SeelenCommand.GetFocusedApp).then((f) => (focused = f)).catch(() => {});
    const readBar = (s: Settings) => (bar = barOffset(s.inner.byWidget["@seelen/fancy-toolbar"] as never));
    Settings.getAsync().then(readBar).catch(() => {});
    const offSettings = Settings.onChange(readBar);
    const subs = [
      subscribe(SeelenEvent.MediaSessions, (e) => (sessions = e.payload ?? [])),
      subscribe(SeelenEvent.PodokonnikMusicChanged, (e) => (music = e.payload)),
      subscribe(SeelenEvent.SystemMonitorsChanged, (e) => (monitors = e.payload ?? [])),
      subscribe(SeelenEvent.GlobalFocusChanged, (e) => (focused = e.payload)),
    ];
    return () => {
      subs.forEach((u) => u.then((f) => f()));
      Promise.resolve(offSettings).then((f) => typeof f === "function" && f());
    };
  });

  const np = $derived(pickNow(sessions, music, now, tr));
  const primary = $derived(monitors.find((m) => m.isPrimary) ?? monitors[0]);

  // игра или видео на весь экран на этом мониторе — остров не мешает
  const desktop = ["WorkerW", "Progman", "Shell_TrayWnd"];
  const fullscreen = $derived(
    !!focused?.isFullscreened && focused.monitor === primary?.id && !desktop.includes(focused.class),
  );

  $effect(() => {
    if (np?.playing) lastPlaying = Date.now();
  });

  const show = $derived(shouldShow(np, { now, lastPlaying, hovered, fullscreen }));

  // часы: позиция трека и «ещё немного после паузы» — раз в секунду, только пока остров виден
  $effect(() => {
    if (!show) return;
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  // окно: место и размер одним вызовом, чтобы не прыгало; спрятан — окно скрыто совсем (клики проходят)
  $effect(() => {
    const m = primary;
    if (!m) return;
    if (!show) {
      open = false;
      Widget.self.hide().catch(() => {});
      return;
    }
    const s = open ? BIG : SMALL;
    const rect = islandRect(m.rect, m.scaleFactor, bar + GAP, s.w, s.h);
    Widget.self.setPosition(rect).then(async () => {
      await Widget.self.show();
      await invoke(SeelenCommand.SetSelfZOrder, { zOrder: ZOrder.Top }).catch(() => {});
    }).catch(() => {});
  });

  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  function enter() {
    clearTimeout(closeTimer);
    hovered = true;
    open = true;
  }
  function leave() {
    clearTimeout(closeTimer);
    closeTimer = setTimeout(() => {
      hovered = false;
      open = false;
    }, 350);
  }

  function act(what: "prev" | "toggle" | "next") {
    if (!np) return;
    if (np.kind === "sys") {
      const cmd = what === "prev" ? SeelenCommand.MediaPrev : what === "next" ? SeelenCommand.MediaNext : SeelenCommand.MediaTogglePlayPause;
      invoke(cmd, { id: np.umid }).catch(() => {});
    } else {
      invoke(SeelenCommand.PodokonnikMusicAction, { action: what, index: -1 }).catch(() => {});
    }
  }

  function seek(e: MouseEvent) {
    if (!np || np.kind !== "sys" || np.end <= 0) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const f = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
    invoke(SeelenCommand.MediaSeek, { id: np.umid, position: Math.round(f * np.end * 1e6) }).catch(() => {});
  }

  const cover = $derived(np?.thumb ? convertFileSrc(np.thumb) : "");
</script>

{#if np}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="island" class:open data-playing={np.playing} onmouseenter={enter} onmouseleave={leave}>
    <div class="art">
      {#if cover}
        <img src={cover} alt="" draggable="false" />
      {:else}
        <svg viewBox="0 0 24 24"><path d="M9 18V6l11-2v12" /><circle cx="6" cy="18" r="3" /><circle cx="17" cy="16" r="3" /></svg>
      {/if}
    </div>
    <div class="text">
      <div class="title">{np.title}</div>
      {#if open}<div class="sub">{np.sub}</div>{/if}
    </div>
    {#if !open}
      <div class="eq" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
    {:else}
      {#if np.end > 0}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="time">
          <span>{mmss(np.pos)}</span>
          <div class="bar" onclick={seek}><div class="fill" style="width: {(np.pos / np.end) * 100}%"></div></div>
          <span>−{mmss(np.end - np.pos)}</span>
        </div>
      {/if}
      <div class="controls">
        <button aria-label={tr.prev} title={tr.prev} onclick={() => act("prev")}>
          <svg viewBox="0 0 24 24"><path d="M6 5h2v14H6zM20 5v14L9 12z" /></svg>
        </button>
        <button class="main" aria-label={np.playing ? tr.pause : tr.play} title={np.playing ? tr.pause : tr.play} onclick={() => act("toggle")}>
          {#if np.playing}
            <svg viewBox="0 0 24 24"><path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z" /></svg>
          {:else}
            <svg viewBox="0 0 24 24"><path d="M8 5v14l11-7z" /></svg>
          {/if}
        </button>
        <button aria-label={tr.next} title={tr.next} onclick={() => act("next")}>
          <svg viewBox="0 0 24 24"><path d="M16 5h2v14h-2zM4 5v14l11-7z" /></svg>
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  :global(html),
  :global(body),
  :global(#root) {
    width: 100%;
    height: 100%;
    background: transparent;
    overflow: hidden;
  }

  :global(#root) {
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 2px 4px 6px;
  }

  /* как Dynamic Island: чёрная капля, белый текст; акцент — цвет Windows */
  .island {
    --accent: var(--system-accent-light-color, #7db3ff);
    width: 100%;
    height: 36px;
    display: grid;
    grid-template-columns: 26px 1fr auto;
    align-items: center;
    gap: 10px;
    padding: 0 12px 0 5px;
    border-radius: 999px;
    background: #000;
    color: #fff;
    font-family: "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    box-shadow: 0 4px 14px rgb(0 0 0 / 0.35);
    user-select: none;
    cursor: default;
  }

  .island.open {
    height: 132px;
    border-radius: 30px;
    grid-template-columns: 64px 1fr;
    grid-template-rows: 64px auto auto;
    align-items: center;
    gap: 6px 14px;
    padding: 14px 18px 10px;
  }

  .art {
    width: 26px;
    height: 26px;
    border-radius: 999px;
    overflow: hidden;
    background: #1c1c1e;
    display: grid;
    place-items: center;
  }

  .open .art {
    width: 64px;
    height: 64px;
    border-radius: 14px;
  }

  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .art svg {
    width: 58%;
    height: 58%;
    fill: none;
    stroke: #8e8e93;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .text {
    min-width: 0;
  }

  .title,
  .sub {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .title {
    font-size: 13px;
    font-weight: 600;
  }

  .open .title {
    font-size: 16px;
    font-weight: 700;
  }

  .sub {
    margin-top: 2px;
    font-size: 13px;
    font-weight: 500;
    color: #a1a1a6;
  }

  /* эквалайзер: 6 кадров в секунду, а не 60 — заметно, но почти не грузит видеокарту */
  .eq {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 14px;
  }

  .eq i {
    width: 3px;
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    transform-origin: bottom;
    transform: scaleY(0.3);
  }

  [data-playing="true"] .eq i {
    animation: eq 1.2s steps(7) infinite;
  }

  .eq i:nth-child(2) {
    animation-delay: -0.4s !important;
  }

  .eq i:nth-child(3) {
    animation-delay: -0.8s !important;
  }

  .eq i:nth-child(4) {
    animation-delay: -0.2s !important;
  }

  @keyframes eq {
    0%,
    100% {
      transform: scaleY(0.3);
    }
    30% {
      transform: scaleY(1);
    }
    60% {
      transform: scaleY(0.5);
    }
    80% {
      transform: scaleY(0.85);
    }
  }

  .time {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 11px;
    font-weight: 600;
    color: #a1a1a6;
    font-variant-numeric: tabular-nums;
  }

  .bar {
    flex: 1;
    height: 5px;
    border-radius: 99px;
    background: #3a3a3c;
    cursor: pointer;
    overflow: hidden;
  }

  .fill {
    height: 100%;
    background: #fff;
    border-radius: inherit;
  }

  .controls {
    grid-column: 1 / -1;
    display: flex;
    justify-content: center;
    gap: 26px;
  }

  .controls button {
    width: 30px;
    height: 26px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    background: transparent;
    color: #fff;
    cursor: pointer;
    border-radius: 8px;
  }

  .controls button:hover {
    background: #2c2c2e;
  }

  .controls svg {
    width: 20px;
    height: 20px;
    fill: currentColor;
  }

  .controls .main svg {
    width: 24px;
    height: 24px;
  }
</style>
