import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { ResourceText } from "libs/ui/react/components/ResourceText/index.tsx";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { Button } from "antd";
import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { useLocation, useNavigate, useSearchParams } from "react-router";

import { RouteExtraInfo } from "./ExtraInfo.tsx";
import { UpdateButton } from "./UpdateButton.tsx";
import cs from "./index.module.css";
import { useSearchEntries } from "../navigation/entries.tsx";
import { themes as themeList, widgets as widgetList } from "../../state/resources.ts";
import { hasChanges, needRestart, restoreToLastSaved, saveSettings } from "../../state/mod.ts";

/** верхняя полоса справа, как в 5.x: поиск настроек, сохранение изменений, свернуть/закрыть */
export const Header = () => {
  const { t } = useTranslation();

  const save = async () => {
    await saveSettings();
    if (needRestart.value) {
      await invoke(SeelenCommand.AppRestart);
    }
  };

  return (
    <div className={cs.topbar}>
      <Find />
      <UpdateButton />
      {hasChanges.value && (
        <>
          <Button onClick={restoreToLastSaved}>{t("cancel")}</Button>
          <Button type="primary" onClick={save}>
            {needRestart.value ? t("save_and_restart") : t("save")}
          </Button>
        </>
      )}
      <button className={cs.winBtn} title={t("podokonnik.menu.minimize")} onClick={() => getCurrentWebviewWindow().minimize()}>
        <Icon iconName="VscChromeMinimize" />
      </button>
      <button
        className={cs.winBtn}
        data-close=""
        title={t("close")}
        onClick={() => getCurrentWebviewWindow().close()}
      >
        <Icon iconName="VscChromeClose" />
      </button>
    </div>
  );
};

/** поиск «Найти настройку» — как в 5.x: список совпадений, клик — переход в раздел */
function Find() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const entries = useSearchEntries();
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);

  const query = q.trim().toLowerCase();
  const found = query
    ? entries.filter((e) => `${e.label} ${e.desc} ${e.words ?? ""}`.toLowerCase().includes(query)).slice(0, 8)
    : [];

  const go = (i: number) => {
    const e = found[i];
    if (!e) return;
    navigate(e.route);
    setQ("");
  };

  return (
    <div className={cs.find}>
      <Icon iconName="IoSearch" />
      <input
        type="search"
        value={q}
        placeholder={t("podokonnik.nav.search")}
        onInput={(e) => {
          setQ((e.target as HTMLInputElement).value);
          setSel(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") setSel((s) => Math.min(s + 1, found.length - 1));
          if (e.key === "ArrowUp") setSel((s) => Math.max(s - 1, 0));
          if (e.key === "Enter") go(sel);
          if (e.key === "Escape") setQ("");
        }}
      />
      {query && (
        <div className={cs.findRes}>
          {found.length
            ? found.map((e, i) => (
              <button key={e.key} className={cs.findItem} data-sel={i === sel ? "" : undefined} onClick={() => go(i)}>
                <b>{e.label}</b>
                {e.desc && <small>{e.desc}</small>}
              </button>
            ))
            : <div className={cs.findEmpty}>{t("podokonnik.nav.nothing")}</div>}
        </div>
      )}
    </div>
  );
}

/** заголовок страницы и пояснение под ним (как «Эффекты — Что падает с неба…» в 5.x) */
export function PageTitle() {
  const location = useLocation();
  const [searchParams] = useSearchParams();
  const { t } = useTranslation();

  if (location.pathname === "/") {
    return null;
  }

  const parts = location.pathname.split("/").filter(Boolean);
  let label: React.ReactNode;
  let leadKey = parts[0] ?? "";

  if (parts[0] === "widget") {
    const id = searchParams.get("id");
    const widget = widgetList.value.find((w) => w.id === id);
    label = widget ? <ResourceText text={widget.metadata.displayName} /> : id;
    leadKey = `widget_${(id?.split("/").pop() ?? "").replace(/-/g, "_")}`;
  } else if (parts[0] === "theme") {
    const id = searchParams.get("id");
    const theme = themeList.value.find((x) => x.id === id);
    label = theme ? <ResourceText text={theme.metadata.displayName} /> : id;
  } else if (parts[0] === "general") {
    label = t("podokonnik.menu.settings");
  } else if (parts[0] === "effects") {
    label = t("podokonnik.menu.effects");
  } else if (parts[0] === "look") {
    label = t("podokonnik.menu.look");
  } else if (parts[0] === "wallpapers") {
    label = t("podokonnik.menu.wallpapers");
  } else if (parts[0] === "icons") {
    label = t("podokonnik.menu.icons");
  } else if (parts[0] === "studio") {
    label = t("podokonnik.menu.studio");
  } else if (parts[0] === "pet") {
    label = t("podokonnik.menu.pet");
  } else if (parts[0] === "desk") {
    label = t("podokonnik.menu.desk");
  } else if (parts[0] === "music") {
    label = t("podokonnik.menu.music");
  } else if (parts[0] === "cursors") {
    label = t("podokonnik.menu.cursors");
  } else if (parts[0] === "windows") {
    label = t("podokonnik.menu.windows");
  } else if (parts[0] === "overview") {
    label = t("podokonnik.menu.overview");
  } else if (parts[0] === "vpn") {
    label = t("podokonnik.menu.vpn");
  } else {
    label = t(`header.labels.${parts[parts.length - 1] === "config" ? "wallpaper" : parts[0]}`);
  }

  const lead = t(`podokonnik.lead.${leadKey}`, { defaultValue: "" });
  const ExtraInfo = RouteExtraInfo[location.pathname];

  return (
    <div className={cs.pageTitle}>
      <h1>
        {label}
        {ExtraInfo && <ExtraInfo />}
      </h1>
      {lead && <p>{lead}</p>}
    </div>
  );
}
