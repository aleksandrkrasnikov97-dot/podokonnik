<script lang="ts">
  // Подоконник 6.1.4: «Погода» на рабочем столе (просили в группе) — сейчас и на несколько дней, open-meteo.com.
  // Город — свой у виджета или тот, что в «Эффекты → Как на улице». Обновляется раз в 15 минут.
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import { deskState } from "../state.svelte.ts";
  import { locale, tr } from "../i18n.ts";
  import { sky, temp } from "./stats.ts";
  import SkyIcon from "./SkyIcon.svelte";

  type Day = { date: string; code: number; max: number; min: number };
  type Weather = {
    city: string;
    temp: number;
    feels: number | null;
    code: number;
    text: string;
    wind: number;
    humidity: number | null;
    day: boolean;
    days: Day[];
  };

  let data = $state<Weather | null>(null);
  let error = $state("");
  let editing = $state(false);
  let draft = $state("");

  const city = $derived(deskState.item?.city ?? "");
  const size = $derived(deskState.item?.size || "m");

  async function load(c: string) {
    try {
      data = (await invoke(SeelenCommand.PodokonnikDeskWeather, { city: c })) as unknown as Weather;
      error = "";
    } catch (e) {
      const s = String(e);
      error = s.includes("no_city") ? "no_city" : s.replace(/^Error:\s*/, "");
    }
  }

  $effect(() => {
    const c = city;
    load(c);
    const t = setInterval(() => load(c), 15 * 60_000);
    return () => clearInterval(t);
  });

  function edit() {
    draft = city || data?.city || "";
    editing = true;
  }

  function save() {
    const v = draft.trim();
    if (!v) return;
    editing = false;
    data = null;
    deskState.patch({ city: v });
  }

  const dayName = (d: Day, i: number) =>
    i === 0 ? tr("wt_today") : new Date(`${d.date}T12:00`).toLocaleDateString(locale, { weekday: "short" });
  const today = $derived(data?.days[0]);
  const ask = $derived(editing || error === "no_city");
</script>

