// Подоконник: окна других программ — стекло, прозрачность и анимация появления (как на Mac).
import { ColorPicker, Select } from "antd";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";
import { saveWin as save, showWin, winSettings } from "./store.ts";

export function WindowsFxPage() {
  const { t } = useTranslation();
  const s = winSettings.value;

  if (!s) return null;

  return (
    <>
      <PkH2>{t("podokonnik.win.glass_h")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.win.glass")} desc={t("podokonnik.win.glass_d")}>
          <PkSwitch value={s.glass} onChange={(glass) => save({ glass })} />
        </PkRow>
        <PkRow title={t("podokonnik.win.effect")} desc={t("podokonnik.win.effect_d")} off={!s.glass}>
          <PkSeg
            value={s.effect}
            onChange={(effect) => save({ effect })}
            options={[
              { value: 0, label: t("podokonnik.win.eff_0") },
              { value: 4, label: t("podokonnik.win.eff_4") },
              { value: 1, label: t("podokonnik.win.eff_1") },
              { value: 2, label: t("podokonnik.win.eff_2") },
              { value: 3, label: t("podokonnik.win.eff_3") },
            ]}
          />
        </PkRow>
        <PkRow title={t("podokonnik.win.opacity")} desc={t("podokonnik.win.opacity_d")} off={!s.glass}>
          <PkRange
            value={100 - s.opacity}
            min={0}
            max={60}
            onChange={(v) => showWin({ opacity: 100 - v })}
            onChangeComplete={(v) => save({ opacity: 100 - v })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.win.dark")} desc={t("podokonnik.win.dark_d")} off={!s.glass}>
          <PkSwitch value={s.darkTitles} onChange={(darkTitles) => save({ darkTitles })} />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.win.sel_h")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.win.sel")} desc={t("podokonnik.win.sel_d")}>
          <PkSeg
            value={s.selColor ? 1 : 0}
            onChange={(v) => save({ selColor: v ? (s.selColor || "#ff6aa8") : "" })}
            options={[
              { value: 0, label: t("podokonnik.win.sel_win") },
              { value: 1, label: t("podokonnik.win.sel_own") },
            ]}
          />
          {s.selColor && (
            <ColorPicker
              value={s.selColor}
              disabledAlpha
              onChangeComplete={(c) => save({ selColor: c.toHexString().slice(0, 7) })}
            />
          )}
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.win.motion_h")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.win.wobbly")} desc={t("podokonnik.win.wobbly_d")}>
          <PkSeg
            value={s.wobbly}
            onChange={(wobbly) => save({ wobbly })}
            options={[
              { value: 0, label: t("podokonnik.win.wobbly_0") },
              { value: 1, label: t("podokonnik.win.wobbly_1") },
              { value: 2, label: t("podokonnik.win.wobbly_2") },
            ]}
          />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.win.more")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.win.exclude")} desc={t("podokonnik.win.exclude_d")}>
          <Select
            mode="tags"
            style={{ minWidth: 260 }}
            value={s.exclude}
            placeholder="game.exe"
            tokenSeparators={[",", " "]}
            onChange={(exclude: string[]) => save({ exclude: exclude.map((x) => x.trim().toLowerCase()).filter(Boolean) })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.win.credits")} desc={t("podokonnik.win.credits_d")} />
      </PkGroup>
    </>
  );
}
