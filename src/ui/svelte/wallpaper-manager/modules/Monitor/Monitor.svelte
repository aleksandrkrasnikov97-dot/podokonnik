<script lang="ts">
  import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
  import { type PhysicalMonitor, WallpaperKind } from "@seelen-ui/lib/types";
  import { Wallpaper } from "libs/ui/svelte/components/Wallpaper";
  import { gState } from "../../state.svelte.ts";
  import { t } from "../../i18n/index.ts";
  import { extractAccentColorFromSrc } from "../accentExtractor.ts";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { monitors } from "libs/ui/svelte/runes/monitors.svelte.ts";
  import Tod from "../Tod/Tod.svelte";

  let { monitor, extended = false }: { monitor: PhysicalMonitor; extended?: boolean } = $props();

  let currentWasLoaded = $state(false);

  // Подоконник 6.1.4: пока видео или сцена загружаются, показываем тот же кадр, что лежит на рабочем столе Windows.
  // Обои выгружаются, когда их не видно, и возвращаются без чёрного экрана
  const POSTER_WAIT_MS = 1500;
  const POSTER_FADE_MS = 2500;
  let poster = $state<string | null>(null);

  async function loadPoster(id: string): Promise<void> {
    const path = await invoke(SeelenCommand.PodokonnikWallpaperPoster, { id }).catch(() => null);
    if (!path || currentWasLoaded) return;
    const image = new Image();
    image.src = convertFileSrc(path);
    await image.decode();
    if (!currentWasLoaded) poster = image.src;
  }

  $effect(() => {
    if (!currentWasLoaded || !poster) return;
    const timeoutId = setTimeout(() => (poster = null), POSTER_FADE_MS);
    return () => clearTimeout(timeoutId);
  });

  const player = $derived(gState.players.find((p) => p.default));

  const wallpaperId = $derived.by(() => {
    const monitorData = gState.virtualDesktops.monitors[monitor.id];
    if (!monitorData) {
      return null;
    }

    const activeWorkspace = monitorData.workspaces
      .flat()
      .find((ws) => ws.id === monitorData.active_workspace);
    return activeWorkspace?.wallpaper || null;
  });

  // svelte-ignore state_referenced_locally
  if (wallpaperId) {
    const loading = loadPoster(wallpaperId).catch(() => {});
    // окно показываем уже с кадром, но не ждём его дольше полутора секунд
    Widget.self.preReadyTasks.push(
      Promise.race([loading, new Promise<void>((done) => setTimeout(done, POSTER_WAIT_MS))]),
    );
  }

  // Ping-pong: two slots alternate roles on each wallpaper change.
  // The incoming wallpaper always mounts in the idle slot (never the visible one),
  // so the currently-displayed wallpaper is never remounted — eliminating flicker.
  // After the transition the outgoing slot is fully unmounted to free resources;
  // on the next change it will remount fresh in the idle position, which is fine.
  let activeSlot = $state<"a" | "b">("a");

  // svelte-ignore state_referenced_locally
  let slotAWallpaperId = $state<string | null>(wallpaperId);
  let slotBWallpaperId = $state<string | null>(null);
  let slotAOut = $state(false);
  let slotBOut = $state(false);
  let slotAMounted = $state(true);
  let slotBMounted = $state(false);

  const slotAWallpaper = $derived(gState.findWallpaper(slotAWallpaperId));
  const slotBWallpaper = $derived(gState.findWallpaper(slotBWallpaperId));

  const slotAWallpaperConfig = $derived(
    slotAWallpaper ? gState.settings.byWallpaper[slotAWallpaper.id] : undefined,
  );
  const slotBWallpaperConfig = $derived(
    slotBWallpaper ? gState.settings.byWallpaper[slotBWallpaper.id] : undefined,
  );

  // svelte-ignore state_referenced_locally
  let lastActiveRef: { value: string | null } = { value: wallpaperId };

  $effect(() => {
    if (lastActiveRef.value === wallpaperId) return;
    lastActiveRef.value = wallpaperId;
    currentWasLoaded = false;

    if (activeSlot === "a") {
      slotBWallpaperId = wallpaperId;
      slotBMounted = true;
      slotBOut = false;
      slotAOut = true;
      activeSlot = "b";
    } else {
      slotAWallpaperId = wallpaperId;
      slotAMounted = true;
      slotAOut = false;
      slotBOut = true;
      activeSlot = "a";
    }
  });

  // Unmount the outgoing slot 1s after the new wallpaper finishes loading.
  $effect(() => {
    if (!currentWasLoaded) return;
    const timeoutId = setTimeout(() => {
      if (activeSlot === "b") {
        slotAMounted = false;
      } else {
        slotBMounted = false;
      }
    }, 1000);
    return () => clearTimeout(timeoutId);
  });

  const accentFilename = $derived.by(() => {
    const wallpaper = activeSlot === "a" ? slotAWallpaper : slotBWallpaper;
    if (!wallpaper) return null;

    if (wallpaper.type === WallpaperKind.MediaPlayer) {
      return player?.thumbnail;
    }

    if ((wallpaper.type === WallpaperKind.Video || wallpaper.type === WallpaperKind.Web) && wallpaper.thumbnailFilename) {
      return wallpaper.metadata.path + "\\" + wallpaper.thumbnailFilename;
    }

    if (wallpaper.type === WallpaperKind.Image && wallpaper.filename) {
      return wallpaper.metadata.path + "\\" + wallpaper.filename;
    }

    return null;
  });

  $effect(() => {
    if (!monitor.isPrimary || !accentFilename || !gState.settings.useAccentColor) return;
    extractAccentColorFromSrc(convertFileSrc(accentFilename)).then((color) => {
      if (color) {
        invoke(SeelenCommand.SystemSetAccentColor, { color });
      }
    });
  });

  const pausedMessage = $derived(
    gState.settings.showPausedMessage && gState.performanceMode !== "Disabled"
      ? $t("paused_by_performance_mode")
      : undefined,
  );

  const relativeRect = $derived(monitors.calculateDesktopRelativeRect(monitor.rect));
  const left = $derived(extended ? "0" : `${relativeRect.left}px`);
  const top = $derived(extended ? "0" : `${relativeRect.top}px`);
  const width = $derived(
    extended ? "100%" : `${(relativeRect.right - relativeRect.left) / monitor.scaleFactor}px`,
  );
  const height = $derived(
    extended ? "100%" : `${(relativeRect.bottom - relativeRect.top) / monitor.scaleFactor}px`,
  );

  function onSlotLoad(slot: "a" | "b") {
    if (slot === activeSlot) {
      currentWasLoaded = true;
    }
  }
