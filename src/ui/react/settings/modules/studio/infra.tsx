// Подоконник: Студия — редактор своих живых обоев (слои с параллаксом, слежка за мышкой, частицы, видео), как в 5.x.
// Открывается своим большим окном (public/pk/studio.html, на основе Parallax Designer — Robert Hoffmann, MIT);
// готовые обои сохраняет и ставит программа.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Button } from "antd";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkRow } from "../../components/pk/index.tsx";

const open = () => invoke(SeelenCommand.PodokonnikStudioOpen).catch(() => {});

export function StudioPage() {
  const { t } = useTranslation();
  useEffect(() => {
    open();
  }, []);
  return (
    <>
      <PkGroup>
        <PkRow title={t("podokonnik.studio.opened")} desc={t("podokonnik.studio.opened_d")}>
          <Button type="primary" onClick={open}>
            <Icon iconName="TbBrush" /> {t("podokonnik.studio.open")}
          </Button>
        </PkRow>
      </PkGroup>
    </>
  );
}
