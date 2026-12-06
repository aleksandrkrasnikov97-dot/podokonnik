import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Fragment, memo } from "react";
import { useTranslation } from "react-i18next";
import { NavLink, useLocation } from "react-router";

import { cx } from "../../modules/shared/utils/app.ts";

import { type NavEntry, useMainEntries, useSettingsEntry } from "./entries.tsx";
import cs from "./index.module.css";

const DONATE_URL = "https://www.donationalerts.com/r/aleshikat";
const TELEGRAM_URL = "https://t.me/KrasnenkiySasha";

/** меню слева — как в Подоконнике 5.x */
export const Navigation = memo(() => {
  const { t } = useTranslation();
  const location = useLocation();
  const main = useMainEntries();
  const settings = useSettingsEntry();

  const isActive = (e: NavEntry) => {
    const here = location.pathname + location.search;
    if (e.route === "/") return location.pathname === "/";
    if (e.route.includes("?")) return here === e.route;
    return location.pathname.startsWith(e.route);
  };

  return (
    <nav className={cs.navigation}>
      <div className={cs.brand}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round">
          <rect x="3.5" y="3.5" width="17" height="14" rx="2" />
          <path d="M12 3.5v14M3.5 10.5h17M2 20.5h20" strokeLinecap="round" />
        </svg>
        <b>{t("podokonnik.app_name")}</b>
      </div>

      {main.map((e) => (
        <Fragment key={e.key}>
          {e.group && <div className={cs.group}>{e.group}</div>}
          <Item entry={e} active={isActive(e)} />
        </Fragment>
      ))}

      <div className={cs.spacer} />

      <a className={cx(cs.item, cs.support)} href={DONATE_URL} target="_blank">
        <Icon iconName="FaHeart" />
        <span className={cs.label}>{t("podokonnik.menu.support")}</span>
      </a>
      <a className={cx(cs.item, cs.telegram)} href={TELEGRAM_URL} target="_blank">
        <Icon iconName="FaTelegramPlane" />
        <span className={cs.label}>{t("podokonnik.menu.telegram")}</span>
      </a>
      <div className={cs.separator} />
      <Item entry={settings} active={isActive(settings)} />
    </nav>
  );
});

const Item = ({ entry, active }: { entry: NavEntry; active: boolean }) => (
  <NavLink to={entry.route} className={cx(cs.item, { [cs.active!]: active })}>
    {entry.icon}
    <span className={cs.label}>
      {entry.label}
      {entry.desc && <small>{entry.desc}</small>}
    </span>
  </NavLink>
);
