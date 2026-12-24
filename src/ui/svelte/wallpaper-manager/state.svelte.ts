import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
import type { Wallpaper } from "@seelen-ui/lib/types";
import { locale } from "./i18n/index.ts";
import { untrack } from "svelte";
import { planPause } from "./utils/pausePlan.ts";
import {
  batteries,
  focused,
  interactables,
  performanceMode,
  players,
  powerMode,
  powerStatus,
  settings as _settings,
  virtualDesktops,
  wallpapers,
} from "./getters.svelte.ts";
import WallpaperState from "libs/ui/svelte/components/Wallpaper/state.svelte.ts";
import { rootEffectAsync } from "libs/ui/svelte/utils/RootEffect.svelte.ts";
import { monitors } from "libs/ui/svelte/runes/monitors.svelte.ts";

const settings = $derived.by(() => ({
  ..._settings.value.byWidget["@seelen/wallpaper-manager"],
  byWallpaper: _settings.value.byWallpaper,
  byMonitor: _settings.value.monitorsV3,
}));

$effect.root(() => {
  $effect(() => {
    locale.set(_settings.value.language);
  });

  $effect(() => {
    WallpaperState.player = players.value.find((p) => p.default) || null;
  });
});

// Подоконник: обои больше не встают на паузу, если 3 минуты не трогать мышь — их для того и ставят,
// чтобы смотреть (в 5.x паузы от простоя не было). Когда компьютер заблокирован, обоями занимается сама программа.

const muted = $derived(!["Progman", "SysListView32"].includes(focused.value.class));

// how long a monitor must stay uncovered before actually unpausing, to avoid
// pause/unpause flicker during fast window rearrangements (e.g. workspace switch)
const UNPAUSE_DEBOUNCE_MS = 400;

const pausePlan = $derived.by(() =>
  planPause({
    monitors: monitors.all,
    windows: interactables.value
      .filter((w) => !w.isIconic && w.rect != null)
      .map((w) => ({ monitor: w.monitor, rect: w.rect! })),
    threshold: settings.coveragePauseThreshold,
    performanceMode: performanceMode.value,
    power: {
      powerMode: powerMode.value,
      hasBattery: batteries.value.length > 0,
      acLineStatus: powerStatus.value.acLineStatus,
      config: _settings.value.performanceMode,
    },
    focused: focused.value,
  })
);
const desiredPausedMonitors = $derived(pausePlan.paused);

let pausedMonitors = $state<Set<string>>(new Set());
const unpauseTimers = new Map<string, ReturnType<typeof setTimeout>>();

$effect.root(() => {
  $effect(() => {
    const desired = desiredPausedMonitors;

    untrack(() => {
      // covered monitors pause immediately, and cancel any pending unpause
      for (const monitorId of desired) {
        const timer = unpauseTimers.get(monitorId);
        if (timer) {
          clearTimeout(timer);
          unpauseTimers.delete(monitorId);
        }
        if (!pausedMonitors.has(monitorId)) {
          pausedMonitors = new Set(pausedMonitors).add(monitorId);
        }
      }

      // monitors no longer covered wait a bit before actually unpausing
      for (const monitorId of pausedMonitors) {
        if (desired.has(monitorId) || unpauseTimers.has(monitorId)) continue;
        unpauseTimers.set(
          monitorId,
          setTimeout(() => {
            unpauseTimers.delete(monitorId);
            pausedMonitors = new Set([...pausedMonitors].filter((id) => id !== monitorId));
          }, UNPAUSE_DEBOUNCE_MS),
        );
      }
    });
  });
});

class State {
  get settings() {
    return settings;
  }
  get virtualDesktops() {
    return virtualDesktops.value;
  }
  get wallpapers() {
    return wallpapers.value;
  }
  get performanceMode() {
    return performanceMode.value;
  }
  /** Подоконник 6.1.4: сила слежения обоев за мышью, 0…2 */
  get mouseFollow() {
    return Math.max(0, Math.min(200, settings.mouseFollow ?? 100)) / 100;
  }
  get muted() {
    return muted;
  }
  /** `extended` — одни обои на все мониторы: стоят, только когда закрыты все */
  isPaused(monitorId: string, extended = false): boolean {
    return extended ? monitors.all.every((m) => pausedMonitors.has(m.id)) : pausedMonitors.has(monitorId);
  }
  /** обои на паузе и их совсем не видно */
  isHidden(monitorId: string, extended = false): boolean {
    const { hidden } = pausePlan;
    return this.isPaused(monitorId, extended) &&
      (extended ? monitors.all.every((m) => hidden.has(m.id)) : hidden.has(monitorId));
  }
  get players() {
    return players.value;
  }

  findWallpaper(wallpaperId: string | null | undefined): Wallpaper | undefined {
    if (!wallpaperId) return undefined;
    return this.wallpapers.find((w) => w.id === wallpaperId);
  }
}

// wait for initial positioning before ready;
Widget.self.preReadyTasks.push(
  rootEffectAsync(() => {
    monitors.desktopRect;
    return invoke(SeelenCommand.SetAsWallpaper);
  }),
);

export const gState = new State();
