// Подоконник: «Питомец» как в 5.x — конструктор (вид, тело, мордочка, уши, хвост, глаза, узор, украшение),
// цвета, характер, размер, домик. Живой предпросмотр рисует тот же атлас, что и программа (public/pk/petdraw.js).
import type { PodokonnikPetCfg } from "@seelen-ui/lib/types";
import { Button, Input } from "antd";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { fxSettings, loadFxSettings, patchFxSettings } from "../podokonnik/application.ts";
import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";

import cs from "./index.module.css";

declare global {
  interface Window {
    drawPetPreview?: (ctx: CanvasRenderingContext2D, cfg: any, st: any, x: number, y: number, zoom: number) => void;
    petAtlasReady?: () => boolean;
  }
}

const hex = (n: number) => "#" + (n & 0xffffff).toString(16).padStart(6, "0");
const num = (h: string) => parseInt(h.slice(1), 16) || 0;

type Preset = [string, Partial<PodokonnikPetCfg>];
const PRESETS: Preset[] = [
  ["ginger", { kind: 0, body: 0, face: 0, ears: 0, tail: 0, eyes: 0, pattern: 1, c1: 0xe88e3e, c2: 0xc46224, c3: 0x282828 }],
  ["grey", { kind: 0, body: 0, face: 0, ears: 0, tail: 0, eyes: 0, pattern: 0, c1: 0x96989f, c2: 0x70727e, c3: 0xe8b33c }],
  ["black", { kind: 0, body: 0, face: 0, ears: 0, tail: 0, eyes: 0, pattern: 0, c1: 0x302e34, c2: 0x1e1c22, c3: 0x8cdc5a }],
  ["white", { kind: 0, body: 1, face: 0, ears: 0, tail: 1, eyes: 1, pattern: 0, c1: 0xf4f2ee, c2: 0xd6d2cc, c3: 0x4a90d8 }],
  ["corgi", { kind: 0, body: 3, face: 1, ears: 2, tail: 2, eyes: 0, pattern: 4, c1: 0xe2903c, c2: 0xfbf6ee, c3: 0x3a2a20 }],
  ["dalmatian", { kind: 0, body: 0, face: 1, ears: 1, tail: 0, eyes: 0, pattern: 2, c1: 0xf6f4f0, c2: 0x2a2a2e, c3: 0x3a2a20 }],
  ["husky", { kind: 0, body: 0, face: 1, ears: 0, tail: 3, eyes: 1, pattern: 4, c1: 0x7d8590, c2: 0xf4f4f4, c3: 0x4a90d8 }],
  ["fox", { kind: 0, body: 2, face: 2, ears: 2, tail: 1, eyes: 0, pattern: 4, c1: 0xe6702a, c2: 0xfbf6ee, c3: 0x2a2020 }],
  ["rabbit", { kind: 0, body: 3, face: 0, ears: 3, tail: 2, eyes: 1, pattern: 4, c1: 0xe1d7cd, c2: 0xfbf8f4, c3: 0x3a2a2a }],
  ["bear", { kind: 0, body: 3, face: 3, ears: 4, tail: 4, eyes: 3, pattern: 4, c1: 0x8c5f3c, c2: 0xd2a878, c3: 0x222222 }],
  // 6.1.4: ещё питомцы
  ["hamster", { kind: 0, body: 3, face: 3, ears: 4, tail: 4, eyes: 3, pattern: 4, c1: 0xd9a35c, c2: 0xfbf3e4, c3: 0x222222 }],
  ["siamese", { kind: 0, body: 2, face: 0, ears: 2, tail: 0, eyes: 1, pattern: 3, c1: 0xefe2cc, c2: 0x5a4032, c3: 0x4a90d8 }],
  ["raccoon", { kind: 0, body: 0, face: 2, ears: 4, tail: 1, eyes: 0, pattern: 1, c1: 0x8a8c92, c2: 0x3a3a40, c3: 0x222222 }],
  ["shiba", { kind: 0, body: 0, face: 1, ears: 0, tail: 3, eyes: 0, pattern: 4, c1: 0xd8893c, c2: 0xfbf2e2, c3: 0x2a2018 }],
  ["bullfinch", { kind: 1, c1: 0x696e80, c2: 0xe4523a, c3: 0x1e1e24 }],
  ["tit", { kind: 1, c1: 0x6e8250, c2: 0xf5d23c, c3: 0x1e1e24 }],
  ["sparrow", { kind: 1, c1: 0x8c6946, c2: 0xd2c3aa, c3: 0x785a3c }],
  ["budgie", { kind: 1, c1: 0x6ec85a, c2: 0xc8e65a, c3: 0xf5e150 }],
  ["canary", { kind: 1, c1: 0xf2d23c, c2: 0xf8e67a, c3: 0xe89a3a }],
  ["robin", { kind: 1, c1: 0x7a6a58, c2: 0xe8763a, c3: 0x2a2420 }],
];

