<script lang="ts">
  // Подоконник 6.1.4: папка на рабочем столе — как на телефоне. Закрытая показывает значки программ
  // мини-сеткой; щелчок раскрывает её. Ярлык со стола перетащили на папку — он внутри и со стола исчез. Долгое
  // нажатие на значок — всё «дрожит»: можно переставить, убрать крестиком или вынести наружу, тогда ярлык
  // вернётся на стол. Список хранится в виджете (desk.json → apps).
  import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
  import { flip } from "svelte/animate";
  import type { StartMenuItem } from "@seelen-ui/lib/types";
  import { FileIcon } from "libs/ui/svelte/components/Icon";
  import { deskState, type DeskApp } from "../state.svelte.ts";
  import { tr } from "../i18n.ts";
  import { isOutside, moved, slotAt, type Tile } from "../reorder.ts";

  const item = $derived(deskState.item);
  /** порядок, пока значок ведут (ещё не сохранён) */
  let draft = $state<DeskApp[] | null>(null);
  const apps = $derived(draft ?? item?.apps ?? []);
  const title = $derived(item?.title || tr("folder"));
  const size = $derived(item?.size || "");
  // 6.1.4: папку можно растянуть на любое число клеток — колонок и строк в ней столько, сколько помещается
  const cells = $derived(deskState.cells);
  const cols = $derived(cells.cols * 2);
  const lines = $derived(cells.rows === 1 ? 2 : cells.rows * 2);

  type View = "closed" | "open" | "pick";
  let view = $state<View>("closed");
  let editing = $state(false);
  let query = $state("");
  let all = $state<StartMenuItem[] | null>(null);

  // сколько значков видно в закрытой папке: маленькая — сетка 3×3 (как на телефоне),
  // побольше — сразу кнопки программ
  const small = $derived(cells.cols === 1 && cells.rows === 1);
  const previewCount = $derived(small ? 9 : cols * lines);
  const directLaunch = $derived(!small);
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
    if (editing || swallowClick) return;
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

  // ------------------------------------------------ перетаскивание значков внутри папки
  const LONG_PRESS_MS = 450;
  const DRAG_START_PX = 6;
  let grid = $state<HTMLDivElement>();
  /** значок под пальцем и насколько он сдвинут от своего места */
  let drag = $state<{ key: string; dx: number; dy: number; out: boolean } | null>(null);
  /** щелчок сразу после перетаскивания программу не запускает */
  let swallowClick = false;

  function tileRects(): Tile[] {
    return [...(grid?.querySelectorAll<HTMLElement>("[data-app]") ?? [])].map((el) => ({
      left: el.offsetLeft - grid!.scrollLeft,
      top: el.offsetTop - grid!.scrollTop,
      width: el.offsetWidth,
      height: el.offsetHeight,
    }));
  }

  function onTileDown(e: PointerEvent, a: DeskApp) {
    if (e.button !== 0 || (e.target as HTMLElement).closest(".fd-x")) return;
    const el = e.currentTarget as HTMLElement;
    const key = keyOf(a);
    const start = { x: e.clientX, y: e.clientY };
    let armed = editing;
    let dragging = false;
    swallowClick = false;

    const hold = setTimeout(() => {
      armed = true;
      editing = true;
      swallowClick = true;
    }, LONG_PRESS_MS);

    // место, которое значок занимает сейчас, — от него считаем сдвиг, даже когда соседи расступились
    const home = () => {
      const i = apps.findIndex((x) => keyOf(x) === key);
      const r = tileRects()[i];
      return r ? { x: r.left + r.width / 2, y: r.top + r.height / 2 } : { x: 0, y: 0 };
    };

    const onMove = (ev: PointerEvent) => {
      const far = Math.hypot(ev.clientX - start.x, ev.clientY - start.y) > DRAG_START_PX;
      if (!dragging) {
        if (!far) return;
        if (!armed) {
          // повели до долгого нажатия — это прокрутка или промах
          clearTimeout(hold);
          return;
        }
        dragging = true;
        swallowClick = true;
        draft = [...apps];
        el.setPointerCapture(ev.pointerId);
      }
      const box = grid!.getBoundingClientRect();
      const x = ev.clientX - box.left;
      const y = ev.clientY - box.top;
      const out = isOutside(ev.clientX, ev.clientY, innerWidth, innerHeight);
      const from = apps.findIndex((q) => keyOf(q) === key);
      const to = out ? null : slotAt(x, y, tileRects());
      if (to !== null && to !== from) draft = moved(apps, from, to);
      const h = home();
      drag = { key, dx: x - h.x, dy: y - h.y, out };
    };

    const onEnd = (ev: PointerEvent) => {
      clearTimeout(hold);
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerup", onEnd);
      el.removeEventListener("pointercancel", onEnd);
      if (dragging && draft) {
        const next = drag?.out && ev.type === "pointerup" ? draft.filter((q) => keyOf(q) !== key) : draft;
        deskState.patch({ apps: next });
      }
      draft = null;
      drag = null;
      setTimeout(() => (swallowClick = false), 50);
    };

    el.addEventListener("pointermove", onMove);
    el.addEventListener("pointerup", onEnd);
    el.addEventListener("pointercancel", onEnd);
  }

  // ------------------------------------------------ ярлыки с рабочего стола — прямо на папку
  let dropping = $state(false);
  $effect(() => {
    const un = Widget.self.window.onDragDropEvent(({ payload }) => {
      if (payload.type === "enter" || payload.type === "over") dropping = true;
      else dropping = false;
      if (payload.type === "drop" && payload.paths.length && item) {
        invoke(SeelenCommand.PodokonnikDeskFolderAdd, { id: item.id, paths: payload.paths }).catch(console.error);
      }
    });
    return () => {
      un.then((f) => f());
    };
  });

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
  <div class="fd" data-size={size} class:dropping>
    {#if directLaunch}
      <div class="fd-head">{title}</div>
      <div class="fd-direct" style:--cols={cols}>
        {#each shown as a (keyOf(a))}
          <button class="fd-app" title={a.name} onclick={() => launch(a)}>
            <FileIcon class="fd-icon" path={a.path} umid={a.umid} />
            {#if cells.rows > 1}<span class="fd-label">{a.name}</span>{/if}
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
  <div class="fd-open" class:dropping data-nodrag>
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
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div
      class="fd-grid"
      class:editing
      bind:this={grid}
      onclick={(e) => {
        // щелчок мимо значков — закончить перестановку
        if (e.target === e.currentTarget && !swallowClick) editing = false;
      }}
    >
      {#each apps as a, i (keyOf(a))}
        {@const held = drag?.key === keyOf(a) ? drag : null}
        <div class="fd-slot" data-app class:held={!!held} animate:flip={{ duration: held ? 0 : 180 }}>
          <button
            class="fd-tile"
            class:out={held?.out}
            title={a.name}
            style:transform={held ? `translate(${held.dx}px, ${held.dy}px) scale(1.12)` : undefined}
            onpointerdown={(e) => onTileDown(e, a)}
            onclick={() => launch(a)}
          >
            <FileIcon class="fd-icon" path={a.path} umid={a.umid} />
            <span class="fd-label">{a.name}</span>
            {#if editing && !held}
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
        </div>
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

  /* маленькая папка — обычная плитка: значки сеткой 3×3 (как на телефоне), название под ними */
  .fd-mini {
    position: relative;
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    grid-template-rows: repeat(3, 1fr);
    gap: 7cqmin;
    padding: 1cqmin 5cqmin;
    border-radius: 14px;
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
    min-width: 0;
    min-height: 0;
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
    position: relative;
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

  .fd-slot {
    min-width: 0;
    height: 100%;
  }

  .fd-slot .fd-tile {
    width: 100%;
    height: 100%;
    touch-action: none;
  }

  .fd-slot :global(img) {
    pointer-events: none;
  }

  /* значок под пальцем — поверх остальных и без дрожания */
  .fd-slot.held {
    position: relative;
    z-index: 5;
  }

  .fd-slot.held .fd-tile {
    animation: none !important;
    cursor: grabbing;
    filter: drop-shadow(0 8px 14px rgb(0 0 0 / 0.45));
  }

  .fd-slot.held .fd-tile.out {
    opacity: 0.55;
  }

  /* над папкой держат ярлык с рабочего стола */
  .dropping {
    border-radius: 14px;
    background: color-mix(in srgb, var(--w-solid) 24%, transparent);
    transform: scale(1.04);
    transition:
      transform 0.15s ease,
      background 0.15s ease;
  }

  .fd-grid.editing .fd-tile:not(.fd-add) {
    animation: fd-jiggle 0.28s ease-in-out infinite alternate;
    cursor: grab;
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
