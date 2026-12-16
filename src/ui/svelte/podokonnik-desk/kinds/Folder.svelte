<script lang="ts">
  // Подоконник 6.1.4: папка на рабочем столе — как на телефоне. Закрытая показывает значки программ
  // мини-сеткой; щелчок раскрывает её: все программы крупно, «+» добавляет, «Изменить» — убрать и
  // переставить. Программы запускаются щелчком. Список хранится в виджете (desk.json → apps).
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import type { StartMenuItem } from "@seelen-ui/lib/types";
  import { FileIcon } from "libs/ui/svelte/components/Icon";
  import { deskState, type DeskApp } from "../state.svelte.ts";
  import { tr } from "../i18n.ts";

  const item = $derived(deskState.item);
  const apps = $derived(item?.apps ?? []);
  const title = $derived(item?.title || tr("folder"));
  const size = $derived(item?.size || "s");

  type View = "closed" | "open" | "pick";
  let view = $state<View>("closed");
  let editing = $state(false);
  let query = $state("");
  let all = $state<StartMenuItem[] | null>(null);
  let dragFrom = $state<number | null>(null);

  // сколько значков видно в закрытой папке: маленькая — сетка 3×3 (как на телефоне),
  // средняя и большая — сразу кнопки программ
  const previewCount = $derived(size === "s" ? 9 : size === "m" ? 8 : 16);
  const directLaunch = $derived(size !== "s");
  const shown = $derived(apps.slice(0, apps.length > previewCount && directLaunch ? previewCount - 1 : previewCount));
  const hidden = $derived(apps.length - shown.length);

  // размер раскрытой папки: 4 колонки, строк — сколько нужно (дальше прокрутка)
  const COLS = 4;
  const TILE_W = 86;
  const TILE_H = 96;
  function openSize(v: View): [number, number] {
    if (v === "pick") return [COLS * TILE_W + 40, 470];
    const rows = Math.max(1, Math.min(4, Math.ceil((apps.length + 1) / COLS)));
    return [COLS * TILE_W + 40, 64 + rows * TILE_H + 28];
  }

  async function show(v: View) {
    view = v;
    const [w, h] = openSize(v);
    await deskState.expand(w, h);
    if (v === "pick") {
      if (!all) {
        all = await invoke(SeelenCommand.GetStartMenuItems).catch(() => []);
      }
      requestAnimationFrame(() => document.getElementById("fd-search")?.focus());
    }
  }

  async function close() {
    if (view === "closed") return;
    view = "closed";
    editing = false;
    query = "";
    await deskState.collapse();
  }

  // как на телефоне: ушли из папки — она закрылась
  $effect(() => {
    const onBlur = () => close().catch(console.error);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (view === "pick") show("open").catch(console.error);
        else close().catch(console.error);
      }
    };
    window.addEventListener("blur", onBlur);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("keydown", onKey);
    };
  });

  // число программ поменялось — подогнать высоту раскрытой папки
  $effect(() => {
    void apps.length;
    if (view === "open") {
      const [w, h] = openSize("open");
      deskState.expand(w, h).catch(console.error);
    }
  });

  function launch(a: DeskApp) {
    if (editing) return;
    const program = a.umid ? `shell:AppsFolder\\${a.umid}` : a.path;
    invoke(SeelenCommand.OpenFile, { path: program }).catch(console.error);
    close().catch(console.error);
  }

  const keyOf = (a: { path: string; umid: string | null }) => a.umid || a.path.toLowerCase();

  function add(m: StartMenuItem) {
    if (apps.some((a) => keyOf(a) === keyOf(m))) return;
    deskState.patch({ apps: [...apps, { path: m.path, umid: m.umid, name: m.display_name }] });
  }

  function removeAt(i: number) {
    deskState.patch({ apps: apps.filter((_, j) => j !== i) });
  }

  function move(from: number, to: number) {
    if (from === to) return;
    const next = [...apps];
    const [a] = next.splice(from, 1);
    if (a) next.splice(to, 0, a);
    deskState.patch({ apps: next });
  }

  const results = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const have = new Set(apps.map(keyOf));
    return (all ?? [])
      .filter((m) => !have.has(keyOf(m)) && (!q || m.display_name.toLowerCase().includes(q)))
      .sort((a, b) => a.display_name.localeCompare(b.display_name))
      .slice(0, 80);
  });
</script>

