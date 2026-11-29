// Подоконник: вечер, ночь и рассвет на обоях (как в 5.x) — состояние приходит от программы раз в минуту
import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import type { PodokonnikTod } from "@seelen-ui/lib/types";

class TodState {
  value = $state<PodokonnikTod>({ on: false, night: 0, warm: 0, flash: false });
  /** растёт с каждой молнией */
  flashes = $state(0);
}

export const tod = new TodState();

invoke(SeelenCommand.PodokonnikGetTod)
  .then((t) => (tod.value = t))
  .catch(() => {});

subscribe(SeelenEvent.PodokonnikTod, ({ payload }) => {
  if (payload.flash) {
    tod.flashes++;
    return;
  }
  tod.value = payload;
});
