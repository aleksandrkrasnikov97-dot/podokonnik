import assert from "node:assert/strict";
import { test } from "node:test";
import moment from "moment";
import { isMomentLocaleSettled, loadMomentLocale, momentLocaleOf } from "./momentLocale.ts";
import { timeAgo } from "./timeAgo.ts";

const asked: string[] = [];
const load = async (name: string) => {
  asked.push(name);
  if (!["ru", "pt", "zh-cn", "nb"].includes(name)) throw new Error("404");
  return { default: (m: typeof moment) => void m.defineLocale(name, { months: Array(12).fill(`${name}-m`) } as never) };
};

test("only the needed locale is loaded, once, and the global one stays English", async () => {
  assert.equal(momentLocaleOf("ru"), "en");
  await loadMomentLocale("ru", load);
  await loadMomentLocale("ru", load);
  assert.deepEqual(asked, ["ru"]);
  assert.equal(momentLocaleOf("ru"), "ru");
  assert.equal(moment.locale(), "en");
  assert.equal(moment().locale("ru").format("MMMM"), "ru-m");
});

test("regional names, aliases and unknown languages", async () => {
  for (const [lang, expected] of [["pt-PT", "pt"], ["zh-CN", "zh-cn"], ["no", "nb"], ["am", "en"], ["en", "en"]]) {
    await loadMomentLocale(lang!, load);
    assert.equal(momentLocaleOf(lang!), expected);
    assert.ok(isMomentLocaleSettled(lang!));
  }
});

test("time ago speaks the language of the app", () => {
  const now = Date.UTC(2026, 11, 22, 12);
  const ago = (s: number, lang = "ru") => timeAgo(now - s * 1000, lang, now);
  assert.equal(ago(10), "сейчас");
  assert.equal(ago(5 * 60), "5 минут назад");
  assert.equal(ago(86400), "вчера");
  assert.equal(ago(3 * 3600, "en"), "3 hours ago");
  assert.equal(ago(-50), "сейчас");
  assert.equal(ago(60, "bad_lang!"), "1 minute ago");
});
