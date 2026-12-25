<script lang="ts">
  import { onMount } from "svelte";
  import { deskState } from "../state.svelte.ts";
  import { locale } from "../i18n.ts";

  const start = new Date();
  let today = $state(start);
  let shown = $state(new Date(start.getFullYear(), start.getMonth(), 1));

  // 6.1.4: раз в 30 секунд, а не каждую секунду: новый день и возврат к текущему месяцу через минуту без дела
  onMount(() => {
    let touched = Date.now();
    const t = setInterval(() => {
      const d = new Date();
      if (d.getDate() !== today.getDate()) today = d;
      const away = shown.getMonth() !== today.getMonth() || shown.getFullYear() !== today.getFullYear();
      if (away && Date.now() - touched > 60_000) {
        shown = new Date(today.getFullYear(), today.getMonth(), 1);
      }
    }, 30_000);
    const wake = () => (touched = Date.now());
    window.addEventListener("pointermove", wake, { passive: true });
    return () => {
      clearInterval(t);
      window.removeEventListener("pointermove", wake);
    };
  });

  const dateView = $derived(deskState.item?.variant === "date");

  // одна буква на день недели, неделя с понедельника
  const weekdays = $derived(
    Array.from({ length: 7 }, (_, i) =>
      new Date(2024, 0, 1 + i).toLocaleDateString(locale, { weekday: "narrow" }).toUpperCase(),
    ),
  );

  const month = $derived(shown.toLocaleDateString(locale, { month: "long" }).toUpperCase());
  const year = $derived(shown.getFullYear() !== today.getFullYear() ? String(shown.getFullYear()) : "");

  const cells = $derived.by(() => {
    const y = shown.getFullYear();
    const m = shown.getMonth();
    const lead = (new Date(y, m, 1).getDay() + 6) % 7;
    const days = new Date(y, m + 1, 0).getDate();
    const out: { d: number; today: boolean; weekend: boolean }[] = [];
    for (let i = 0; i < lead; i++) out.push({ d: 0, today: false, weekend: false });
    for (let d = 1; d <= days; d++) {
      const i = lead + d - 1;
      out.push({
        d,
        today: d === today.getDate() && m === today.getMonth() && y === today.getFullYear(),
        weekend: i % 7 >= 5,
      });
    }
    return out;
  });
  const rows = $derived(Math.ceil(cells.length / 7));

  // колесо мыши листает месяцы
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    shown = new Date(shown.getFullYear(), shown.getMonth() + (e.deltaY > 0 ? 1 : -1), 1);
  }

  // «Вт, дек» — день недели и месяц коротко
  const top = $derived.by(() => {
    const wd = today.toLocaleDateString(locale, { weekday: "short" }).replace(/\./g, "");
    const mo = today.toLocaleDateString(locale, { month: "short" }).replace(/\./g, "");
    return `${wd.charAt(0).toUpperCase()}${wd.slice(1)}, ${mo}`;
  });
</script>

{#if dateView}
  <div class="date">
    <div class="date-top">{top}</div>
    <div class="date-day">{today.getDate()}</div>
  </div>
{:else}
  <div class="month" onwheel={onWheel} style:--rows={rows}>
    <div class="month-head">
      <span>{month}</span>
      {#if year}<span class="year">{year}</span>{/if}
    </div>
    <div class="grid">
      {#each weekdays as w, i (i)}
        <div class="wd" class:weekend={i >= 5}>{w}</div>
      {/each}
      {#each cells as c, i (i)}
        <div class="day" class:weekend={c.weekend} class:today={c.today}>
          {#if c.d}<span>{c.d}</span>{/if}
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .month {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    container-type: size;
    font-weight: 700;
  }

  .grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    grid-template-rows: repeat(calc(var(--rows) + 1), 1fr);
    text-align: center;
    font-variant-numeric: tabular-nums;
    /* цифры — от высоты строки и ширины столбца, чтобы месяц всегда влезал */
    font-size: min(
      calc((min(calc(100cqh / (var(--rows) + 2) * 0.62), 6.4cqw)) * var(--w-ts, 1)),
      calc(100cqh / (var(--rows) + 2) * 0.72),
      8.4cqw
    );
  }

  .month-head {
    display: flex;
    gap: 0.4em;
    align-items: center;
    height: calc(100cqh / (var(--rows) + 2));
    font-size: min(
      calc((min(calc(100cqh / (var(--rows) + 2) * 0.58), 6cqw)) * var(--w-ts, 1)),
      calc(100cqh / (var(--rows) + 2) * 0.76),
      8.4cqw
    );
    letter-spacing: 0.04em;
    color: var(--w-solid);
  }

  .year {
    color: var(--w-fg3);
  }

  .wd {
    font-size: 0.86em;
    color: var(--w-fg2);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .day {
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .weekend {
    color: var(--w-fg2);
  }

  .wd.weekend {
    color: var(--w-fg3);
  }

  .day.today span {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 1.7em;
    height: 1.7em;
    border-radius: 50%;
    background: var(--w-solid);
    color: var(--w-on);
  }

  .date {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    container-type: size;
  }

  .date-top {
    font-size: min(calc((min(16cqh, 14cqw)) * var(--w-ts, 1)), 18cqh, 14cqw);
    font-weight: 700;
    color: var(--w-fg2);
    line-height: 1.1;
  }

  .date-day {
    font-size: min(calc((min(66cqh, 52cqw)) * var(--w-ts, 1)), 80cqh, 74cqw);
    font-weight: 800;
    line-height: 0.95;
    color: var(--w-solid);
    letter-spacing: -0.03em;
  }
</style>
