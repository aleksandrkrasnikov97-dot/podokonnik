<script lang="ts">
  import { onMount } from "svelte";
  import { calc } from "./calc.ts";

  let display = $state("0");
  let expr = $state("");
  let pending = $state<string | null>(null);

  function sync() {
    display = calc.display;
    expr = calc.expression;
    pending = calc.pendingOp;
  }

  function press(k: string) {
    calc.press(k);
    sync();
  }

  // как в телефоне: сверху функции, справа действия
  const keys: { k: string; cls?: "fn" | "op" | "eq" }[] = [
    { k: "C", cls: "fn" },
    { k: "±", cls: "fn" },
    { k: "%", cls: "fn" },
    { k: "÷", cls: "op" },
    { k: "7" },
    { k: "8" },
    { k: "9" },
    { k: "×", cls: "op" },
    { k: "4" },
    { k: "5" },
    { k: "6" },
    { k: "−", cls: "op" },
    { k: "1" },
    { k: "2" },
    { k: "3" },
    { k: "+", cls: "op" },
    { k: "⌫", cls: "fn" },
    { k: "0" },
    { k: "," },
    { k: "=", cls: "eq" },
  ];

  const KEYMAP: Record<string, string> = {
    "/": "÷",
    "*": "×",
    "-": "−",
    "+": "+",
    Enter: "=",
    "=": "=",
    ".": ",",
    ",": ",",
    Backspace: "⌫",
    Escape: "C",
    Delete: "C",
    "%": "%",
  };

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      const k = /^[0-9]$/.test(e.key) ? e.key : KEYMAP[e.key];
      if (k) {
        e.preventDefault();
        press(k);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // длинное число — мельче, чтобы влезало
  const valueSize = $derived(display.length > 12 ? 0.6 : display.length > 9 ? 0.78 : 1);
</script>

<div class="calc">
  <div class="screen">
    <div class="expr">{expr || " "}</div>
    <div class="value" style:--k={valueSize}>{display}</div>
  </div>
  <div class="keys">
    {#each keys as key (key.k)}
      <button class={["key", key.cls, pending === key.k && "active"]} onclick={() => press(key.k)}>
        {#if key.k === "⌫"}
          <svg viewBox="0 0 24 24"><path d="M9 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H9l-6-6zM12 10l4 4m0-4-4 4" /></svg>
        {:else}
          {key.k}
        {/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .calc {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 3cqh;
  }

  .screen {
    text-align: right;
    padding: 0 0.15em;
    overflow: hidden;
  }

  .expr {
    font-size: calc((clamp(11px, 4.2cqh, 18px)) * var(--w-ts, 1));
    font-weight: 600;
    color: var(--w-fg3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .value {
    font-size: calc((calc(min(14cqh, 19cqw) * var(--k))) * var(--w-ts, 1));
    font-weight: 700;
    line-height: 1.05;
    letter-spacing: -0.02em;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .keys {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    grid-template-rows: repeat(5, 1fr);
    gap: clamp(5px, 2.6cqmin, 10px);
  }

  .key {
    min-width: 0;
    min-height: 0;
    border: none;
    border-radius: 999px;
    background: var(--w-key);
    color: var(--w-fg);
    font: inherit;
    font-weight: 700;
    font-size: calc((clamp(13px, min(6.4cqh, 9cqw), 26px)) * var(--w-ts, 1));
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition:
      background 0.12s,
      color 0.12s,
      transform 0.08s;
  }

  /* одна клетка: строка с выражением убрана, кнопки вплотную */
  @container (max-width: 200px) and (max-height: 200px) {
    .calc {
      gap: 4px;
    }

    .expr {
      display: none;
    }

    .value {
      font-size: calc(23px * var(--k) * var(--w-ts, 1));
    }

    .keys {
      gap: 3px;
    }

    .key,
    .key.op,
    .key.eq {
      font-size: calc(12px * var(--w-ts, 1));
    }
  }

  /* широкий: экран слева, кнопки справа */
  @container (min-aspect-ratio: 3/2) {
    .calc {
      flex-direction: row;
      gap: 4cqw;
    }

    .screen {
      flex: 0 0 36%;
      display: flex;
      flex-direction: column;
      justify-content: flex-end;
    }

    .value {
      font-size: calc(min(24cqh, 9cqw) * var(--k) * var(--w-ts, 1));
    }

    .keys {
      gap: 2.6cqh;
    }
  }

  .key:hover {
    background: var(--w-key-hover);
  }

  /* на стекле кнопки — стеклянные капли с бликом сверху */
  :global([data-style="glass"]) .key {
    box-shadow:
      inset 0 1px 0 color-mix(in srgb, #ffffff 22%, transparent),
      inset 0 -1px 0 color-mix(in srgb, #ffffff 4%, transparent);
  }

  .key:active {
    transform: scale(0.94);
  }

  .key.fn {
    color: var(--w-fg2);
  }

  .key.op,
  .key.eq {
    background: color-mix(in srgb, var(--w-solid) 22%, transparent);
    color: var(--w-solid);
    font-size: calc((clamp(15px, min(7.6cqh, 11cqw), 30px)) * var(--w-ts, 1));
  }

  .key.op:hover {
    background: color-mix(in srgb, var(--w-solid) 32%, transparent);
  }

  .key.eq,
  .key.op.active {
    background: var(--w-solid);
    color: var(--w-on);
  }

  .key.eq:hover {
    background: color-mix(in srgb, var(--w-solid) 86%, var(--w-fg));
  }

  .key svg {
    width: 1.1em;
    height: 1.1em;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
</style>
