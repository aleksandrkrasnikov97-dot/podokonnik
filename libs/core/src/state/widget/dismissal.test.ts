import { mock, test } from "node:test";
import { strictEqual } from "node:assert/strict";
import { PopupDismissal } from "./dismissal.ts";

function popup(onOutsideClick = true) {
  mock.timers.enable({ apis: ["setTimeout", "Date"], now: 1_000_000 });
  const state = { visible: false, hidden: 0 };
  const d = new PopupDismissal(
    {
      id: () => "menu",
      visible: () => state.visible,
      contains: (x, y) => x >= 100 && x < 200 && y >= 100 && y < 200,
      hide: () => {
        state.hidden++;
        set(false);
      },
    },
    onOutsideClick,
  );
  const set = (v: boolean) => {
    if (state.visible === v) return;
    state.visible = v;
    d.visibilityChanged(v);
  };
  const click = (ids: string[], own = false, x = 5, y = 5) => d.clicked({ ids, own, x, y });
  const wait = (ms: number) => mock.timers.tick(ms);
  return { d, state, set, click, wait, end: () => mock.timers.reset() };
}

test("click outside hides a popup that never got the focus", () => {
  const p = popup();
  p.d.focusChanged("browser", "0");
  p.set(true);
  p.wait(50);
  p.click(["browser", "0"]);
  p.wait(150);
  strictEqual(p.state.hidden, 1);
  p.end();
});

test("clicks inside, or on a window owned by the popup, keep it open", () => {
  const p = popup();
  p.set(true);
  p.click(["menu"]);
  p.click(["context", "menu"], true);
  p.click(["dropdown"], false, 150, 150);
  p.wait(1000);
  strictEqual(p.state.hidden, 0);
  p.end();
});

test("the toggle button closes it once and it does not come back", () => {
  const p = popup();
  p.set(true);
  p.click(["dock"], true);
  p.wait(120);
  strictEqual(p.state.visible, true); // the trigger on mouse up still finds it open
  p.set(false);
  p.wait(100);
  p.set(true); // opened again right away
  p.wait(1000);
  strictEqual(p.state.hidden, 0);
  p.end();
});

test("empty place of the dock closes it", () => {
  const p = popup();
  p.set(true);
  p.click(["dock"], true);
  p.wait(500);
  strictEqual(p.state.hidden, 1);
  p.end();
});

test("focus loss, and focus moving between other windows", () => {
  const p = popup();
  p.d.focusChanged("browser", "0");
  p.set(true);
  p.d.focusChanged("shell", "0"); // still opening
  p.wait(700);
  strictEqual(p.state.hidden, 0);
  p.d.focusChanged("shell", "0"); // title changed
  p.wait(200);
  strictEqual(p.state.hidden, 0);
  p.d.focusChanged("taskmgr", "0"); // Alt+Tab, or a click on an elevated window
  p.wait(200);
  strictEqual(p.state.hidden, 1);

  p.set(true);
  p.d.focusChanged("menu", "0");
  p.d.focusChanged("browser", "0");
  p.d.focusChanged("menu", "0"); // bounced back
  p.wait(200);
  strictEqual(p.state.hidden, 1);
  p.d.focusChanged("browser", "0");
  p.wait(200);
  strictEqual(p.state.hidden, 2);
  p.end();
});

test("hideOnOutsideClick: false only reacts to a focus loss", () => {
  const p = popup(false);
  p.d.focusChanged("a", "0");
  p.set(true);
  p.wait(700);
  p.click(["b"]);
  p.d.focusChanged("b", "0");
  p.wait(500);
  strictEqual(p.state.hidden, 0);
  p.end();
});
