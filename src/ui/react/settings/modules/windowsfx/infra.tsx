// Подоконник: окна других программ — стекло, прозрачность и анимация появления (как на Mac).
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { PodokonnikWindows } from "@seelen-ui/lib/types";
import { Select } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";

export function WindowsFxPage() {
  const { t } = useTranslation();
  const [s, setS] = useState<PodokonnikWindows | null>(null);

  useEffect(() => {
    invoke(SeelenCommand.PodokonnikWindowsGet).then(setS).catch(() => {});
  }, []);

  if (!s) return null;

  const save = (patch: Partial<PodokonnikWindows>) => {
    const next = { ...s, ...patch };
    setS(next);
    invoke(SeelenCommand.PodokonnikWindowsSet, { settings: next }).catch(() => {});
  };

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
            onChange={(v) => setS({ ...s, opacity: 100 - v })}
            onChangeComplete={(v) => save({ opacity: 100 - v })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.win.dark")} desc={t("podokonnik.win.dark_d")} off={!s.glass}>
          <PkSwitch value={s.darkTitles} onChange={(darkTitles) => save({ darkTitles })} />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.win.anim_h")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.win.anim")} desc={t("podokonnik.win.anim_d")}>
          <PkSeg
            value={s.anim}
            onChange={(anim) => save({ anim })}
            options={[0, 1, 2, 3, 4].map((v) => ({ value: v, label: t(`podokonnik.win.anim_${v}`) }))}
          />
        </PkRow>
        <PkRow title={t("podokonnik.win.speed")} desc={t("podokonnik.win.speed_d")} off={s.anim === 0}>
          <PkRange
            value={s.animMs}
            min={120}
            max={700}
            unit={t("podokonnik.win.ms")}
            onChange={(animMs) => setS({ ...s, animMs })}
            onChangeComplete={(animMs) => save({ animMs })}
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
