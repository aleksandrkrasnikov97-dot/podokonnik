<script lang="ts">
  import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
  import { deskState } from "./state.svelte.ts";
  import { themeVars } from "./theme.ts";
  import { openMenu } from "./menu.ts";
  import { tr } from "./i18n.ts";
  import Calc from "./kinds/Calc.svelte";
  import Clock from "./kinds/Clock.svelte";
  import Note from "./kinds/Note.svelte";
  import Calendar from "./kinds/Calendar.svelte";
  import Player from "./kinds/Player.svelte";
  import Folder from "./kinds/Folder.svelte";
  import Weather from "./kinds/Weather.svelte";
  import System from "./kinds/System.svelte";
  import Net from "./kinds/Net.svelte";

  const item = $derived(deskState.item);
  let blurOk = $state(true);
  invoke(SeelenCommand.PodokonnikBlurOk)
    .then((ok) => (blurOk = ok))
    .catch(() => {});
  const vars = $derived(item ? themeVars(item, blurOk) : "");

  // «Стекло» — настоящее размытие рабочего стола под плиткой (его делает Windows, как под «Пуском»)
  const glassRadius = $derived(
    item?.style === "glass" && item.blur !== false && blurOk && !(item.kind === "folder" && item.size === "s")
      ? Math.round(Math.max(0, Math.min(40, item.radius ?? 22)) * (globalThis.devicePixelRatio || 1))
      : null,
  );
  $effect(() => {
    if (!item) return;
    invoke(SeelenCommand.PodokonnikDeskGlass, { id: item.id, radius: glassRadius }).catch(console.error);
  });

  // двигать виджет можно за любое место, кроме кнопок и полей ввода
  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || item?.locked || deskState.folderOpen) return;
    const t = e.target as HTMLElement;
    if (t.closest("button, input, textarea, [data-nodrag]")) return;
    e.preventDefault();
    Widget.self.window.startDragging().catch(console.error);
  }

  function onContextMenu(e: MouseEvent) {
    e.preventDefault();
    openMenu();
  }

  function resize(e: PointerEvent) {
    if (e.button !== 0 || item?.locked) return;
    e.preventDefault();
    e.stopPropagation();
    Widget.self.window.startResizeDragging("SouthEast").catch(console.error);
  }
</script>

{#if item}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="w"
    class:locked={item.locked}
    data-style={item.style}
    data-kind={item.kind}
    data-size={item.size || undefined}
    data-open={deskState.folderOpen || undefined}
    data-weight={item.weight || undefined}
    style={vars}
    onpointerdown={onPointerDown}
    oncontextmenu={onContextMenu}
  >
    <!-- слои плитки: фон, свечение, (обложка у плеера), отблеск, край -->
    <div class="w-layer w-bg"></div>
    <div class="w-layer w-glow"></div>
    {#if item.kind === "player"}
      <div class="w-layer w-cover" id="w-cover"></div>
    {/if}
    <div class="w-layer w-sheen"></div>
    <div class="w-layer w-edge"></div>

    <div class="w-body">
      {#if item.kind === "calc"}
        <Calc />
      {:else if item.kind === "clock"}
        <Clock />
      {:else if item.kind === "note"}
        <Note />
      {:else if item.kind === "player"}
        <Player />
      {:else if item.kind === "folder"}
        <Folder />
      {:else if item.kind === "weather"}
        <Weather />
      {:else if item.kind === "system"}
        <System />
      {:else if item.kind === "net"}
        <Net />
      {:else}
        <Calendar />
      {/if}
    </div>
    {#if !item.locked && !deskState.folderOpen && !(item.kind === "folder" && item.size === "s")}
      <button class="w-resize" onpointerdown={resize} title={tr("resize")} aria-label={tr("resize")}>
        <svg viewBox="0 0 10 10"><path d="M9 3.5 3.5 9M9 7 7 9" /></svg>
      </button>
    {/if}
  </div>
{/if}

<style>
  :global(html),
  :global(body),
  :global(#root) {
    width: 100%;
    height: 100%;
    margin: 0;
    background: transparent;
    overflow: hidden;
  }

  :global(body) {
    -webkit-font-smoothing: antialiased;
    user-select: none;
  }

  .w {
    position: relative;
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    border-radius: var(--w-radius);
    box-shadow: var(--w-inset);
    color: var(--w-fg);
    font-family: var(--w-font);
    text-shadow: var(--w-tshadow);
    opacity: var(--w-op);
    overflow: hidden;
    isolation: isolate;
    container-type: size;
    cursor: default;
  }

  /* 6.1.4: маленькая папка — как значок на рабочем столе: стеклянный квадрат, подпись под ним */
  .w[data-kind="folder"][data-size="s"]:not([data-open]) {
    border-radius: 0;
    box-shadow: none;
    overflow: visible;
  }

  .w[data-kind="folder"][data-size="s"]:not([data-open]) .w-layer {
    /* квадрат 72×72 в окне 96×120; в долях ширины — чтобы масштаб виджета увеличивал всё вместе */
    inset: 4.17cqw 12.5cqw auto 12.5cqw;
    aspect-ratio: 1;
    height: auto;
    border-radius: 24%;
    box-shadow: var(--w-inset);
  }

  .w[data-kind="folder"][data-size="s"]:not([data-open]) .w-body {
    inset: 0;
  }

  .w-layer {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    pointer-events: none;
    z-index: -1;
  }

  .w-bg {
    background: var(--w-bg);
    opacity: var(--w-bg-op);
  }

  .w-glow {
    background: var(--w-glow);
    opacity: var(--w-glow-op);
  }

  .w-sheen {
    background: var(--w-sheen);
  }

  /* светящийся край толщиной в 1 px: градиент виден только в рамке */
  .w-edge {
    padding: 1px;
    background: var(--w-edge);
    opacity: var(--w-edge-op);
    -webkit-mask:
      linear-gradient(#000 0 0) content-box,
      linear-gradient(#000 0 0);
    mask:
      linear-gradient(#000 0 0) content-box,
      linear-gradient(#000 0 0);
    -webkit-mask-composite: xor;
    mask-composite: exclude;
  }

  .w-cover {
    background-size: cover;
    background-position: center;
    filter: blur(28px) saturate(1.5);
    transform: scale(1.3);
    opacity: 0.55;
  }

  /* толщина шрифта: тонкий — крупные цифры совсем лёгкие, жирный — всё плотнее */
  .w[data-weight="light"] .w-body :global(*) {
    font-weight: 400 !important;
  }

  .w[data-weight="light"] .w-body :global(:is(.time, .value, .date-day)) {
    font-weight: 300 !important;
  }

  .w[data-weight="bold"] .w-body :global(*) {
    font-weight: 800 !important;
  }

  .w-body {
    position: absolute;
    /* поля — как у виджетов macOS: около 9% короткой стороны */
    inset: clamp(10px, 9cqmin, 22px);
    display: flex;
    flex-direction: column;
  }

  .w-resize {
    position: absolute;
    right: 2px;
    bottom: 2px;
    width: 18px;
    height: 18px;
    padding: 3px;
    border: none;
    background: transparent;
    color: var(--w-fg3);
    cursor: nwse-resize;
    opacity: 0;
    transition: opacity 0.2s;
  }

  .w-resize svg {
    width: 100%;
    height: 100%;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }

  .w:hover .w-resize {
    opacity: 1;
  }
</style>
