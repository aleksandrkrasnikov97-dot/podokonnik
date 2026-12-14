<script lang="ts">
  import { deskState } from "../state.svelte.ts";
  import { locale, tr } from "../i18n.ts";

  let title = $state(deskState.item?.title ?? "");
  let text = $state(deskState.item?.note ?? "");
  let editing = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  // текст поменяли в другом месте — показать, если сейчас не печатают
  $effect(() => {
    const it = deskState.item;
    if (!it || editing) return;
    if (it.note !== text) text = it.note;
    if (it.title !== title) title = it.title;
  });

  function onInput() {
    editing = true;
    clearTimeout(timer);
    timer = setTimeout(() => {
      deskState.patch({ note: text, title, edited: Date.now() });
      editing = false;
    }, 600);
  }

  const edited = $derived.by(() => {
    const ms = deskState.item?.edited ?? 0;
    if (!ms) return "";
    return new Date(ms).toLocaleString(locale, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  });
</script>

<div class="note">
  <input class="title" bind:value={title} oninput={onInput} placeholder={tr("note_title")} spellcheck="false" />
  <div class="rule"></div>
  <textarea class="text" bind:value={text} oninput={onInput} placeholder={tr("note_ph")} spellcheck="true"></textarea>
  {#if edited}<div class="foot">{edited}</div>{/if}
</div>

<style>
  .note {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    font-size: calc((clamp(12px, min(9.5cqh, 8cqw), 22px)) * var(--w-ts, 1));
  }

  .title,
  .text {
    border: none;
    outline: none;
    background: transparent;
    color: var(--w-fg);
    font: inherit;
    padding: 0;
    user-select: text;
  }

  .title {
    font-size: 1.12em;
    font-weight: 700;
    color: var(--w-solid);
  }

  .title::placeholder {
    color: var(--w-solid);
  }

  .rule {
    margin: 0.45em 0 0.5em;
    border-top: 2px dotted var(--w-line);
  }

  .text {
    flex: 1;
    min-height: 0;
    resize: none;
    font-weight: 600;
    line-height: 1.3;
  }

  .text::placeholder {
    color: var(--w-fg3);
  }

  .text::-webkit-scrollbar {
    width: 0;
  }

  .foot {
    margin-top: 0.3em;
    font-size: 0.72em;
    font-weight: 600;
    color: var(--w-fg3);
  }
</style>
