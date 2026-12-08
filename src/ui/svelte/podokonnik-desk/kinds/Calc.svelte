<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "libs/ui/svelte/components/Icon/Icon.svelte";
  import { calc } from "./calc.ts";

  let display = $state("0");
  let expr = $state("");

  function sync() {
    display = calc.display;
    expr = calc.expression;
  }

  function press(k: string) {
    calc.press(k);
    sync();
  }

  const keys: { k: string; label?: string; cls?: string }[] = [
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
    { k: "0" },
    { k: "," },
    { k: "⌫" },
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
</script>

<div class="calc">
  <div class="calc-screen">
    <div class="calc-expr">{expr}</div>
    <div class="calc-value" style:font-size={display.length > 12 ? "1.5em" : display.length > 9 ? "1.9em" : "2.4em"}>
      {display}
    </div>
  </div>
  <div class="calc-keys">
    {#each keys as key (key.k)}
      <button class={["calc-key", key.cls]} onclick={() => press(key.k)}>
        {#if key.k === "⌫"}
          <Icon iconName="TbBackspace" />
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
    gap: 10px;
  }

  .calc-screen {
    text-align: right;
    padding: 0 4px;
    overflow: hidden;
  }

  .calc-expr {
    min-height: 1.2em;
    font-size: 0.85em;
    color: var(--desk-fg-soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .calc-value {
    font-weight: 300;
    line-height: 1.15;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .calc-keys {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    grid-auto-rows: 1fr;
    gap: 6px;
  }

  .calc-key {
    border: none;
    border-radius: 10px;
    background: var(--desk-key);
    color: var(--desk-fg);
    font: inherit;
    font-size: 1.1em;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .calc-key:hover {
    background: var(--desk-key-hover);
  }

  .calc-key.fn {
    color: var(--desk-fg-soft);
  }

  .calc-key.op {
    font-size: 1.3em;
  }

  .calc-key.eq {
    background: var(--desk-fg);
    color: var(--desk-bg-solid, #111);
    font-size: 1.3em;
  }

  .calc-key.eq:hover {
    opacity: 0.85;
  }
</style>
