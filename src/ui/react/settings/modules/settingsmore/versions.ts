// Подоконник 6.1.4: чистые помощники для списка прошлых версий (проверяются тестом без интерфейса)

/** «1.2.3» > «1.2» ? — как в обновлении на стороне программы */
export function newer(a: string, b: string): boolean {
  const p = (v: string) => v.split(/[-+]/)[0]!.split(".").map((x) => parseInt(x, 10) || 0);
  const [x, y] = [p(a), p(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d) return d > 0;
  }
  return false;
}

/** первая строка заметок к выпуску — без markdown-разметки */
export function shortNotes(notes: string): string {
  const line = notes
    .split(/\r?\n/)
    .map((l) =>
      l.replace(/^[#>*\-\s]+/, "").replace(/\*\*|__|`/g, "").replace(/^(Что нового|What's new):\s*/i, "").trim()
    )
    .find((l) => l.length > 0 && !/^(что нового|what's new):?$/i.test(l)) ?? "";
  return line.length > 140 ? line.slice(0, 137) + "…" : line;
}
