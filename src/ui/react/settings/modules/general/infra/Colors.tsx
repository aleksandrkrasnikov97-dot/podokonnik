import { Color, invoke, SeelenCommand } from "@seelen-ui/lib";
import { ColorPicker } from "antd";
import { useTranslation } from "react-i18next";

import { uiColors } from "../../../state/system.ts";

import { SettingsGroup, SettingsOption } from "../../../components/SettingsBox/index.tsx";
import cs from "./index.module.css";
import { useComputed } from "@preact/signals";

export function Colors() {
  const colors = useComputed(() => ({
    accent_light: new Color(uiColors.value.accent_light),
    accent_lighter: new Color(uiColors.value.accent_lighter),
    accent_lightest: new Color(uiColors.value.accent_lightest),
    accent: new Color(uiColors.value.accent),
    accent_dark: new Color(uiColors.value.accent_dark),
    accent_darker: new Color(uiColors.value.accent_darker),
    accent_darkest: new Color(uiColors.value.accent_darkest),
  })).value;

  const { t } = useTranslation();

  return (
    <SettingsGroup>
      <SettingsOption>
        <div>
          <b>{t("general.accent_color")}</b>
          <div style={{ opacity: 0.7, fontSize: "0.85em" }}>{t("general.accent_color_hint")}</div>
        </div>
        {/* Подоконник 6.1.4: цвет наведения и выделения (синий по умолчанию) меняется прямо здесь —
            раньше щелчок только открывал параметры Windows, и его не находили */}
        <ColorPicker
          value={colors.accent.toHexString()}
          disabledAlpha
          showText
          presets={[
            {
              label: t("general.accent_presets"),
              colors: ["#0078d4", "#7a5af8", "#e3008c", "#e81123", "#f7630c", "#ffb900", "#10893e", "#00b7c3", "#8e8cd8", "#69797e"],
            },
          ]}
          onChangeComplete={(c) => {
            invoke(SeelenCommand.SystemSetAccentColor, { color: Color.fromHex(c.toHexString()) }).catch(console.error);
          }}
        />
      </SettingsOption>
      <SettingsOption>
        <span style={{ opacity: 0.8 }}>{t("general.accent_windows")}</span>
        <a
          onClick={() => invoke(SeelenCommand.OpenFile, { path: "ms-settings:colors" }).catch(console.error)}
          style={{ cursor: "pointer" }}
        >
          {t("general.accent_open_windows")}
        </a>
      </SettingsOption>

      <div className={cs.palette}>
        <div style={{ backgroundColor: colors.accent_darkest.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_darker.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_dark.toHexString() }} />
        <div style={{ backgroundColor: colors.accent.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_light.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_lighter.toHexString() }} />
        <div style={{ backgroundColor: colors.accent_lightest.toHexString() }} />
      </div>
    </SettingsGroup>
  );
}