const OPTS: { k: keyof PodokonnikPetCfg; n: number; beast?: boolean; bird?: number[] }[] = [
  { k: "kind", n: 2 },
  { k: "body", n: 4, beast: true },
  { k: "face", n: 4, beast: true },
  { k: "ears", n: 5, beast: true },
  { k: "tail", n: 5, beast: true },
  { k: "eyes", n: 4, beast: true },
  { k: "pattern", n: 5, beast: true },
  { k: "acc", n: 6, bird: [0, 1, 3, 5] },
];

const SW_FUR = ["#e88e3e", "#c46224", "#f4f2ee", "#96989f", "#302e34", "#8c5f3c", "#d2a878", "#e6702a", "#fbf6ee", "#2a2a2e"];
const SW_EYE = ["#282828", "#8cdc5a", "#4a90d8", "#e8b33c", "#8c5f3c", "#c060d0"];
const SW_ACC = ["#d63440", "#3a78d8", "#f6c440", "#4cb860", "#e86aa8", "#7a52d0", "#fbf6ee"];
const SW_BIRD = ["#696e80", "#e4523a", "#1e1e24", "#6e8250", "#f5d23c", "#8c6946", "#d2c3aa", "#6ec85a", "#c8e65a", "#5aa0e8"];

function loadScript(src: string) {
  return new Promise<void>((res) => {
    if (document.querySelector(`script[data-pk="${src}"]`)) return res();
    const s = document.createElement("script");
    s.src = src;
    s.dataset.pk = src;
    s.onload = () => res();
    s.onerror = () => res();
    document.head.appendChild(s);
  });
}

