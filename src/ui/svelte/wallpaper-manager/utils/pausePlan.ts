import { calculateMonitorCoverage, type Rect } from "./monitorCoverage.ts";

type Mode = "Disabled" | "Minimal" | "Extreme";

export interface PowerInfo {
  powerMode: string;
  /** есть ли батарея */
  hasBattery: boolean;
  acLineStatus: number;
  config: { default: string; onBattery: string; onEnergySaver: string };
}

export interface PauseInput {
  monitors: { id: string; rect: Rect }[];
  windows: { monitor: string; rect: Rect }[];
  threshold: number;
  /** общий режим программы: игра на любом экране тоже делает его «Extreme» */
  performanceMode: string;
  power: PowerInfo;
  focused: { isFullscreened: boolean; monitor?: string | null };
}

export interface PausePlan {
  /** обои стоят на паузе */
  paused: Set<string>;
  /** экран закрыт целиком: картинку никто не видит, память обоев можно отдать */
  hidden: Set<string>;
}

/** Режим экономии только из-за питания, без игр (то же правило, что в performance.rs) */
export function powerSavingMode({ powerMode, hasBattery, acLineStatus, config }: PowerInfo): Mode {
  if (powerMode === "BatterySaver" || powerMode === "BetterBattery") return config.onEnergySaver as Mode;
  if (hasBattery && acLineStatus !== 1) return config.onBattery as Mode;
  return config.default as Mode;
}

/**
 * Подоконник 6.1.4: игра на весь экран останавливала обои на всех мониторах, а сцены после 45 секунд паузы ещё
 * и отдавали память — на втором экране обои пропадали. Теперь игра трогает только свой монитор, а память отдаётся
 * лишь там, где обоев правда не видно.
 */
export function planPause(input: PauseInput): PausePlan {
  const { monitors, windows, threshold, focused } = input;
  const paused = new Set<string>();
  const hidden = new Set<string>();

  for (const { id, rect } of monitors) {
    const coverage = calculateMonitorCoverage(rect, windows.filter((w) => w.monitor === id).map((w) => w.rect));
    const fullscreen = focused.isFullscreened && (focused.monitor === id || monitors.length === 1);
    if (fullscreen || coverage > threshold) paused.add(id);
    if (fullscreen || coverage > 0.995) hidden.add(id);
  }

  const everywhere = monitors.length > 1 ? powerSavingMode(input.power) : input.performanceMode;
  if (everywhere !== "Disabled") {
    for (const { id } of monitors) paused.add(id);
  }
  return { paused, hidden };
}
