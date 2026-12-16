<script lang="ts">
  // Подоконник 6.1.4: «Пуск» плитками. Группы с заголовками (название — щёлкнуть и написать), плитки
  // четырёх размеров, своя картинка и подпись (правая кнопка по плитке), порядок — перетаскиванием.
  import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { FileIcon } from "libs/ui/svelte/components/Icon";
  import { t } from "../i18n";
  import { globalState } from "../state/mod.svelte";
  import { type Tile, tilesState } from "../state/tiles.svelte";
  import { defaultTileImage } from "../state/tileImages";
  import { getGroupContextMenu, getTileContextMenu, tileEditing } from "./context-menu.svelte";

  let dragId = $state<string | null>(null);
  let overId = $state<string | null>(null);

  const nameOf = (tile: Tile) => tile.label || globalState.getMenuItem(tile.itemId)?.display_name || "";

  // плитка без своей картинки — цвет по имени программы, стабильный между запусками
  function hue(s: string) {
    let h = 0;
    for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) >>> 0;
    return h % 360;
  }

  /** что показать на плитке: своя картинка, стандартная из набора или ничего (значок) */
  function pictureOf(tile: Tile, displayName: string): { url: string; builtin: boolean } | null {
    if (tile.image === "none") return null;
    if (tile.image) return { url: convertFileSrc(tile.image), builtin: false };
    const url = defaultTileImage(displayName);
    return url ? { url, builtin: true } : null;
  }

  function launch(tile: Tile) {
    if (dragId) return;
    const item = globalState.getMenuItem(tile.itemId);
    if (!item) return;
    Widget.self.hide();
    const program = item.umid ? `shell:AppsFolder\\${item.umid}` : item.path;
    invoke(SeelenCommand.OpenFile, { path: program });
  }

  function tileMenu(e: MouseEvent, tile: Tile, hasPicture: boolean, hasBuiltin: boolean) {
    e.preventDefault();
    e.stopPropagation();
    invoke(SeelenCommand.TriggerContextMenu, {
      menu: getTileContextMenu(tile, $t, hasPicture, hasBuiltin),
      forwardTo: null,
    });
  }

  function groupMenu(e: MouseEvent, groupId: string, index: number) {
    e.preventDefault();
    e.stopPropagation();
    invoke(SeelenCommand.TriggerContextMenu, {
      menu: getGroupContextMenu(groupId, index, tilesState.groups.length, $t),
      forwardTo: null,
    });
  }

  function seedFromPinned() {
    const ids = globalState.pinnedItems.flatMap((p) => (p.type === "folder" ? p.itemIds : [p.itemId]));
    tilesState.seed(ids.filter((id) => globalState.getMenuItem(id)), $t("tiles.pinned_group"));
  }

  function focusInput(node: HTMLInputElement) {
    node.focus();
    node.select();
  }
</script>

