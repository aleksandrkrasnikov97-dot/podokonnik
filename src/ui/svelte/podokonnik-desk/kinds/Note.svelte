<script lang="ts">
  import { deskState } from "../state.svelte.ts";
  import { tr } from "../i18n.ts";

  let text = $state(deskState.item?.note ?? "");
  let editing = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  // текст поменяли в другом месте (например, в настройках) — показать, если сейчас не печатают
  $effect(() => {
    const remote = deskState.item?.note ?? "";
    if (!editing && remote !== text) text = remote;
  });

  function onInput() {
    editing = true;
    clearTimeout(timer);
    timer = setTimeout(() => {
      deskState.patch({ note: text });
      editing = false;
    }, 600);
  }
</script>

<textarea class="note" bind:value={text} oninput={onInput} placeholder={tr("note_ph")} spellcheck="true"></textarea>

<style>
  .note {
    flex: 1;
    min-height: 0;
    width: 100%;
    box-sizing: border-box;
    resize: none;
    border: none;
    outline: none;
    background: transparent;
    color: var(--desk-fg);
    font: inherit;
    font-size: 1em;
    line-height: 1.45;
    user-select: text;
  }

  .note::placeholder {
    color: var(--desk-fg-soft);
  }
</style>