</script>

<div
  class="monitor"
  style:position="fixed"
  style:left
  style:top
  style:width
  style:height
  style:transform={extended ? "" : `scale(${monitor.scaleFactor})`}
  style:transform-origin="left top"
>
  {#if poster}
    <div class="poster" style:background-image={`url("${poster}")`}></div>
  {/if}

  {#if slotAMounted}
    <div class="slot" style:z-index={activeSlot === "a" ? 2 : 1}>
      <Wallpaper
        definition={slotAWallpaper}
        config={slotAWallpaperConfig}
        onLoad={() => onSlotLoad("a")}
        paused={slotAOut || gState.isPaused(monitor.id, extended)}
        hidden={gState.isHidden(monitor.id, extended)}
        muted={slotAOut || gState.muted || !monitor.isPrimary}
        out={slotAOut}
        {pausedMessage}
        mouseFollow={gState.mouseFollow}
      />
    </div>
  {/if}

  {#if slotBMounted}
    <div class="slot" style:z-index={activeSlot === "b" ? 2 : 1}>
      <Wallpaper
        definition={slotBWallpaper}
        config={slotBWallpaperConfig}
        onLoad={() => onSlotLoad("b")}
        paused={slotBOut || gState.isPaused(monitor.id, extended)}
        hidden={gState.isHidden(monitor.id, extended)}
        muted={slotBOut || gState.muted || !monitor.isPrimary}
        out={slotBOut}
        {pausedMessage}
        mouseFollow={gState.mouseFollow}
      />
    </div>
  {/if}

  <Tod paused={gState.isPaused(monitor.id, extended)} />
</div>

<style>
  .poster {
    position: absolute;
    inset: 0;
    z-index: 0;
    background-size: cover;
    background-position: center;
  }

  .slot {
    position: absolute;
    inset: 0;
  }
</style>
