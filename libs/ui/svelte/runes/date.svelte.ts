import moment from "moment";
import { splitClockFormat } from "../utils/clockFormat.ts";
import { isMomentLocaleSettled, loadMomentLocale, momentLocaleOf } from "../utils/momentLocale.ts";

let _date = $state(Date.now());

let _dateLang = $state("en");
/** последний выбранный язык: его даты могут ещё загружаться */
let _wantedLang = "en";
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
  return moment(_date).locale(momentLocaleOf(_dateLang)).format(_dateFormat);
});

// Подоконник 6.1.4: часы на доке — тот же формат, в две строки (время сверху, дата снизу)
const _clock = $derived.by(() => {
  const { time, date } = splitClockFormat(_dateFormat);
  const m = moment(_date).locale(momentLocaleOf(_dateLang));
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
    _wantedLang = lang;
    if (isMomentLocaleSettled(lang)) {
      _dateLang = lang;
      return;
    }
    loadMomentLocale(lang).then(() => {
      if (_wantedLang === lang) _dateLang = lang;
    });
  }
}

export const dateState = new DateState();
