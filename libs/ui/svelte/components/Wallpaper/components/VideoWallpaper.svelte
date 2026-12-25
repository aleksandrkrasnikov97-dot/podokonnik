<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import type { DefinedWallProps } from "../types";
  import { getPlaybackRate, getWallpaperStyles } from "../utils";

  let { definition, config, muted, paused, onLoad }: DefinedWallProps = $props();

  const MAX_RETRIES = 3;
  const WAITING_TIMEOUT_MS = 3000;
  const STALL_CHECK_INTERVAL_MS = 5000;
  const RETRY_RESET_MS = 15000;
  // load() не всегда доводит дело до canplay (сон, сбой видеокарты): дольше этого перезапуск не ждём
  const RELOAD_TIMEOUT_MS = 10000;
  const RESUME_DELAY_MS = 150;

  let videoElement: HTMLVideoElement | undefined = $state();
  let waitingTimeout: ReturnType<typeof setTimeout> | undefined;
  let retryResetTimeout: ReturnType<typeof setTimeout> | undefined;
  let stallCheckInterval: ReturnType<typeof setInterval> | undefined;

  let retryCount = 0;
  let lastTimeUpdate = 0;
  let stillChecks = 0;
  let isLoaded = false;
  // Guards against overlapping doReload() calls from waiting/stalled/stallCheck firing in parallel.
  let isReloading = false;
  let reloadStartedAt = 0;
  let destroyed = false;
  let resumeTimeout: ReturnType<typeof setTimeout> | undefined;
  // звук без щелчка запрещён: лучше видео без звука, чем застывшая картинка
  let soundBlocked = $state(false);
  // Carry the playback position across a load() call; restored in handleCanPlay.
  let pendingSeekTime: number | null = null;

  // Подоконник 6.1.4: невидимые обои выгружаются вместе с окном — запоминаем место, чтобы видео продолжилось с него
  const positionKey = $derived(`pk-video-pos:${definition.id}`);
  function savePosition() {
    try {
      if (videoElement && videoElement.currentTime > 1) localStorage.setItem(positionKey, `${videoElement.currentTime}`);
    } catch {
      // без хранилища видео начнётся сначала
    }
  }
  function takePosition(): number | null {
    try {
      const saved = Number(localStorage.getItem(positionKey));
      localStorage.removeItem(positionKey);
      return saved > 1 ? saved : null;
    } catch {
      return null;
    }
  }

  const videoSrc = $derived(convertFileSrc(definition.metadata.path + "\\" + definition.filename!));

  // Single reload path. play() is NOT called here — handleCanPlay does it once
  // the browser has buffered enough, avoiding DOMException from play()-on-resetting-element.
  function doReload() {
    if (!videoElement || isReloading) return;
    isReloading = true;
    reloadStartedAt = Date.now();
    pendingSeekTime = videoElement.currentTime > 0 ? videoElement.currentTime : null;
    videoElement.load();
  }

  // Подоконник 6.1.4: движок может остановить видео сам (звук без щелчка, сон, экономия) — ошибки при этом нет,
  // и раньше обои так и стояли. Если их никто не ставил на паузу, запускаем снова.
  function play(source: string) {
    const video = videoElement;
    if (!video || paused) return;
    video.play().catch((err) => {
      if (err?.name === "AbortError" || video !== videoElement) return;
      if (err?.name === "NotAllowedError" && !video.muted) {
        console.warn(`Video sound is blocked [${source}], playing without it`);
        soundBlocked = true;
        video.muted = true;
        play(source);
        return;
      }
      console.error(`Failed to play video [${source}]:`, err);
    });
  }

  function handlePause() {
    if (paused || isReloading || destroyed) return;
    clearTimeout(resumeTimeout);
    resumeTimeout = setTimeout(() => {
      if (videoElement?.paused && !paused && !isReloading) play("stopped by the browser");
    }, RESUME_DELAY_MS);
  }

  // Single recovery path shared by all stall detectors.
  function tryRecover(source: string) {
    if (retryCount < MAX_RETRIES) {
      console.debug(`Video recovery [${source}], attempt ${retryCount + 1}/${MAX_RETRIES}`);
      retryCount++;
      doReload();
    } else {
      scheduleRetryReset();
    }
  }

  // After exhausting retries, reset after a delay so the video can recover
  // rather than staying black forever.
  function scheduleRetryReset() {
    if (retryResetTimeout) return;
    retryResetTimeout = setTimeout(() => {
      retryResetTimeout = undefined;
      retryCount = 0;
      if (!paused) doReload();
    }, RETRY_RESET_MS);
  }

  function startStallCheck() {
    if (stallCheckInterval) clearInterval(stallCheckInterval);
    stallCheckInterval = setInterval(() => {
      if (isReloading && Date.now() - reloadStartedAt > RELOAD_TIMEOUT_MS) {
        isReloading = false;
        if (!paused) tryRecover("reload-timeout");
        return;
      }
      if (!videoElement || paused || !isLoaded || isReloading) return;
      if (videoElement.paused && videoElement.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
        play("watchdog");
        return;
      }
      const currentTime = videoElement.currentTime;
      const still = Math.abs(currentTime - lastTimeUpdate) < 0.01;
      // Подоконник: видео застыло, хотя данных хватает (после сбоя декодера/видеокарты картинка встаёт
      // или чернеет, а readyState остаётся высоким) — две проверки подряд (10 с) без движения: перезапуск
      stillChecks = still && !videoElement.paused ? stillChecks + 1 : 0;
      if (still && (videoElement.readyState < HTMLMediaElement.HAVE_FUTURE_DATA || stillChecks >= 2)) {
        stillChecks = 0;
        tryRecover("stall-check");
      }
      lastTimeUpdate = currentTime;
    }, STALL_CHECK_INTERVAL_MS);
  }

  $effect(() => {
    if (videoElement && paused !== undefined) {
      if (paused) {
        videoElement.pause();
        savePosition();
      } else if (videoElement.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
        play("resume");
      }
    }
  });

  function handleWaiting() {
    if (waitingTimeout) clearTimeout(waitingTimeout);
    waitingTimeout = setTimeout(() => {
      waitingTimeout = undefined;
      tryRecover("waiting");
    }, WAITING_TIMEOUT_MS);
  }

  function handlePlaying() {
    if (waitingTimeout) {
      clearTimeout(waitingTimeout);
      waitingTimeout = undefined;
    }
    if (retryResetTimeout) {
      clearTimeout(retryResetTimeout);
      retryResetTimeout = undefined;
    }
    retryCount = 0;
    isReloading = false;
  }

  function handleStalled() {
    if (!videoElement) return;
    // stalled fires when the buffer is full too; only intervene if readyState is also low.
    if (videoElement.readyState >= HTMLMediaElement.HAVE_FUTURE_DATA) return;
    tryRecover("stalled");
  }

  function handleCanPlay() {
    isReloading = false;
    if (!videoElement) return;
    if (pendingSeekTime !== null) {
      // файл могли заменить на короткий
      if (pendingSeekTime < videoElement.duration - 1) videoElement.currentTime = pendingSeekTime;
      pendingSeekTime = null;
    }
    play("canplay");
  }

  function handleLoadedMetadata() {
    isLoaded = true;
    onLoad?.();
  }

  function handleError(e: Event) {
    isReloading = false;
    const target = e.target as HTMLVideoElement;
    const error = target.error;
    if (error) {
      console.error("Video error:", { code: error.code, message: error.message, src: videoSrc });
      if (error.code === MediaError.MEDIA_ERR_NETWORK) {
        setTimeout(() => tryRecover("network-error"), 1000);
      } else {
        scheduleRetryReset();
      }
    }
  }

  function handleTimeUpdate() {
    if (videoElement) lastTimeUpdate = videoElement.currentTime;
  }

  // Reset all recovery state when the video source changes.
  $effect(() => {
    videoSrc; // tracked dependency
    if (waitingTimeout) {
      clearTimeout(waitingTimeout);
      waitingTimeout = undefined;
    }
    if (retryResetTimeout) {
      clearTimeout(retryResetTimeout);
      retryResetTimeout = undefined;
    }
    retryCount = 0;
    soundBlocked = false;
    lastTimeUpdate = 0;
    isLoaded = false;
    isReloading = false;
    pendingSeekTime = takePosition();
    startStallCheck();
  });

  onDestroy(() => {
    // Cleanup on unmount to prevent memory leaks
    // https://github.com/facebook/react/issues/15583
    // this is a workaround for a bug in js that causes memory leak on video elements
    if (waitingTimeout) clearTimeout(waitingTimeout);
    if (retryResetTimeout) clearTimeout(retryResetTimeout);
    clearTimeout(resumeTimeout);
    destroyed = true;
    if (stallCheckInterval) clearInterval(stallCheckInterval);
    if (videoElement) {
      videoElement.pause();
      videoElement.removeAttribute("src");
      videoElement.load();
      if (globalThis.gc) setTimeout(() => globalThis.gc?.(), 100);
    }
  });

  $effect(() => {
    if (videoElement) {
      videoElement.playbackRate = getPlaybackRate(config.playbackSpeed);
    }
  });
</script>

<video
  bind:this={videoElement}
  id={definition.id}
  class="wallpaper"
  style={getWallpaperStyles(config)}
  src={videoSrc}
  crossOrigin="anonymous"
  controls={false}
  muted={muted || config.muted || soundBlocked}
  autoplay={!paused}
  loop
  playsinline
  disableRemotePlayback
  disablepictureinpicture
  preload="auto"
  onloadedmetadata={handleLoadedMetadata}
  onwaiting={handleWaiting}
  onplaying={handlePlaying}
  onpause={handlePause}
  onstalled={handleStalled}
  oncanplay={handleCanPlay}
  onerror={handleError}
  ontimeupdate={handleTimeUpdate}
>
</video>

<style>
  .wallpaper {
    position: relative;
    width: 100%;
    height: 100%;
  }

  video {
    transform: translateZ(0);
    will-change: transform;
    backface-visibility: hidden;
  }
</style>