<div class="tiles-view">
  {#if tilesState.groups.length === 0}
    <div class="tiles-empty">
      <p>{$t("tiles.empty")}</p>
      <div class="tiles-empty-actions">
        {#if globalState.pinnedItems.length}
          <button data-skin="solid" onclick={seedFromPinned}>{$t("tiles.from_pinned")}</button>
        {/if}
        <button data-skin="default" onclick={() => tilesState.addGroup($t("tiles.new_group"))}>
          {$t("tiles.add_group")}
        </button>
      </div>
    </div>
  {:else}
    <div class="tiles-groups">
      {#each tilesState.groups as group, gi (group.id)}
        <section
          class="tiles-group"
          role="group"
          aria-label={group.name}
          ondragover={(e) => e.preventDefault()}
          ondrop={(e) => {
            e.preventDefault();
            if (dragId && !overId) tilesState.moveTile(dragId, { groupId: group.id });
            dragId = null;
            overId = null;
          }}
        >
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <header class="tiles-group-head" oncontextmenu={(e) => groupMenu(e, group.id, gi)}>
            <input
              class="tiles-group-name"
              value={group.name}
              placeholder={$t("tiles.new_group")}
              onchange={(e) => tilesState.renameGroup(group.id, e.currentTarget.value.trim())}
              onkeydown={(e) => {
                e.stopPropagation();
                if (e.key === "Enter") e.currentTarget.blur();
              }}
            />
            <button class="tiles-group-more" title={$t("tiles.group_menu")} onclick={(e) => groupMenu(e, group.id, gi)}
              >⋯</button
            >
          </header>
          <div class="tiles-grid">
            {#each group.tiles as tile (tile.id)}
              {@const item = globalState.getMenuItem(tile.itemId)}
              {#if item}
                {@const pic = pictureOf(tile, item.display_name)}
                <button
                  class="tile"
                  data-size={tile.size}
                  class:has-image={!!pic}
                  class:builtin={pic?.builtin}
                  class:dragging={dragId === tile.id}
                  class:drop-before={overId === tile.id && dragId !== tile.id}
                  style:--tile-hue={hue(item.display_name)}
                  style:background-image={pic ? `url("${pic.url}")` : undefined}
                  title={nameOf(tile)}
                  draggable="true"
                  ondragstart={(e) => {
                    dragId = tile.id;
                    e.dataTransfer?.setData("text/plain", tile.id);
                  }}
                  ondragend={() => {
                    dragId = null;
                    overId = null;
                  }}
                  ondragover={(e) => {
                    e.preventDefault();
                    overId = tile.id;
                  }}
                  ondragleave={() => {
                    if (overId === tile.id) overId = null;
                  }}
                  ondrop={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    if (dragId) tilesState.moveTile(dragId, { beforeTileId: tile.id });
                    dragId = null;
                    overId = null;
                  }}
                  onclick={() => launch(tile)}
                  oncontextmenu={(e) => tileMenu(e, tile, !!pic, !!defaultTileImage(item.display_name))}
                >
                  {#if !pic}
                    <FileIcon class="tile-icon" path={item.path} umid={item.umid} />
                  {/if}
                  {#if tileEditing.id === tile.id}
                    <input
                      class="tile-label-input"
                      value={nameOf(tile)}
                      use:focusInput
                      onclick={(e) => e.stopPropagation()}
                      onkeydown={(e) => {
                        e.stopPropagation();
                        if (e.key === "Enter") e.currentTarget.blur();
                        if (e.key === "Escape") tileEditing.id = null;
                      }}
                      onblur={(e) => {
                        const v = e.currentTarget.value.trim();
                        if (tileEditing.id === tile.id) {
                          tilesState.patchTile(tile.id, { label: v === item.display_name ? "" : v });
                        }
                        tileEditing.id = null;
                      }}
                    />
                  {:else if tile.size !== "s" && (!pic?.builtin || tile.label)}
                    <span class="tile-label">{nameOf(tile)}</span>
                  {/if}
                </button>
              {/if}
            {/each}
          </div>
        </section>
      {/each}
      <button class="tiles-add-group" onclick={() => tilesState.addGroup($t("tiles.new_group"))}>
        + {$t("tiles.add_group")}
      </button>
    </div>
  {/if}
</div>

<style>
  .tiles-view {
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 8px 12px 16px;
  }

  .tiles-groups {
    display: flex;
    flex-wrap: wrap;
    gap: 18px 28px;
    align-items: flex-start;
  }

  /* группа — 8 узких колонок: маленькая плитка 1×1, средняя 2×2, широкая 4×2, большая 4×4 */
  .tiles-group {
    --cell: 46px;
    --gap: 6px;
    width: calc(var(--cell) * 8 + var(--gap) * 7);
  }

  .tiles-group-head {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 6px;
  }

  .tiles-group-name {
    flex: 1;
    min-width: 0;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: inherit;
    opacity: 0.85;
    background: transparent;
    border: none;
    outline: none;
    padding: 3px 6px;
    margin-left: -6px;
    border-radius: 6px;
  }

  .tiles-group-name:hover,
  .tiles-group-name:focus {
    background: color-mix(in srgb, currentColor 10%, transparent);
    opacity: 1;
  }

  .tiles-group-more,
  .tiles-add-group {
    font: inherit;
    color: inherit;
    border: none;
    background: transparent;
    cursor: pointer;
    border-radius: 6px;
    opacity: 0.6;
  }

  .tiles-group-more {
    width: 26px;
    height: 24px;
    font-size: 16px;
    line-height: 1;
  }

  .tiles-group-more:hover,
  .tiles-add-group:hover {
    opacity: 1;
    background: color-mix(in srgb, currentColor 10%, transparent);
  }

  .tiles-add-group {
    align-self: flex-start;
    margin-top: 26px;
    padding: 8px 14px;
    border: 1.5px dashed color-mix(in srgb, currentColor 30%, transparent);
  }

  .tiles-grid {
    display: grid;
    grid-template-columns: repeat(8, var(--cell));
    grid-auto-rows: var(--cell);
    grid-auto-flow: row dense;
    gap: var(--gap);
    min-height: calc(var(--cell) * 2 + var(--gap));
  }

  .tile {
    position: relative;
    grid-column: span 2;
    grid-row: span 2;
    display: grid;
    place-items: center;
    padding: 0;
    border: none;
    border-radius: 8px;
    overflow: hidden;
    cursor: pointer;
    color: #fff;
    background-color: hsl(var(--tile-hue) 45% 32%);
    background-image: linear-gradient(
      150deg,
      hsl(var(--tile-hue) 55% 44%),
      hsl(calc(var(--tile-hue) + 30) 50% 26%)
    );
    background-size: cover;
    background-position: center;
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.08);
    transition:
      transform 0.12s ease,
      box-shadow 0.12s ease,
      filter 0.12s ease;
  }

  .tile[data-size="s"] {
    grid-column: span 1;
    grid-row: span 1;
  }

  .tile[data-size="w"] {
    grid-column: span 4;
  }

  .tile[data-size="l"] {
    grid-column: span 4;
    grid-row: span 4;
  }

  .tile:hover {
    transform: scale(1.03);
    filter: brightness(1.08);
    box-shadow:
      inset 0 0 0 1px rgb(255 255 255 / 0.25),
      0 6px 18px rgb(0 0 0 / 0.35);
    z-index: 1;
  }

  .tile:active {
    transform: scale(0.97);
  }

  .tile.dragging {
    opacity: 0.35;
  }

  .tile.drop-before {
    box-shadow:
      -4px 0 0 0 var(--system-accent-light-color, #4cc2ff),
      inset 0 0 0 1px rgb(255 255 255 / 0.25);
  }

  /* подпись снизу слева, с тенью — читается на любой картинке */
  /* в стандартных картинках название уже нарисовано внизу — на широкой плитке показываем низ */
  .tile.builtin {
    background-color: transparent;
    box-shadow: none;
  }

  .tile.builtin[data-size="w"] {
    background-position: center bottom;
  }

  .tile.builtin::after {
    display: none;
  }

  .tile.has-image::after {
    content: "";
    position: absolute;
    inset: 45% 0 0 0;
    background: linear-gradient(transparent, rgb(0 0 0 / 0.6));
    pointer-events: none;
  }

  /* значок — в верхней части плитки, чтобы подпись в две строки его не закрывала */
  .tile :global(.tile-icon) {
    width: 38%;
    height: 38%;
    object-fit: contain;
    filter: drop-shadow(0 2px 6px rgb(0 0 0 / 0.3));
    transform: translateY(-22%);
  }

  .tile[data-size="w"] :global(.tile-icon) {
    height: 44%;
    transform: translateY(-14%);
  }

  .tile[data-size="s"] :global(.tile-icon) {
    width: 62%;
    height: 62%;
    transform: none;
  }

  .tile-label {
    position: absolute;
    left: 8px;
    right: 8px;
    bottom: 6px;
    z-index: 1;
    font-size: 12.5px;
    font-weight: 700;
    line-height: 1.15;
    text-align: left;
    text-shadow: 0 1px 3px rgb(0 0 0 / 0.6);
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .tile[data-size="l"] .tile-label,
  .tile[data-size="w"] .tile-label {
    font-size: 15px;
  }

  .tile-label-input {
    position: absolute;
    left: 4px;
    right: 4px;
    bottom: 4px;
    z-index: 2;
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color: #fff;
    background: rgb(0 0 0 / 0.6);
    border: 1px solid rgb(255 255 255 / 0.5);
    border-radius: 4px;
    padding: 2px 4px;
    outline: none;
  }

  .tiles-empty {
    height: 100%;
    display: grid;
    place-content: center;
    text-align: center;
    gap: 14px;
    padding: 20px;
    opacity: 0.9;
  }

  .tiles-empty p {
    max-width: 380px;
    line-height: 1.45;
  }

  .tiles-empty-actions {
    display: flex;
    gap: 8px;
    justify-content: center;
  }
</style>
