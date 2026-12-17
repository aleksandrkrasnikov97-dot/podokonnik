// Подоконник: элементы оформления в стиле 5.x — группа со строками, переключатель, ползунок с процентами,
// сегменты-кнопки. Используются на страницах, сделанных «как раньше».
import { Slider, Switch } from "antd";
import type { ReactNode } from "react";

import cs from "./index.module.css";

export function PkH2({ children }: { children: ReactNode }) {
  return <h2 className={cs.h2}>{children}</h2>;
}

export function PkGroup({ children }: { children: ReactNode }) {
  return <div className={cs.group}>{children}</div>;
}

interface RowProps {
  title: ReactNode;
  desc?: ReactNode;
  children?: ReactNode;
  off?: boolean;
  onClick?: () => void;
}

export function PkRow({ title, desc, children, off, onClick }: RowProps) {
  return (
    <div className={cs.row} data-off={off ? "" : undefined} data-click={onClick ? "" : undefined} onClick={onClick}>
      <div className={cs.txt}>
        <b>{title}</b>
        {desc && <small>{desc}</small>}
      </div>
      {children}
    </div>
  );
}

export function PkSwitch({ value, onChange }: { value: boolean; onChange: (v: boolean) => void }) {
  return <Switch checked={value} onChange={onChange} />;
}

export function PkRange(
  { value, onChange, onChangeComplete, min = 0, max = 100, step = 1, unit = "%", format }: {
    value: number;
    onChange: (v: number) => void;
    /** когда отпустили ползунок */
    onChangeComplete?: (v: number) => void;
    min?: number;
    max?: number;
    step?: number;
    unit?: string;
    format?: (v: number) => ReactNode;
  },
) {
  return (
    <div className={cs.range}>
      <Slider
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={onChange}
        onChangeComplete={onChangeComplete}
        tooltip={{ open: false }}
      />
      <output>
        {format ? format(value) : (
          <>
            {value}
            {unit}
          </>
        )}
      </output>
    </div>
  );
}

export function PkSeg<T extends string | number>(
  { value, options, onChange }: { value: T; options: { value: T; label: ReactNode }[]; onChange: (v: T) => void },
) {
  return (
    <div className={cs.seg}>
      {options.map((o) => (
        <button key={String(o.value)} aria-pressed={o.value === value} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function PkLead({ children }: { children: ReactNode }) {
  return <p className={cs.lead}>{children}</p>;
}
