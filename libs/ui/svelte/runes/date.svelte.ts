import moment from "moment";
import { splitClockFormat } from "../utils/clockFormat.ts";

const momentJsLangMap: Record<string, string> = { no: "nb" };

let _date = $state(Date.now());

let _dateLang = $state("en");
let _dateFormat = $state("ddd D MMM, hh:mm A");

const updatesEverySecond = $derived(_dateFormat.includes("ss"));

$effect.root(() => {
  let timeout: ReturnType<typeof setTimeout> | null = null;

  // The delay is recalculated on every tick. A fixed chained delay (`setTimeout(tick, 60000)`)
  // keeps the lateness of each timer, so the clock slowly drifts away from the minute boundary and
  // never recovers. Each monitor has its own webview, so each one drifts by a different amount.
  function scheduleNextTick() {
    const period = updatesEverySecond ? 1000 : 60000;
    timeout = setTimeout(tick, period - (Date.now() % period));
  }

  function tick() {
    _date = Date.now();
    scheduleNextTick();
  }

  $effect(() => {
    scheduleNextTick();

    return () => {
      if (timeout) clearTimeout(timeout);
    };
  });
});

const _formatedDate = $derived.by(() => {
  const lang = momentJsLangMap[_dateLang] || _dateLang.toLowerCase();

  return moment(_date).locale(lang).format(_dateFormat);
});

// Подоконник 6.1.4: часы на доке — тот же формат, в две строки (время сверху, дата снизу)
const _clock = $derived.by(() => {
  const lang = momentJsLangMap[_dateLang] || _dateLang.toLowerCase();
  const { time, date } = splitClockFormat(_dateFormat);
  const m = moment(_date).locale(lang);
  return { time: time ? m.format(time) : "", date: date ? m.format(date) : "" };
});

class DateState {
  get date() {
    return _date;
  }

  get formatedDate() {
    return _formatedDate;
  }

  /** время и дата отдельно — для часов на доке */
  get clock() {
    return _clock;
  }

  setFormat(format: string) {
    _dateFormat = format;
  }

  setLang(lang: string) {
    _dateLang = lang;
  }
}

export const dateState = new DateState();
