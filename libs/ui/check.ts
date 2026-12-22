/**
 * Проверка простых объектов: поля нужного типа, лишние поля отбрасываются — как `z.object()`, но без 445 КБ zod
 * в каждом окне.
 */
type Check = (value: unknown) => boolean;

export interface Schema<T> {
  /** бросает ошибку, если поле не того типа */
  parse(value: unknown): T;
  /** undefined вместо ошибки */
  tryParse(value: unknown): T | undefined;
}

export const is = {
  any: (() => true) as Check,
  string: ((v) => typeof v === "string") as Check,
  number: ((v) => typeof v === "number" && !Number.isNaN(v)) as Check,
  boolean: ((v) => typeof v === "boolean") as Check,
  record: ((v) => typeof v === "object" && v !== null && !Array.isArray(v)) as Check,
};

export const optional = (check: Check): Check => (v) => v === undefined || check(v);
export const nullish = (check: Check): Check => (v) => v === undefined || v === null || check(v);

/** `defaults` подставляются вместо отсутствующих (undefined) полей */
export function shape<T extends object>(
  fields: { [K in keyof Required<T>]: Check },
  defaults?: () => Partial<T>,
): Schema<T> {
  function parse(value: unknown): T {
    if (!is.record(value)) throw new TypeError("Expected an object");
    const source = value as Record<string, unknown>;
    const fallback = (defaults?.() ?? {}) as Record<string, unknown>;
    const result: Record<string, unknown> = {};
    for (const [key, check] of Object.entries<Check>(fields)) {
      const field = source[key] === undefined ? fallback[key] : source[key];
      if (!check(field)) throw new TypeError(`Invalid value for "${key}": ${String(field)}`);
      if (field !== undefined) result[key] = field;
    }
    return result as T;
  }
  return {
    parse,
    tryParse(value) {
      try {
        return parse(value);
      } catch {
        return undefined;
      }
    },
  };
}
