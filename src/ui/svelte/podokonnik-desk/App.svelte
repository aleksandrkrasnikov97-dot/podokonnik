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

  const item = $derived(deskState.item);
  const vars = $derived(item ? themeVars(item) : "");

  // «Стекло» — настоящее размытие рабочего стола под плиткой (его делает Windows, как под «Пуском»)
  const glassRadius = $derived(
    item?.style === "glass" ? Math.round(Math.max(0, Math.min(40, item.radius ?? 22)) * (globalThis.devicePixelRatio || 1)) : null,
  );
  $effect(() => {
    if (!item) return;
    invoke(SeelenCommand.PodokonnikDeskGlass, { id: item.id, radius: glassRadius }).catch(console.error);
  });

  // двигать виджет можно за любое место, кроме кнопок и полей ввода
  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || item?.locked) return;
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
    style={vars}
    onpointerdown={onPointerDown}
    oncontextmenu={onContextMenu}
  >
    <div class="w-glow"></div>
    <div class="w-body">
      {#if item.kind === "calc"}
        <Calc />
      {:else if item.kind === "clock"}
        <Clock />
      {:else if item.kind === "note"}
        <Note />
      {:else}
        <Calendar />
      {/if}
    </div>
    {#if !item.locked}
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
    font-family: "Segoe UI Variable Display", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    -webkit-font-smoothing: antialiased;
    user-select: none;
  }

  .w {
    position: relative;
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    background: var(--w-bg);
    border: var(--w-border);
    border-radius: var(--w-radius);
    color: var(--w-fg);
    overflow: hidden;
    isolation: isolate;
    container-type: size;
    cursor: default;
  }

  .w-glow {
    position: absolute;
    inset: 0;
    background: var(--w-glow);
    pointer-events: none;
    z-index: -1;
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