{#if ask}
  <form class="ask" data-nodrag onsubmit={(e) => (e.preventDefault(), save())}>
    <label for="wt-city">{tr("wt_city")}</label>
    <!-- svelte-ignore a11y_autofocus -->
    <input id="wt-city" bind:value={draft} placeholder={tr("wt_city_ph")} autofocus />
    <button type="submit" disabled={!draft.trim()}>{tr("wt_ok")}</button>
  </form>
{:else if !data}
  <div class="msg">{error ? (error.length > 60 ? tr("wt_net") : error) : "…"}</div>
{:else}
  <div class="wt" data-size={size}>
    <div class="now">
      <button class="city" title={tr("wt_change")} onclick={edit}>{data.city}</button>
      <div class="row">
        <div class="t">{temp(data.temp)}</div>
        <div class="icon"><SkyIcon sky={sky(data.code, data.day)} /></div>
      </div>
      <div class="text">{data.text}</div>
      {#if today}
        <div class="range">↑{temp(today.max)} ↓{temp(today.min)}</div>
      {/if}
      {#if size === "l"}
        <div class="more">
          {#if data.feels !== null}<span>{tr("wt_feels")} {temp(data.feels)}</span>{/if}
          <span>{tr("wt_wind").replace("{n}", String(Math.round(data.wind)))}</span>
          {#if data.humidity !== null}<span>{tr("wt_hum").replace("{n}", String(Math.round(data.humidity)))}</span>{/if}
        </div>
      {/if}
    </div>
    {#if size !== "s"}
      <div class="days">
        {#each data.days.slice(size === "l" ? 0 : 1, size === "l" ? 5 : 4) as d, i (d.date)}
          <div class="day">
            <span class="dn">{dayName(d, size === "l" ? i : i + 1)}</span>
            <span class="di"><SkyIcon sky={sky(d.code)} /></span>
            <span class="dt"><b>{temp(d.max)}</b>{#if size === "l"}&nbsp;{/if}<em>{temp(d.min)}</em></span>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .wt {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 6cqw;
  }

  .wt[data-size="l"] {
    flex-direction: column;
    gap: 4cqh;
  }

  .now {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }

  .wt[data-size="l"] .now {
    flex: 0 0 auto;
  }

  .city {
    all: unset;
    cursor: pointer;
    font-size: calc((clamp(11px, min(11cqh, 7cqw), 26px)) * var(--w-ts, 1));
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .city:hover {
    color: var(--w-fg2);
  }

  .wt[data-size="l"] .city {
    font-size: calc((clamp(11px, 5.5cqh, 26px)) * var(--w-ts, 1));
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }

  .t {
    font-size: calc((min(34cqh, 20cqw)) * var(--w-ts, 1));
    font-weight: 300;
    line-height: 1.05;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }

  .wt[data-size="m"] .t {
    font-size: calc((min(34cqh, 11cqw)) * var(--w-ts, 1));
  }

  .wt[data-size="l"] .t {
    font-size: calc((min(16cqh, 18cqw)) * var(--w-ts, 1));
  }

  .icon {
    width: min(24cqh, 16cqw);
    height: min(24cqh, 16cqw);
    flex: none;
  }

  .wt[data-size="m"] .icon {
    width: min(24cqh, 9cqw);
    height: min(24cqh, 9cqw);
  }

  .wt[data-size="l"] .icon {
    width: 13cqh;
    height: 13cqh;
  }

  .text,
  .range,
  .more {
    font-size: calc((clamp(10px, min(9.5cqh, 6.5cqw), 22px)) * var(--w-ts, 1));
    font-weight: 600;
    color: var(--w-fg2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .text::first-letter {
    text-transform: uppercase;
  }

  .wt[data-size="l"] :is(.text, .range, .more) {
    font-size: calc((clamp(10px, 4.4cqh, 22px)) * var(--w-ts, 1));
  }

  .range {
    margin-top: auto;
    color: var(--w-fg);
  }

  .wt[data-size="l"] .range {
    margin-top: 0;
  }

  .more {
    display: flex;
    flex-wrap: wrap;
    gap: 0 10px;
    color: var(--w-fg3);
  }

  .days {
    flex: 1.1;
    display: flex;
    justify-content: space-between;
    gap: 3cqw;
    min-width: 0;
  }

  .wt[data-size="l"] .days {
    flex-direction: column;
    justify-content: space-between;
    border-top: 1px solid var(--w-line);
    padding-top: 3cqh;
  }

  .day {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    gap: 2px;
    font-size: calc((clamp(10px, min(9cqh, 4cqw), 20px)) * var(--w-ts, 1));
    font-weight: 600;
  }

  .wt[data-size="l"] .day {
    flex-direction: row;
    font-size: calc((clamp(10px, 4.2cqh, 20px)) * var(--w-ts, 1));
  }

  .dn {
    color: var(--w-fg2);
    text-transform: capitalize;
  }

  .wt[data-size="l"] .dn {
    width: 34%;
  }

  .di {
    width: min(22cqh, 7cqw);
    height: min(22cqh, 7cqw);
  }

  .wt[data-size="l"] .di {
    width: 7cqh;
    height: 7cqh;
  }

  /* в среднем размере — максимум над минимумом, чтобы три дня влезали без наложения */
  .dt {
    display: flex;
    flex-direction: column;
    align-items: center;
    line-height: 1.15;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .wt[data-size="l"] .dt {
    display: block;
  }

  .wt[data-size="l"] .dt {
    width: 34%;
    text-align: right;
  }

  .dt em {
    font-style: normal;
    color: var(--w-fg3);
  }

  .msg {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    color: var(--w-fg2);
    font-size: calc((clamp(10px, min(9cqh, 6.5cqw), 18px)) * var(--w-ts, 1));
    font-weight: 600;
  }

  .ask {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 8px;
    font-size: calc((clamp(11px, min(9cqh, 6.5cqw), 16px)) * var(--w-ts, 1));
  }

  .ask label {
    font-weight: 700;
  }

  .ask input {
    font: inherit;
    color: var(--w-fg);
    background: var(--w-key);
    border: 1px solid var(--w-line);
    border-radius: 10px;
    padding: 6px 10px;
    outline: none;
    min-width: 0;
  }

  .ask input:focus {
    border-color: var(--w-solid);
  }

  .ask button {
    font: inherit;
    font-weight: 700;
    color: var(--w-on);
    background: var(--w-solid);
    border: 0;
    border-radius: 10px;
    padding: 6px 10px;
    cursor: pointer;
  }

  .ask button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
