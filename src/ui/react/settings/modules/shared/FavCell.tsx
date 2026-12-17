// Подоконник 6.1.4: карточка набора со звёздочкой «в избранное» в углу
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import cs from "./favorites.module.css";

export function FavCell({ on, onToggle, children }: { on: boolean; onToggle: () => void; children: ReactNode }) {
  const { t } = useTranslation();
  const label = on ? t("podokonnik.fav.remove") : t("podokonnik.fav.add");
  return (
    <div className={cs.cell}>
      {children}
      <button className={cs.star} aria-pressed={on} title={label} aria-label={label} onClick={onToggle}>
        <Icon iconName={on ? "BsStarFill" : "BsStar"} />
      </button>
    </div>
  );
}
