import type { Wallpaper, WallpaperInstanceSettings } from "@seelen-ui/lib/types";

export interface BaseProps {
  definition?: Wallpaper;
  config?: WallpaperInstanceSettings;
  onLoad?: () => void;
  out?: boolean;

  muted?: boolean;
  paused?: boolean;
  /** Подоконник 6.1.4: обоев совсем не видно (игра, окно на весь экран) — можно отдать их память */
  hidden?: boolean;
  /** Подоконник 6.1.4: сила слежения за мышью (параллакс сцен и обоев из Студии), 0…2, по умолчанию 1 */
  mouseFollow?: number;
  pausedMessage?: string;
  /** Use the thumbnail of the wallpaper instead of the video */
  static?: boolean;
}

export interface DefinedWallProps extends BaseProps {
  definition: Wallpaper;
  config: WallpaperInstanceSettings;
}
