// Подоконник: Студия — редактор своих живых обоев (слои с параллаксом, слежка за мышкой, частицы, видео), как в 5.x.
// Внутри — редактор на основе Parallax Designer (Robert Hoffmann, MIT), собранный в один HTML (public/pk/studio.html).
// Готовые обои сохраняет и ставит программа.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

import { errText } from "../podokonnik/application.ts";

import cs from "./index.module.css";

export function StudioPage() {
  const { i18n } = useTranslation();
  const frame = useRef<HTMLIFrameElement>(null);

  useEffect(() => {
    const onMsg = async (e: MessageEvent) => {
      if (e.source !== frame.current?.contentWindow || !e.data?.__studio) return;
      const m = e.data.msg;
      if (m?.cmd !== "save") return;
      let reply: { type: string; ok: boolean; error: string };
      try {
        await invoke(SeelenCommand.PodokonnikStudioSave, { data: m });
        reply = { type: "saved", ok: true, error: "" };
      } catch (err) {
        reply = { type: "saved", ok: false, error: `(${errText(err)})` };
      }
      frame.current?.contentWindow?.postMessage({ __studio: 1, msg: reply }, "*");
    };
    window.addEventListener("message", onMsg);
    return () => window.removeEventListener("message", onMsg);
  }, []);

  const lang = i18n.language.startsWith("ru") ? "ru" : "en";
  return (
    <div className={cs.wrap}>
      <iframe ref={frame} className={cs.frame} src={`./pk/studio.html?lang=${lang}`} allow="autoplay; fullscreen" />
    </div>
  );
}
