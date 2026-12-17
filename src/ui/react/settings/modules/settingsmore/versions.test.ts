import assert from "node:assert/strict";
import { test } from "node:test";

import { newer, shortNotes } from "./versions.ts";

test("newer compares like the backend", () => {
  assert.equal(newer("6.1.3", "6.1.2"), true);
  assert.equal(newer("6.0.10", "6.0.9"), true);
  assert.equal(newer("6.1", "6.0.6"), true);
  assert.equal(newer("6.1.0", "6.1"), false);
  assert.equal(newer("6.0.6", "6.1.3"), false);
});

test("shortNotes takes the first real line without markdown", () => {
  assert.equal(shortNotes("## Что нового\n- снег"), "снег");
  assert.equal(shortNotes("\n\n* **Музыка**: перемотка"), "Музыка: перемотка");
  assert.equal(shortNotes(""), "");
  assert.equal(shortNotes("Что нового: Музыка играет всегда"), "Музыка играет всегда");
  assert.equal(shortNotes("## Что нового\n- снег"), "снег");
  assert.equal(shortNotes("а".repeat(200)).length, 138);
});
