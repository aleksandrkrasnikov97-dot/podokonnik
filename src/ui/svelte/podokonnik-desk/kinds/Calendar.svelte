<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "libs/ui/svelte/components/Icon/Icon.svelte";
  import { locale, tr } from "../i18n.ts";

  const start = new Date();
  let today = $state(start);
  let shown = $state(new Date(start.getFullYear(), start.getMonth(), 1));

  onMount(() => {
    // в полночь подсветить новый день
    const t = setInterval(() => {
      const d = new Date();
      if (d.getDate() !== today.getDate()) today = d;
    }, 60_000);
    return () => clearInterval(t);
  });

  // неделя с понедельника
  const weekdays = $derived(
    Array.from({ length: 7 }, (_, i) =>
      new Date(2024, 0, 1 + i).toLocaleDateString(locale, { weekday: "short" }).replace(".", ""),
    ),
  );

  const title = $derived(shown.toLocaleDateString(locale, { month: "long", year: "numeric" }).replace(" г.", ""));

  const cells = $derived.by(() => {
    const y = shown.getFullYear();
    const m = shown.getMonth();
    const lead = (new Date(y, m, 1).getDay() + 6) % 7;
    const days = new Date(y, m + 1, 0).getDate();
    const out: { d: number; cur: boolean; today: boolean; weekend: boolean }[] = [];
    for (let i = 0; i < 42; i++) {
      const date = new Date(y, m, i - lead + 1);
      out.push({
        d: date.getDate(),
        cur: date.getMonth() === m,
        today: date.toDateString() === today.toDateString(),
        weekend: i % 7 >= 5,
      });
    }
    // шестая строка, если она целиком из следующего месяца, не нужна
    return lead + days <= 35 ? out.slice(0, 35) : out;
  });

  function shift(n: number) {
    shown = new Date(shown.getFullYear(), shown.getMonth() + n, 1);
  }
</script>

<div class="cal">
  <div class="cal-head">
    <button class="cal-nav" onclick={() => shift(-1)}><Icon iconName="TbChevronLeft" /></button>
    <button class="cal-title" onclick={() => (shown = new Date(today.getFullYear(), today.getMonth(), 1))} title={tr("today")}>
      {title}
    </button>
    <button class="cal-nav" onclick={() => shift(1)}><Icon iconName="TbChevronRight" /></button>
  </div>
  <div class="cal-grid">
    {#each weekdays as w, i (i)}
      <div class="cal-wd" class:weekend={i >= 5}>{w}</div>
    {/each}
    {#each cells as c, i (i)}
      <div class="cal-day" class:other={!c.cur} class:today={c.today} class:weekend={c.weekend}>{c.d}</div>
    {/each}
  </div>
</div>

<style>
  .cal {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .cal-head {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .cal-title {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--desk-fg);
    font: inherit;
    font-weight: 600;
    text-transform: capitalize;
    cursor: pointer;
    border-radius: 8px;
    padding: 2px 0;
  }

  .cal-nav {
    width: 26px;
    height: 24px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--desk-fg-soft);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .cal-nav:hover,
  .cal-title:hover {
    background: var(--desk-key);
  }

  .cal-grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    grid-auto-rows: 1fr;
    gap: 2px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .cal-wd {
    font-size: 0.75em;
    color: var(--desk-fg-soft);
    text-transform: capitalize;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .cal-day {
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    font-size: 0.9em;
  }

  .weekend {
    color: var(--desk-fg-soft);
  }

  .cal-day.other {
    opacity: 0.35;
  }

  .cal-day.today {
    background: var(--desk-fg);
    color: var(--desk-bg-solid);
    font-weight: 600;
    opacity: 1;
  }
</style>