function Preview({ cfg, pose, name }: { cfg: PodokonnikPetCfg; pose: string; name: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const cfgRef = useRef(cfg);
  cfgRef.current = cfg;
  const poseRef = useRef(pose);
  poseRef.current = pose;
  useEffect(() => {
    let stop = false;
    let raf = 0;
    (async () => {
      await loadScript("./pk/petatlas-meta.js");
      await loadScript("./pk/petdraw.js");
      const t0 = performance.now();
      const tick = () => {
        if (stop) return;
        const c = ref.current;
        const ctx = c?.getContext("2d");
        if (c && ctx && window.drawPetPreview) {
          const dpr = window.devicePixelRatio || 1;
          const w = c.clientWidth;
          const h = c.clientHeight;
          if (c.width !== Math.round(w * dpr)) {
            c.width = Math.round(w * dpr);
            c.height = Math.round(h * dpr);
          }
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.clearRect(0, 0, w, h);
          // подоконник
          ctx.fillStyle = "rgba(255,255,255,0.10)";
          ctx.fillRect(0, h * 0.78, w, 2);
          const g = cfgRef.current;
          const c2 = {
            ...g,
            c1: hex(g.c1),
            c2: hex(g.c2),
            c3: hex(g.c3),
            c4: hex(g.c4),
          };
          const anim = (performance.now() - t0) / 1000;
          ctx.save();
          ctx.globalAlpha = window.petAtlasReady?.() ? 1 : 0;
          window.drawPetPreview(ctx, c2, { state: poseRef.current, anim, dir: 1, look: 0.3 }, w / 2, h * 0.8, 3.2);
          ctx.restore();
        }
        raf = requestAnimationFrame(tick);
      };
      tick();
    })();
    return () => {
      stop = true;
      cancelAnimationFrame(raf);
    };
  }, []);
  return (
    <div className={cs.stage}>
      <canvas ref={ref} />
      {name && <div className={cs.nameTag}>{name}</div>}
    </div>
  );
}

export function PetPage() {
  const { t } = useTranslation();
  const [pose, setPose] = useState("walk");
  const [size, setSize] = useState<number | null>(null);

  useEffect(() => {
    loadFxSettings();
  }, []);

  const fx = fxSettings.value;
  if (!fx) return null;
  const g = fx.petCfg;
  const bird = g.kind === 1;
  const setCfg = (p: Partial<PodokonnikPetCfg>) => patchFxSettings({ petCfg: { ...g, ...p } });
  const poses = bird ? ["walk", "sit", "fly"] : ["walk", "sit", "sleep", "love"];
  const curPose = poses.includes(pose) ? pose : "walk";

  const colorRows: [keyof PodokonnikPetCfg, string, string[]][] = bird
    ? [["c1", "back", SW_BIRD], ["c2", "chest", SW_BIRD], ["c3", "cap", SW_BIRD], ["c4", "acc", SW_ACC]]
    : [
      ["c1", "main", SW_FUR],
      ["c2", g.pattern === 0 ? "second0" : g.pattern === 3 ? "second3" : g.pattern === 4 ? "second4" : "second", SW_FUR],
      ["c3", "eyes", SW_EYE],
      ["c4", "acc", SW_ACC],
    ];

  return (
    <>
      <PkGroup>
        <PkRow title={t("podokonnik.pet.on")} desc={t("podokonnik.pet.on_d")}>
          <PkSwitch value={fx.pet} onChange={(pet) => patchFxSettings({ pet })} />
        </PkRow>
      </PkGroup>

      <div className={cs.top}>
        <div>
          <Preview cfg={{ ...g, size: size ?? g.size }} pose={curPose} name={g.name} />
          <div className={cs.poses}>
            <PkSeg
              value={curPose}
              options={poses.map((p) => ({ value: p, label: t(`podokonnik.pet.pose_${bird ? "b" : ""}${p}`) }))}
              onChange={setPose}
            />
          </div>
        </div>
        <div className={cs.side}>
          <label className={cs.field}>
            <span>{t("podokonnik.pet.name")}</span>
            <Input
              key={g.name}
              defaultValue={g.name}
              maxLength={30}
              placeholder={t("podokonnik.pet.name_ph")}
              onBlur={(e) => setCfg({ name: (e.target as HTMLInputElement).value })}
            />
          </label>
          <div className={cs.label}>{t("podokonnik.pet.presets")}</div>
          <div className={cs.chips}>
            {PRESETS.map(([key, p]) => (
              <button key={key} onClick={() => patchFxSettings({ pet: true, petCfg: { ...g, ...p } })}>
                {t(`podokonnik.pet.preset_${key}`)}
              </button>
            ))}
          </div>
          <Button
            onClick={() => {
              const r = (n: number) => Math.floor(Math.random() * n);
              const pal = [...SW_FUR];
              setCfg({
                kind: 0,
                body: r(4),
                face: r(4),
                ears: r(5),
                tail: r(5),
                eyes: r(4),
                pattern: r(5),
                c1: num(pal[r(pal.length)]!),
                c2: num(pal[r(pal.length)]!),
                c3: num(SW_EYE[r(SW_EYE.length)]!),
              });
            }}
          >
            {t("podokonnik.pet.random")}
          </Button>
        </div>
      </div>

      <PkH2>{t("podokonnik.pet.look")}</PkH2>
      <PkGroup>
        {OPTS.filter((o) => !(bird && o.beast)).map((o) => {
          const idx = bird && o.bird ? o.bird : Array.from({ length: o.n }, (_, i) => i);
          return (
            <PkRow key={o.k} title={t(`podokonnik.pet.${o.k}`)}>
              <div className={cs.opts}>
                {idx.map((i) => (
                  <button key={i} aria-pressed={g[o.k] === i} onClick={() => setCfg({ [o.k]: i } as any)}>
                    {t(`podokonnik.pet.${o.k}_${i}`)}
                  </button>
                ))}
              </div>
            </PkRow>
          );
        })}
      </PkGroup>

      <PkH2>{t("podokonnik.pet.colors")}</PkH2>
      <PkGroup>
        {colorRows.filter(([k]) => k !== "c4" || g.acc).map(([k, label, pal]) => (
          <PkRow key={k} title={t(`podokonnik.pet.col_${label}`)}>
            <div className={cs.swatches}>
              {pal.map((h) => (
                <button
                  key={h}
                  style={{ background: h }}
                  aria-pressed={hex(g[k] as number) === h}
                  title={h}
                  onClick={() => setCfg({ [k]: num(h) } as any)}
                />
              ))}
              <input
                type="color"
                value={hex(g[k] as number)}
                title={t("podokonnik.pet.own_color")}
                onChange={(e) => setCfg({ [k]: num((e.target as HTMLInputElement).value) } as any)}
              />
            </div>
          </PkRow>
        ))}
      </PkGroup>

      <PkH2>{t("podokonnik.pet.character")}</PkH2>
      <PkGroup>
        {!bird && (
          <PkRow title={t("podokonnik.pet.mood")} desc={t("podokonnik.pet.mood_d")}>
            <PkSeg
              value={g.mood}
              options={[0, 1, 2].map((v) => ({ value: v, label: t(`podokonnik.pet.mood_${v}`) }))}
              onChange={(mood) => setCfg({ mood })}
            />
          </PkRow>
        )}
        <PkRow title={t("podokonnik.pet.size")} desc={t("podokonnik.pet.size_d")}>
          <PkRange
            min={60}
            max={160}
            value={size ?? g.size}
            onChange={setSize}
            onChangeComplete={(v) => {
              setSize(null);
              setCfg({ size: v });
            }}
          />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.pet.house")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.pet.house_t")} desc={t("podokonnik.pet.house_d")} />
        <div className={cs.houses}>
          {[0, 1, 2, 3, 4, 5, 6].map((i) => (
            <button key={i} aria-pressed={fx.petHouse === i} onClick={() => patchFxSettings({ petHouse: i })}>
              {i
                ? <i style={{ backgroundImage: "url(./pk/houses.webp)", backgroundPosition: `${-(i - 1) * 56}px 0` }} />
                : <i className={cs.none} />}
              {t(`podokonnik.pet.house_${i}`)}
            </button>
          ))}
        </div>
        {fx.petHouse > 0 && (
          <PkRow title={t("podokonnik.pet.side")} desc={t("podokonnik.pet.side_d")}>
            <PkSeg
              value={fx.petHouseSide}
              options={[1, 0].map((v) => ({ value: v, label: t(`podokonnik.pet.side_${v}`) }))}
              onChange={(petHouseSide) => patchFxSettings({ petHouseSide })}
            />
          </PkRow>
        )}
      </PkGroup>
    </>
  );
}
