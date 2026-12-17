import { ConfigProvider, theme, type ThemeConfig } from "antd";
import { useEffect } from "react";
import { Widget } from "@seelen-ui/lib";

import { Routing } from "./router.tsx";
import { ThumbnailGeneratorModal } from "./components/ThumbnailGeneratorModal/index.tsx";
import { fxSettings, loadFxSettings } from "./modules/podokonnik/application.ts";

/** цвет акцента по времени года, как в Подоконнике 5.x: зима, весна, лето, осень */
const SEASON_ACCENT = ["#8fd3ff", "#ff9dbb", "#f4c64e", "#ff8a3d"];

function calendarSeason(): number {
  const m = new Date().getMonth() + 1;
  if (m === 12 || m <= 2) return 0;
  if (m <= 5) return 1;
  if (m <= 8) return 2;
  return 3;
}

function themeFor(season: number): ThemeConfig {
  return {
    token: {
      colorPrimary: SEASON_ACCENT[season],
      colorBgBase: "#0f1424",
      colorBgContainer: "#1b2238",
      colorBgElevated: "#222a44",
      colorBorder: "#2d3656",
      colorBorderSecondary: "#2d3656",
      colorText: "#eef1fa",
      colorTextSecondary: "#9aa3c0",
      borderRadius: 10,
      fontSize: 14,
      fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
    },
    algorithm: theme.darkAlgorithm,
  };
}

export function App() {
  useEffect(() => {
    loadFxSettings();
  }, []);

  const mode = fxSettings.value?.seasonMode ?? 4;
  const season = mode >= 0 && mode < 4 ? mode : calendarSeason();

  useEffect(() => {
    document.body.dataset.season = String(season);
    // 6.1.4: окна-вопросы (Modal.confirm) и всплывашки (message) рисуются вне дерева — без этого они были белыми
    const cfg = themeFor(season);
    ConfigProvider.config({ holderRender: (children) => <ConfigProvider theme={cfg}>{children}</ConfigProvider> });
  }, [season]);

  useEffect(() => {
    document.body.dataset.design = localStorage.getItem("pk-design") || "blue";
  }, []);

  useEffect(() => {
    setTimeout(() => {
      let splashscreen = document.getElementById("splashscreen");
      splashscreen?.classList.add("vanish");
      setTimeout(() => splashscreen?.classList.add("hidden"), 300);
    }, 300);

    Widget.self.ready();
  }, []);

  return (
    <ConfigProvider
      componentSize="middle"
      theme={themeFor(season)}
    >
      <Routing />
      <ThumbnailGeneratorModal />
    </ConfigProvider>
  );
}