{#if view === "closed"}
  <div class="fd" data-size={size}>
    {#if directLaunch}
      <div class="fd-head">{title}</div>
      <div class="fd-direct" style:--cols={4}>
        {#each shown as a (keyOf(a))}
          <button class="fd-app" title={a.name} onclick={() => launch(a)}>
            <FileIcon class="fd-icon" path={a.path} umid={a.umid} />
            {#if size === "l"}<span class="fd-label">{a.name}</span>{/if}
          </button>
        {/each}
        {#if hidden > 0 || apps.length === 0}
          <button class="fd-app fd-more" title={tr("fd_more")} onclick={() => show(apps.length ? "open" : "pick")}>
            <span class="fd-more-badge">{apps.length ? `+${hidden}` : "+"}</span>
          </button>
        {/if}
      </div>
    {:else}
      <button class="fd-mini" title={title} onclick={() => show(apps.length ? "open" : "pick")}>
        {#each shown as a (keyOf(a))}
          <FileIcon class="fd-mini-icon" path={a.path} umid={a.umid} />
        {/each}
        {#if apps.length === 0}
          <span class="fd-mini-plus">+</span>
        {/if}
      </button>
      <div class="fd-name">{title}</div>
    {/if}
  </div>
{:else if view === "open"}
  <div class="fd-open" data-nodrag>
    <div class="fd-bar">
      <input
        class="fd-title"
        value={item?.title ?? ""}
        placeholder={tr("folder")}
        aria-label={tr("fd_name")}
        onchange={(e) => deskState.patch({ title: e.currentTarget.value.trim() })}
      />
      <button class="fd-btn" onclick={() => (editing = !editing)}>{editing ? tr("fd_done") : tr("fd_edit")}</button>
    </div>
    <div class="fd-grid" class:editing>
      {#each apps as a, i (keyOf(a))}
        <button
          class="fd-tile"
          class:dragging={dragFrom === i}
          title={a.name}
          draggable={editing}
          ondragstart={() => (dragFrom = i)}
          ondragover={(e) => e.preventDefault()}
          ondrop={() => {
            if (dragFrom !== null) move(dragFrom, i);
            dragFrom = null;
          }}
          ondragend={() => (dragFrom = null)}
          onclick={() => launch(a)}
        >
          <FileIcon class="fd-icon" path={a.path} umid={a.umid} />
          <span class="fd-label">{a.name}</span>
          {#if editing}
            <span
              class="fd-x"
              role="button"
              tabindex="0"
              title={tr("fd_remove")}
              onclick={(e) => {
                e.stopPropagation();
                removeAt(i);
              }}
              onkeydown={(e) => e.key === "Enter" && removeAt(i)}>×</span
            >
          {/if}
        </button>
      {/each}
      <button class="fd-tile fd-add" title={tr("fd_add")} onclick={() => show("pick")}>
        <span class="fd-add-plus">+</span>
        <span class="fd-label">{tr("fd_add")}</span>
      </button>
    </div>
  </div>
{:else}
  <div class="fd-open" data-nodrag>
    <div class="fd-bar">
      <button class="fd-btn" onclick={() => show("open")}>‹ {tr("fd_back")}</button>
      <input id="fd-search" class="fd-search" placeholder={tr("fd_search")} bind:value={query} />
    </div>
    <div class="fd-list">
      {#if all === null}
        <div class="fd-hint">…</div>
      {/if}
      {#each results as m (keyOf(m))}
        <button class="fd-row" onclick={() => add(m)}>
          <FileIcon class="fd-row-icon" path={m.path} umid={m.umid} lazy />
          <span>{m.display_name}</span>
          <span class="fd-row-plus">+</span>
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  button {
    font: inherit;
    color: inherit;
    border: none;
    background: none;
    padding: 0;
    cursor: pointer;
  }

  .fd {
    display: flex;
    flex-direction: column;
    height: 100%;
    gap: 6px;
  }

  /* маленькая папка — как значок рабочего стола: квадрат со значками 3×3 (как на телефоне), подпись под ним.
     Сам квадрат рисуют слои стекла виджета (App.svelte), здесь — только значки поверх. */
  .fd[data-size="s"] {
    gap: 4.17cqw;
  }

  .fd-mini {
    position: relative;
    flex: none;
    margin: 4.17cqw 12.5cqw 0;
    width: 75cqw;
    height: 75cqw;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    grid-template-rows: repeat(3, 1fr);
    gap: 7%;
    padding: 15%;
    border-radius: 24%;
    transition:
      transform 0.15s ease,
      background 0.15s ease;
  }

  .fd-mini:hover {
    background: color-mix(in srgb, var(--w-fg) 10%, transparent);
  }

  .fd-mini:active {
    transform: scale(0.96);
  }

  .fd-mini :global(.fd-mini-icon) {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .fd-mini-plus,
  .fd-add-plus,
  .fd-more-badge {
    font-size: calc(28px * var(--w-ts, 1));
    font-weight: 300;
    color: var(--w-fg2, var(--w-fg));
    display: grid;
    place-items: center;
  }

  .fd-mini-plus {
    position: absolute;
    inset: 0;
    font-size: calc(24px * var(--w-ts, 1));
  }

  .fd-name,
  .fd-head {
    text-align: center;
    font-size: calc(13px * var(--w-ts, 1));
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* подпись под значком-папкой — как у значков Windows: до двух строк, с тенью, читается на любых обоях */
  .fd-name {
    padding: 0 2px;
    font-size: calc(12.5cqw * var(--w-ts, 1));
    font-weight: 500;
    line-height: 1.2;
    white-space: normal;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    color: #fff;
    text-shadow:
      0 1px 2px rgb(0 0 0 / 0.9),
      0 0 6px rgb(0 0 0 / 0.6);
  }

  .fd-head {
    text-align: left;
  }

  /* средняя и большая — программы запускаются прямо с рабочего стола */
  .fd-direct {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(var(--cols), 1fr);
    grid-auto-rows: 1fr;
    gap: 8px;
  }

  .fd-app {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-width: 0;
    min-height: 0;
    border-radius: 14px;
    transition: background 0.15s ease;
  }

  .fd-app:hover,
  .fd-tile:hover,
  .fd-row:hover {
    background: color-mix(in srgb, var(--w-fg) 12%, transparent);
  }

  .fd-app :global(.fd-icon) {
    width: min(44px, 70%);
    aspect-ratio: 1;
    object-fit: contain;
  }

  .fd-more {
    background: color-mix(in srgb, var(--w-fg) 8%, transparent);
  }

  .fd-label {
    max-width: 100%;
    font-size: calc(11.5px * var(--w-ts, 1));
    line-height: 1.2;
    text-align: center;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    word-break: break-word;
  }

  /* раскрытая папка */
  .fd-open {
    display: flex;
    flex-direction: column;
    height: 100%;
    gap: 10px;
    animation: fd-in 0.18s cubic-bezier(0.2, 0.8, 0.2, 1);
  }

  @keyframes fd-in {
    from {
      opacity: 0;
      transform: scale(0.94);
    }
  }

  .fd-bar {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .fd-title,
  .fd-search {
    flex: 1;
    min-width: 0;
    font: inherit;
    font-size: calc(17px * var(--w-ts, 1));
    font-weight: 700;
    color: inherit;
    background: transparent;
    border: none;
    outline: none;
    padding: 4px 6px;
    border-radius: 8px;
  }

  .fd-search {
    font-size: calc(14px * var(--w-ts, 1));
    font-weight: 400;
    background: color-mix(in srgb, var(--w-fg) 10%, transparent);
  }

  .fd-title:focus,
  .fd-search:focus {
    background: color-mix(in srgb, var(--w-fg) 12%, transparent);
  }

  .fd-btn {
    flex-shrink: 0;
    font-size: calc(12.5px * var(--w-ts, 1));
    font-weight: 600;
    padding: 6px 12px;
    border-radius: 999px;
    background: var(--w-solid);
    color: var(--w-on);
  }

  .fd-grid {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    grid-auto-rows: 88px;
    gap: 8px 4px;
    align-content: start;
  }

  .fd-tile {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-start;
    gap: 6px;
    border-radius: 16px;
    padding: 10px 4px 4px;
    min-width: 0;
  }

  .fd-tile :global(.fd-icon) {
    width: 44px;
    height: 44px;
    object-fit: contain;
  }

  .fd-grid.editing .fd-tile:not(.fd-add) {
    animation: fd-jiggle 0.28s ease-in-out infinite alternate;
    cursor: grab;
  }

  .fd-tile.dragging {
    opacity: 0.4;
  }

  @keyframes fd-jiggle {
    from {
      transform: rotate(-1.6deg);
    }
    to {
      transform: rotate(1.6deg);
    }
  }

  .fd-x {
    position: absolute;
    top: 2px;
    left: 8px;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-size: 15px;
    line-height: 1;
    background: rgba(40, 40, 46, 0.92);
    color: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.4);
  }

  .fd-add-plus {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    border: 1.5px dashed color-mix(in srgb, var(--w-fg) 40%, transparent);
  }

  .fd-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .fd-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: 10px;
    text-align: left;
    font-size: calc(13px * var(--w-ts, 1));
  }

  .fd-row > span:first-of-type {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .fd-row :global(.fd-row-icon) {
    width: 24px;
    height: 24px;
    object-fit: contain;
  }

  .fd-row-plus {
    opacity: 0.6;
    font-size: 18px;
  }

  .fd-hint {
    opacity: 0.6;
    text-align: center;
    padding: 20px;
  }
</style>
