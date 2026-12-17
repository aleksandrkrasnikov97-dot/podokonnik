import Sandbox from "@nyariv/sandboxjs";

/** Sandbox with `CanvasRenderingContext2D` whitelisted so sandboxed code can draw on a canvas. */
function createCanvasSandbox(): Sandbox {
  const prototypeWhitelist = new Map(Sandbox.SAFE_PROTOTYPES);
  prototypeWhitelist.set(CanvasRenderingContext2D, new Set());
  // Подоконник 6.1.4: measureText(...).width — подогнать надпись под кнопку (часы, язык на доке)
  prototypeWhitelist.set(TextMetrics, new Set());
  return new Sandbox({ prototypeWhitelist });
}

const SANDBOX = createCanvasSandbox();

export type SanboxedEval = ReturnType<Sandbox["compile"]>;
export function compileSandboxed(source?: string | null): SanboxedEval | null {
  if (!source) return null;
  try {
    return SANDBOX.compile(source, true);
  } catch (e) {
    console.error("Error compiling code:", e);
    return null;
  }
}

export function evalSanboxed(executor: SanboxedEval | null, scope: Record<string, any>): unknown {
  if (!executor) return null;
  try {
    return executor({ ...scope }).run();
  } catch (error) {
    console.error("Error executing sandboxed code:", error);
    return null;
  }
}

export function evalToStr(content: unknown): string {
  switch (typeof content) {
    case "string":
      return content;
    case "number":
    case "boolean":
    case "bigint":
      return String(content);
    case "object":
      if (content === null) return "";
      if (Array.isArray(content)) return content.map(evalToStr).join("");
      return "";
    default:
      return "";
  }
}

export function getSystemTokens(computed: CSSStyleDeclaration) {
  return {
    accentLightestColor: computed.getPropertyValue("--system-accent-lightest-color"),
    accentLighterColor: computed.getPropertyValue("--system-accent-lighter-color"),
    accentLightColor: computed.getPropertyValue("--system-accent-light-color"),
    accentColor: computed.getPropertyValue("--system-accent-color"),
    accentDarkColor: computed.getPropertyValue("--system-accent-dark-color"),
    accentDarkerColor: computed.getPropertyValue("--system-accent-darker-color"),
    accentDarkestColor: computed.getPropertyValue("--system-accent-darkest-color"),
  };
}

/**
 * Подоконник 6.1.4: цвет темы — готовым значением цвета.
 * Переменная может хранить выражение (oklch(from …), color-mix(…)), которое canvas в fillStyle не принимает:
 * тогда кисть осталась бы чёрной. Браузер вычисляет такой цвет у элемента внутри того же места,
 * где стоит холст, — с цветами панелей, которые там действуют.
 */
function resolveColor(computed: CSSStyleDeclaration, name: string, host?: Element | null): string {
  const raw = computed.getPropertyValue(name).trim();
  const parent = host?.parentElement;
  if (!raw || !parent) return raw;
  const probe = document.createElement("span");
  probe.style.display = "none";
  probe.style.color = `var(${name})`;
  parent.appendChild(probe);
  const value = getComputedStyle(probe).color;
  probe.remove();
  return value || raw;
}

export function getThemeTokens(computed: CSSStyleDeclaration, host?: Element | null) {
  return {
    foregroundColor: resolveColor(computed, "--slu-std-fg-color", host),
    foregroundSecondaryColor: resolveColor(computed, "--slu-std-fg-secondary-color", host),
    foregroundMutedColor: resolveColor(computed, "--slu-std-fg-muted-color", host),
    foregroundDisabledColor: resolveColor(computed, "--slu-std-fg-disabled-color", host),
    backgroundColor: resolveColor(computed, "--slu-std-bg-color", host),
  };
}
