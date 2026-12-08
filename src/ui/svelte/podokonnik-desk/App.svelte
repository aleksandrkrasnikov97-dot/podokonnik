<script lang="ts">
  import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
  import Icon from "libs/ui/svelte/components/Icon/Icon.svelte";
  import { deskState } from "./state.svelte.ts";
  import { tr } from "./i18n.ts";
  import Calc from "./kinds/Calc.svelte";
  import Clock from "./kinds/Clock.svelte";
  import Note from "./kinds/Note.svelte";
  import Calendar from "./kinds/Calendar.svelte";

  const item = $derived(deskState.item);

  function rgba(hex: string, alpha: number) {
    const m = /^#?([0-9a-f]{6})$/i.exec(hex ?? "");
    const n = m ? parseInt(m[1]!, 16) : 0x14161c;
    return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${Math.max(0, Math.min(100, alpha)) / 100})`;
  }

  const frameStyle = $derived(
    item
      ? [
          `--desk-bg: ${rgba(item.bg, item.alpha)}`,
          `--desk-bg-solid: ${rgba(item.bg, 100)}`,
          `--desk-border: ${item.borderW > 0 ? `${item.borderW}px solid ${rgba(item.border, 55)}` : "none"}`,
          `--desk-radius: ${item.radius}px`,
          `--desk-fg: ${item.text}`,
          `--desk-fg-soft: ${rgba(item.text, 60)}`,
          `--desk-key: ${rgba(item.text, 9)}`,
          `--desk-key-hover: ${rgba(item.text, 18)}`,
        ].join(";")
      : "",
  );

  function move(e: PointerEvent) {
    if (e.button !== 0 || item?.locked) return;
    e.preventDefault();
    Widget.self.window.startDragging().catch(console.error);
  }

  function resize(e: PointerEvent) {
    if (e.button !== 0 || item?.locked) return;
    e.preventDefault();
    Widget.self.window.startResizeDragging("SouthEast").catch(console.error);
  }

  function openSettings() {
    invoke(SeelenCommand.PodokonnikDeskSettings).catch(console.error);
  }
</script>

{#if item}
  <div class="desk" class:locked={item.locked} style={frameStyle}>
    <div class="desk-bar">
      {#if !item.locked}
        <button class="desk-grip" onpointerdown={move} title={tr("move")}>
          <Icon iconName="TbGripHorizontal" />
        </button>
      {:else}
        <span class="desk-grip-space"></span>
      {/if}
      <button
        class="desk-btn"
        title={item.locked ? tr("unlock") : tr("lock")}
        onclick={() => deskState.patch({ locked: !item.locked })}
      >
        <Icon iconName={item.locked ? "TbLock" : "TbLockOpen"} />
      </button>
      <button class="desk-btn" title={tr("settings")} onclick={openSettings}>
        <Icon iconName="TbSettings" />
      </button>
    </div>

    <div class="desk-body">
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
      <button class="desk-resize" onpointerdown={resize} title={tr("resize")} aria-label={tr("resize")}></button>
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
    font-family: "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    user-select: none;
  }

  .desk {
    position: relative;
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--desk-bg);
    border: var(--desk-border);
    border-radius: var(--desk-radius);
    color: var(--desk-fg);
    overflow: hidden;
  }

  .desk-bar {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 6px 8px 0;
    opacity: 0;
    transition: opacity 0.15s;
  }

  .desk:hover .desk-bar {
    opacity: 1;
  }

  .desk-grip {
    flex: 1;
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--desk-fg-soft);
    cursor: grab;
    font-size: 16px;
  }

  .desk-grip:hover {
    background: var(--desk-key);
  }

  .desk-grip-space {
    flex: 1;
  }

  .desk-btn {
    width: 24px;
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--desk-fg-soft);
    cursor: pointer;
    font-size: 14px;
  }

  .desk-btn:hover {
    background: var(--desk-key);
    color: var(--desk-fg);
  }

  .desk-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 30px 14px 14px;
  }

  .desk-resize {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 18px;
    height: 18px;
    border: none;
    padding: 0;
    background: linear-gradient(135deg, transparent 50%, var(--desk-fg-soft) 50%, var(--desk-fg-soft) 58%, transparent 58%, transparent 70%, var(--desk-fg-soft) 70%, var(--desk-fg-soft) 78%, transparent 78%);
    border-bottom-right-radius: var(--desk-radius);
    cursor: nwse-resize;
    opacity: 0;
    transition: opacity 0.15s;
  }

  .desk:hover .desk-resize {
    opacity: 1;
  }
</style>
