// Простой калькулятор «как в телефоне»: число, действие, число, «=». Повторное «=» повторяет последнее действие.

import { tr } from "../i18n.ts";

type Op = "+" | "−" | "×" | "÷";

const ERROR = tr("error");

const MAX_DIGITS = 15;

function fmt(n: number): string {
  if (!Number.isFinite(n)) return ERROR;
  const r = Number.parseFloat(n.toPrecision(12));
  const abs = Math.abs(r);
  if (abs !== 0 && (abs >= 1e15 || abs < 1e-9)) {
    return r.toExponential(6).replace(".", ",");
  }
  const [i, f] = String(r).split(".");
  const int = i!.replace(/\B(?=(\d{3})+(?!\d))/g, " ");
  return f ? `${int},${f}` : int;
}

function apply(a: number, op: Op, b: number): number {
  switch (op) {
    case "+":
      return a + b;
    case "−":
      return a - b;
    case "×":
      return a * b;
    case "÷":
      return b === 0 ? Number.NaN : a / b;
  }
}

export class Calculator {
  /** то, что сейчас набирается (строка с точкой) */
  private input = "0";
  private acc: number | null = null;
  private op: Op | null = null;
  private fresh = true;
  private lastOp: Op | null = null;
  private lastArg: number | null = null;
  private error = false;
  expression = "";

  /** действие, которое ждёт второе число — его кнопка подсвечена */
  get pendingOp(): Op | null {
    return this.fresh ? this.op : null;
  }

  get display(): string {
    if (this.error) return ERROR;
    if (this.fresh && this.acc !== null && this.op === null) return fmt(this.acc);
    const [i, f] = this.input.split(".");
    const int = i!.replace(/\B(?=(\d{3})+(?!\d))/g, " ");
    return f !== undefined ? `${int},${f}` : int;
  }

  private get value(): number {
    return Number.parseFloat(this.input);
  }

  press(k: string) {
    if (this.error && k !== "C") {
      this.reset();
    }
    if (/^[0-9]$/.test(k)) return this.digit(k);
    switch (k) {
      case ",":
        if (this.fresh) {
          this.input = "0.";
          this.fresh = false;
        } else if (!this.input.includes(".")) {
          this.input += ".";
        }
        return;
      case "C":
        return this.reset();
      case "⌫":
        if (this.fresh) return;
        this.input = this.input.length > 1 ? this.input.slice(0, -1) : "0";
        if (this.input === "-") this.input = "0";
        return;
      case "±":
        if (this.fresh && this.acc !== null && this.op === null) {
          this.acc = -this.acc;
          this.input = String(this.acc);
          return;
        }
        this.input = this.input.startsWith("-") ? this.input.slice(1) : this.input === "0" ? "0" : `-${this.input}`;
        return;
      case "%": {
        const base = this.acc !== null && this.op && (this.op === "+" || this.op === "−") ? this.acc : 1;
        const v = (this.value * base) / 100;
        this.input = String(v);
        this.fresh = false;
        return;
      }
      case "=":
        return this.equals();
      case "+":
      case "−":
      case "×":
      case "÷":
        return this.operator(k);
    }
  }

  private digit(d: string) {
    if (this.fresh) {
      if (this.op === null) {
        this.acc = null;
        this.expression = "";
      }
      this.input = d;
      this.fresh = false;
      return;
    }
    if (this.input.replace(/[-.]/g, "").length >= MAX_DIGITS) return;
    this.input = this.input === "0" ? d : this.input === "-0" ? `-${d}` : this.input + d;
  }

  private operator(op: Op) {
    if (this.op && !this.fresh && this.acc !== null) {
      this.acc = apply(this.acc, this.op, this.value);
      if (!Number.isFinite(this.acc)) return this.fail();
    } else if (!this.fresh || this.acc === null) {
      this.acc = this.value;
    }
    this.op = op;
    this.fresh = true;
    this.input = String(this.acc);
    this.expression = `${fmt(this.acc)} ${op}`;
  }

  private equals() {
    if (this.op && this.acc !== null) {
      const b = this.fresh ? this.acc : this.value;
      this.expression = `${fmt(this.acc)} ${this.op} ${fmt(b)} =`;
      this.lastOp = this.op;
      this.lastArg = b;
      this.acc = apply(this.acc, this.op, b);
    } else if (this.lastOp && this.lastArg !== null) {
      const a = this.acc ?? this.value;
      this.expression = `${fmt(a)} ${this.lastOp} ${fmt(this.lastArg)} =`;
      this.acc = apply(a, this.lastOp, this.lastArg);
    } else {
      this.fresh = true;
      return;
    }
    if (!Number.isFinite(this.acc)) return this.fail();
    this.op = null;
    this.fresh = true;
    this.input = String(this.acc);
  }

  private fail() {
    this.reset();
    this.error = true;
  }

  private reset() {
    this.input = "0";
    this.acc = null;
    this.op = null;
    this.fresh = true;
    this.lastOp = null;
    this.lastArg = null;
    this.error = false;
    this.expression = "";
  }
}

export const calc = new Calculator();
