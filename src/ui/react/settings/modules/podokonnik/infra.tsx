import { Select, Slider, Switch } from "antd";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import { fxSettings, loadFxSettings, patchFxSettings } from "./application.ts";

import { SettingsGroup, SettingsOption, SettingsSubGroup } from "../../components/SettingsBox/index.tsx";

export function PodokonnikEffects() {
  const { t } = useTranslation();

  useEffect(() => {
    loadFxSettings();
  }, []);

  const s = fxSettings.value;
  if (!s) return null;

  const seasonOptions = [4, 0, 1, 2, 3].map((v) => ({ value: v, label: t(`podokonnik.season.${v}`) }));
  const rainOptions = [0, 1, 2].map((v) => ({ value: v, label: t(`podokonnik.rain.${v}`) }));
  const fireflyOptions = [0, 1, 2].map((v) => ({ value: v, label: t(`podokonnik.fireflies.${v}`) }));
  const fpsOptions = [20, 30, 60, 90, 120, 144].map((v) => ({ value: v, label: `${v}` }));

  return (
    <>
      <SettingsGroup>
        <SettingsOption
          label={<b>{t("podokonnik.enabled")}</b>}
          description={t("podokonnik.enabled_description")}
          action={<Switch checked={s.enabled} onChange={(enabled) => patchFxSettings({ enabled })} />}
        />
      </SettingsGroup>

      <SettingsGroup>
        <SettingsSubGroup label={t("podokonnik.weather")}>
          <SettingsOption
            label={t("podokonnik.season_mode")}
            action={
              <Select
                style={{ width: 180 }}
                value={s.seasonMode}
                options={seasonOptions}
                onChange={(seasonMode) => patchFxSettings({ seasonMode })}
              />
            }
          />
          <SettingsOption
            label={t("podokonnik.intensity")}
            action={
              <Slider
                style={{ width: 180 }}
                min={0}
                max={100}
                value={s.intensity}
                onChange={(intensity) => patchFxSettings({ intensity })}
              />
            }
          />
          <SettingsOption
            label={t("podokonnik.wind")}
            action={
              <Slider
                style={{ width: 180 }}
                min={0}
                max={100}
                value={s.wind}
                onChange={(wind) => patchFxSettings({ wind })}
              />
            }
          />
          <SettingsOption
            label={t("podokonnik.rain_mode")}
            action={
              <Select
                style={{ width: 180 }}
                value={s.rainMode}
                options={rainOptions}
                onChange={(rainMode) => patchFxSettings({ rainMode })}
              />
            }
          />
        </SettingsSubGroup>
      </SettingsGroup>

      <SettingsGroup>
        <SettingsSubGroup label={t("podokonnik.caps")}>
          <SettingsOption
            label={t("podokonnik.caps_windows")}
            action={<Switch checked={s.capsWindows} onChange={(capsWindows) => patchFxSettings({ capsWindows })} />}
          />
          <SettingsOption
            label={t("podokonnik.caps_taskbar")}
            action={<Switch checked={s.capsTaskbar} onChange={(capsTaskbar) => patchFxSettings({ capsTaskbar })} />}
          />
        </SettingsSubGroup>
      </SettingsGroup>

      <SettingsGroup>
        <SettingsSubGroup label={t("podokonnik.life")}>
          <SettingsOption
            label={t("podokonnik.critters")}
            action={<Switch checked={s.critters} onChange={(critters) => patchFxSettings({ critters })} />}
          />
          <SettingsOption
            label={t("podokonnik.fireflies_label")}
            action={
              <Select
                style={{ width: 180 }}
                value={s.fireflies}
                options={fireflyOptions}
                onChange={(fireflies) => patchFxSettings({ fireflies })}
              />
            }
          />
        </SettingsSubGroup>
      </SettingsGroup>

      <SettingsGroup>
        <SettingsSubGroup label={t("podokonnik.performance")}>
          <SettingsOption
            label={t("podokonnik.hide_fullscreen")}
            action={
              <Switch checked={s.hideFullscreen} onChange={(hideFullscreen) => patchFxSettings({ hideFullscreen })} />
            }
          />
          <SettingsOption
            label={t("podokonnik.hide_maximized")}
            action={
              <Switch checked={s.hideMaximized} onChange={(hideMaximized) => patchFxSettings({ hideMaximized })} />
            }
          />
          <SettingsOption
            label={t("podokonnik.bg_only")}
            action={<Switch checked={s.bgOnly} onChange={(bgOnly) => patchFxSettings({ bgOnly })} />}
          />
          <SettingsOption
            label={t("podokonnik.fps")}
            action={
              <Select
                style={{ width: 180 }}
                value={s.fps}
                options={fpsOptions}
                onChange={(fps) => patchFxSettings({ fps })}
              />
            }
          />
        </SettingsSubGroup>
      </SettingsGroup>
    </>
  );
}
