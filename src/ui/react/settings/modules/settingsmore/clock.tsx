// Подоконник 6.1.4: «другой формат часов» — готовые форматы с примером на текущем языке и «Свой».
// Один формат на верхнюю панель и часы на доке (на доке — в две строки: время и дата).
import { CLOCK_PRESETS, FACTORY_FORMAT } from "libs/ui/svelte/utils/clockFormat.ts";
import { loadMomentLocale, momentLocaleOf } from "libs/ui/svelte/utils/momentLocale.ts";
import { Input, Select } from "antd";
import moment from "moment";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkRow } from "../../components/pk/index.tsx";
import { getDateFormat, getLanguage, setDateFormat } from "../general/application.ts";

const CUSTOM = "__custom";

export function ClockFormatRow() {
  const { t, i18n } = useTranslation();
  const fmt = getDateFormat();
  const known = (CLOCK_PRESETS as readonly string[]).includes(fmt) || fmt === FACTORY_FORMAT;
  const [custom, setCustom] = useState(!known);
  const lang = getLanguage() || i18n.language || "ru";
  const [, setLoadedLang] = useState("");
  useEffect(() => {
    loadMomentLocale(lang).then(() => setLoadedLang(lang));
  }, [lang]);
  const sample = (f: string) => moment().locale(momentLocaleOf(lang)).format(f);

  const options = [
    ...CLOCK_PRESETS.map((p) => ({ value: p, label: sample(p) })),
    { value: FACTORY_FORMAT, label: `${sample(FACTORY_FORMAT)} · ${t("podokonnik.set.clock_factory")}` },
    { value: CUSTOM, label: t("podokonnik.set.clock_custom") },
  ];

  return (
    <PkRow title={t("podokonnik.set.clock")} desc={t("podokonnik.set.clock_d")}>
      <div style={{ display: "flex", flexDirection: "column", gap: 6, alignItems: "flex-end" }}>
        <Select
          style={{ width: 260 }}
          value={custom ? CUSTOM : fmt}
          options={options}
          onSelect={(v: string) => {
            if (v === CUSTOM) {
              setCustom(true);
              return;
            }
            setCustom(false);
            setDateFormat(v);
          }}
        />
        {custom && (
          <Input
            style={{ width: 260 }}
            placeholder="ddd D MMM, HH:mm"
            value={fmt}
            onChange={(e) => setDateFormat(e.currentTarget.value)}
            suffix={<span style={{ color: "var(--pk-muted)" }}>{sample(fmt)}</span>}
          />
        )}
      </div>
    </PkRow>
  );
}
