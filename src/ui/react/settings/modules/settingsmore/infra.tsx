// Подоконник 6.0.8: заставка Windows и облегчение видео — про обои, поэтому живут на странице «Живые обои»
// (раньше были в «Настройках»). Вход в «Студию» — кнопка «Создать свои обои» вверху страницы.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { PodokonnikSaver } from "@seelen-ui/lib/types";
import { Button, Select } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRow, PkSwitch } from "../../components/pk/index.tsx";

/** Подоконник 6.1.4: заставку не находили (жили только в «Живых обоях») — те же строки есть и в «Настройках». */
export function SaverRows() {
  const { t } = useTranslation();
  const [saver, setSaver] = useState<PodokonnikSaver | null>(null);
  useEffect(() => {
    invoke(SeelenCommand.PodokonnikSaverGet).then(setSaver).catch(() => {});
  }, []);
  const setSaverOn = async (on: boolean, minutes: number) => {
    try {
      await invoke(SeelenCommand.PodokonnikSaverSet, { on, minutes });
    } catch {
      // ничего: покажем, что на самом деле
    }
    invoke(SeelenCommand.PodokonnikSaverGet).then(setSaver).catch(() => {});
  };
  return (
    <>
      {saver && (
        <PkRow title={t("podokonnik.app.saver")} desc={t("podokonnik.app.saver_d")}>
          <PkSwitch value={saver.on} onChange={(on) => setSaverOn(on, saver.minutes)} />
        </PkRow>
      )}
      {saver?.on && (
        <PkRow title={t("podokonnik.app.saver_min")} desc={t("podokonnik.app.saver_min_d")}>
          <Select
            value={saver.minutes}
            popupMatchSelectWidth={false}
            options={[1, 3, 5, 10, 15, 20, 30, 45, 60].map((m) => ({ value: m, label: t("podokonnik.app.min", { n: m }) }))}
            onChange={(m: number) => setSaverOn(true, m)}
          />
          <Button onClick={() => invoke(SeelenCommand.PodokonnikSaverTest)}>{t("podokonnik.app.saver_test")}</Button>
        </PkRow>
      )}
    </>
  );
}

export function WallpaperExtras() {
  const { t } = useTranslation();
  const [vlite, setVlite] = useState<boolean | null>(null);
  useEffect(() => {
    invoke(SeelenCommand.PodokonnikVideoLiteGet).then(setVlite).catch(() => {});
  }, []);
  return (
    <>
      <PkH2>{t("podokonnik.set.wp_more")}</PkH2>
      <PkGroup>
        {vlite !== null && (
          <PkRow title={t("podokonnik.app.vlite")} desc={t("podokonnik.app.vlite_d")}>
            <PkSwitch
              value={vlite}
              onChange={(on) => {
                setVlite(on);
                invoke(SeelenCommand.PodokonnikVideoLiteSet, { on }).catch(() => {});
              }}
            />
          </PkRow>
        )}
        <SaverRows />
      </PkGroup>
    </>
  );
}
