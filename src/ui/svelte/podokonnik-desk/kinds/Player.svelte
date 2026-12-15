<script lang="ts">
  // Плеер: то, что играет в Windows (Spotify, Яндекс Музыка, браузер…), а если там тихо — музыка Подоконника.
  import { onMount } from "svelte";
  import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
  import type { MediaPlayer, PodokonnikMusicState } from "@seelen-ui/lib/types";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { deskState } from "../state.svelte.ts";
  import { tr } from "../i18n.ts";

  let sessions = $state<MediaPlayer[]>([]);
  let music = $state<PodokonnikMusicState | null>(null);
  let now = $state(Date.now());

  onMount(() => {
    invoke(SeelenCommand.GetMediaSessions)
      .then((s) => (sessions = s))
      .catch(console.error);
    invoke(SeelenCommand.PodokonnikMusicGet)
      .then((m) => (music = m))
      .catch(console.error);
    const un1 = subscribe(SeelenEvent.MediaSessions, (e) => (sessions = e.payload));
    const un2 = subscribe(SeelenEvent.PodokonnikMusicChanged, (e) => (music = e.payload));
    return () => {
      un1.then((f) => f());
      un2.then((f) => f());
    };
  });

  const ownOn = $derived(!!music && (music.settings.on || music.settings.radioOn) && !!music.title);
  // сначала то, что играет в системе; потом Подоконник; потом последняя пауза в системе
  const sys = $derived(
    sessions.find((s) => s.playing) ?? (ownOn ? undefined : (sessions.find((s) => s.default) ?? sessions[0])),
  );

  const view = $derived.by(() => {
    if (sys) {
      const tl = sys.timeline;
      const end = tl.end / 1e6;
      let pos = tl.position / 1e6;
      if (sys.playing && tl.lastUpdatedTime > 0) pos += Math.max(0, now - tl.lastUpdatedTime);
      return {
        kind: "sys" as const,
        title: sys.title || tr("pl_unknown"),
        sub: sys.author || sys.owner.name,
        app: sys.owner.name,
        cover: sys.thumbnail ? convertFileSrc(sys.thumbnail) : "",
        playing: sys.playing,
        progress: end > 0 ? Math.min(1, pos / end) : -1,
        pos,
        end,
      };
    }
    if (music) {
      const radio = music.settings.radioOn;
      return {
        kind: "own" as const,
        title: music.title || tr("pl_idle"),
        sub: radio ? tr("pl_radio") : tr("pl_podokonnik"),
        app: tr("pl_podokonnik"),
        cover: "",
        playing: ownOn && (music.status === "playing" || music.status === "radio"),
        progress: -1,
        pos: 0,
        end: 0,
      };
    }
    return null;
  });

  // 6.1.4: полоса прогресса двигается, только пока играет (раз в секунду; на слабом компьютере — раз в 2)
  $effect(() => {
    if (!view?.playing || view.progress < 0) return;
    const t = setInterval(() => (now = Date.now()), deskState.lowEnd ? 2000 : 1000);
    return () => clearInterval(t);
  });

  // обложка у плеера — размытым фоном под плиткой
  $effect(() => {
    const el = document.getElementById("w-cover");
    if (!el) return;
    const on = deskState.item?.coverBg !== false && !!view?.cover;
    el.style.backgroundImage = on ? `url("${view!.cover}")` : "";
  });

  function act(what: "prev" | "toggle" | "next") {
    if (!view) return;
    if (view.kind === "sys" && sys) {
      const cmd =
        what === "prev"
          ? SeelenCommand.MediaPrev
          : what === "next"
            ? SeelenCommand.MediaNext
            : SeelenCommand.MediaTogglePlayPause;
      invoke(cmd, { id: sys.umid }).catch(console.error);
    } else {
      invoke(SeelenCommand.PodokonnikMusicAction, { action: what, index: -1 }).catch(console.error);
    }
  }

  function seek(e: MouseEvent) {
    if (!sys || !view || view.end <= 0) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const f = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
    invoke(SeelenCommand.MediaSeek, { id: sys.umid, position: Math.round(f * sys.timeline.end) }).catch(
      console.error,
    );
  }

  function mmss(ms: number) {
    const s = Math.max(0, Math.round(ms / 1000));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
</script>

{#if view}
  <div class="pl">
    <div class="art" class:empty={!view.cover}>
      {#if view.cover}
        <img src={view.cover} alt="" draggable="false" />
      {:else}
        <svg viewBox="0 0 24 24"><path d="M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zm11-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0z" /></svg>
      {/if}
    </div>
    <div class="info">
      <div class="app">{view.app}</div>
      <div class="title">{view.title}</div>
      {#if view.sub && view.sub !== view.app}<div class="sub">{view.sub}</div>{/if}
    </div>
    {#if view.progress >= 0}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="bar" data-nodrag onclick={seek}>
        <div class="bar-fill" style:width="{view.progress * 100}%"></div>
      </div>
      <div class="times"><span>{mmss(view.pos)}</span><span>{mmss(view.end)}</span></div>
    {/if}
    <div class="ctl">
      <button onclick={() => act("prev")} aria-label="prev">
        <svg viewBox="0 0 24 24"><path d="M6 5v14M19 6l-9 6 9 6z" /></svg>
      </button>
      <button class="main" onclick={() => act("toggle")} aria-label="play">
        {#if view.playing}
          <svg viewBox="0 0 24 24"><path class="fill" d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z" /></svg>
        {:else}
          <svg viewBox="0 0 24 24"><path class="fill" d="M8 5.5v13a1 1 0 0 0 1.5.86l10.5-6.5a1 1 0 0 0 0-1.72L9.5 4.64A1 1 0 0 0 8 5.5z" /></svg>
        {/if}
      </button>
      <button onclick={() => act("next")} aria-label="next">
        <svg viewBox="0 0 24 24"><path d="M18 5v14M5 6l9 6-9 6z" /></svg>
      </button>
    </div>
  </div>
{/if}

<style>
  /* раскладка зависит от формы плитки: квадрат — обложка сверху, широкая — обложка слева */
  .pl {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: auto 1fr;
    grid-template-rows: 1fr auto auto auto;
    grid-template-areas:
      "art art"
      "info info"
      "bar bar"
      "ctl ctl";
    column-gap: 0.8em;
    font-size: calc((clamp(11px, min(8cqh, 7.4cqw), 20px)) * var(--w-ts, 1));
  }

  .art {
    grid-area: art;
    min-height: 0;
    aspect-ratio: 1;
    height: 100%;
    max-height: 100%;
    border-radius: calc(var(--w-radius) * 0.55);
    overflow: hidden;
    background: var(--w-key);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.28);
    display: flex;
    align-items: center;
    justify-content: center;
    justify-self: start;
  }

  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .art svg {
    width: 45%;
    height: 45%;
    fill: none;
    stroke: var(--w-fg2);
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .info {
    grid-area: info;
    min-width: 0;
    margin-top: 0.45em;
  }

  .app {
    font-size: 0.72em;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--w-solid);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .title {
    font-weight: 700;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sub {
    font-size: 0.86em;
    font-weight: 600;
    color: var(--w-fg2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .bar {
    grid-area: bar;
    margin-top: 0.55em;
    height: 0.3em;
    min-height: 4px;
    border-radius: 99px;
    background: var(--w-key-hover);
    overflow: hidden;
    cursor: pointer;
  }

  .bar-fill {
    height: 100%;
    border-radius: inherit;
    background: var(--w-fg);
  }

  .times {
    display: none;
  }

  .ctl {
    grid-area: ctl;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.6em;
    margin-top: 0.35em;
  }

  .ctl button {
    width: 2.1em;
    height: 2.1em;
    padding: 0.45em;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--w-fg);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition:
      background 0.12s,
      transform 0.08s;
  }

  .ctl button:hover {
    background: var(--w-key);
  }

  .ctl button:active {
    transform: scale(0.92);
  }

  .ctl button.main {
    width: 2.5em;
    height: 2.5em;
    background: var(--w-key);
  }

  .ctl svg {
    width: 100%;
    height: 100%;
    fill: currentColor;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }

  .ctl svg path.fill {
    stroke: none;
  }

  /* маленький квадрат: обложка поменьше, без полосы */
  @container (max-height: 200px) and (max-aspect-ratio: 3/2) {
    .pl {
      grid-template-rows: 1fr auto auto;
      grid-template-areas:
        "art art"
        "info info"
        "ctl ctl";
    }

    .bar {
      display: none;
    }

    .ctl {
      justify-content: space-between;
    }
  }

  /* широкая плитка: обложка слева на всю высоту, справа текст, полоса и кнопки */
  @container (min-aspect-ratio: 3/2) {
    .pl {
      grid-template-columns: auto 1fr;
      grid-template-rows: auto auto 1fr auto;
      grid-template-areas:
        "art info"
        "art bar"
        "art ."
        "art ctl";
      font-size: calc((clamp(11px, min(10cqh, 4.2cqw), 22px)) * var(--w-ts, 1));
    }

    .info {
      margin-top: 0.1em;
    }

    .art {
      height: auto;
      width: auto;
      align-self: stretch;
    }

    .ctl {
      justify-content: flex-start;
      margin-left: -0.45em;
    }
  }

  /* большая: под полосой показать время */
  @container (min-height: 300px) {
    .times {
      display: flex;
      justify-content: space-between;
      grid-area: auto;
      font-size: 0.7em;
      font-weight: 600;
      color: var(--w-fg3);
      margin-top: 0.3em;
    }

    .pl {
      grid-template-rows: 1fr auto auto auto auto;
      grid-template-areas:
        "art art"
        "info info"
        "bar bar"
        "times times"
        "ctl ctl";
    }

    .times {
      grid-area: times;
    }

    .art {
      justify-self: center;
    }

    .info {
      text-align: center;
      margin-top: 0.7em;
    }
  }
</style>
