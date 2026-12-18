// Подоконник 6.1.4: «другой формат часов». Один формат (MomentJS) — для верхней панели целиком, а часы на доке
// рисуют его в две строки: сверху время, снизу дата. Здесь формат делится на часть времени и часть даты.

/** формат «из коробки»: с ним часы на доке остаются такими, как были (24 часа и дата цифрами) */
export const FACTORY_FORMAT = "ddd D MMM, hh:mm A";
const CLASSIC = { time: "HH:mm", date: "DD.MM.YYYY" };

/** готовые форматы для настроек (пример под каждым показывается на текущем языке) */
export const CLOCK_PRESETS = [
  "HH:mm",
  "HH:mm:ss",
  "ddd D MMM, HH:mm",
  "dddd, D MMMM, HH:mm",
  "DD.MM.YYYY, HH:mm",
  "h:mm A",
  "ddd D MMM, h:mm A",
] as const;

// куски формата MomentJS: [текст в скобках], токены (длинные раньше коротких) или любой другой символ
const TOKEN = /\[[^\]]*\]|Mo|MMMM|MMM|MM|M|Do|DDDD|DDD|DD|D|dddd|ddd|do|dd|d|E|e|wo|ww|w|Wo|WW|W|YYYYYY|YYYY|YY|Y|gggg|gg|GGGG|GG|Qo|Q|HH|H|hh|h|kk|k|mm|m|ss|s|S{1,9}|A|a|ZZ|Z|X|x|LTS|LT|LLLL|LLL|LL|L|llll|lll|ll|l|./g;
const TIME = /^(HH|H|hh|h|kk|k|mm|m|ss|s|S+|A|a|LTS|LT)$/;
const DATE = /^(Mo|MMMM|MMM|MM|M|Do|DDDD|DDD|DD|D|dddd|ddd|do|dd|d|E|e|wo|ww|w|Wo|WW|W|YYYYYY|YYYY|YY|Y|gggg|gg|GGGG|GG|Qo|Q|LLLL|LLL|LL|L|llll|lll|ll|l)$/;

/** формат → { время, дата }: время — от первого до последнего токена времени (с разделителями между ними),
 *  дата — всё остальное без разделителей по краям. Чего нет — пустая строка. */
export function splitClockFormat(fmt: string): { time: string; date: string } {
  if (fmt.trim() === FACTORY_FORMAT) {
    return CLASSIC;
  }
  const parts = fmt.match(TOKEN) ?? [];
  const isTime = parts.map((p) => TIME.test(p));
  const first = isTime.indexOf(true);
  const last = isTime.lastIndexOf(true);
  if (first < 0) {
    return { time: "", date: tidy(parts.join("")) };
  }
  const time = parts.slice(first, last + 1).join("");
  const rest = [...parts.slice(0, first), " ", ...parts.slice(last + 1)];
  const date = rest.some((p) => DATE.test(p)) ? tidy(rest.join("")) : "";
  return { time: time.trim(), date };
}

/** разделители и пробелы по краям — прочь, двойные пробелы — в один */
function tidy(s: string): string {
  return s.replace(/\s+/g, " ").replace(/^[\s,.;·|/-]+|[\s,;·|/-]+$/g, "").trim();
}
