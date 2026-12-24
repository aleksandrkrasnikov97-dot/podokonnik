/** Focus moving right after the popup is shown is the popup being opened, not dismissed. */
const OPENING_MS = 600;
/** Same grace as a focus loss: the focus can bounce between windows. */
const HIDE_DELAY_MS = 100;
/**
 * A click on another window of ours can be the button that toggles this popup: its trigger comes on mouse up,
 * and it has to find the popup still open, otherwise it would open it again.
 */
const OWN_CLICK_DELAY_MS = 400;

export interface OutsideClick {
  /** Clicked top level window and its owners. */
  ids: string[];
  /** The window belongs to this app. */
  own: boolean;
  x: number;
  y: number;
}

interface PopupHost {
  /** Id of the popup window. */
  id: () => string;
  visible: () => boolean;
  /** Whether the point, in physical pixels, is over the popup. */
  contains: (x: number, y: number) => boolean;
  hide: () => void;
}

/**
 * Hides a popup once the user goes to something else.
 *
 * Подоконник 6.1.4: a focus loss alone is not enough. Windows can refuse to give the focus to a popup (the window took
 * long to be created, an elevated app is active): it never had the focus, so it never lost it, and stayed on
 * screen forever. So the clicks outside of it, and the focus moving between other windows, count too.
 */
export class PopupDismissal {
  private hadFocus = false;
  private focusedId: string | null = null;
  private shownAt = 0;
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor(
    private readonly host: PopupHost,
    /** `false`: only a focus loss hides the popup. */
    private readonly onOutsideClick: boolean,
  ) {}

  visibilityChanged(visible: boolean): void {
    this.cancel();
    this.shownAt = visible ? Date.now() : 0;
  }

  focusChanged(id: string, ownerId: string): void {
    const previous = this.focusedId;
    this.focusedId = id;

    if (id === this.host.id() || ownerId === this.host.id()) {
      this.hadFocus = true;
      this.cancel();
      return;
    }

    const movedElsewhere = this.onOutsideClick &&
      previous !== null &&
      previous !== id &&
      this.host.visible() &&
      this.shownAt > 0 &&
      Date.now() - this.shownAt > OPENING_MS;
    if (this.hadFocus || movedElsewhere) {
      this.hideIn(HIDE_DELAY_MS);
    }
    this.hadFocus = false;
  }

  clicked(click: OutsideClick): void {
    if (!this.onOutsideClick || !this.host.visible()) return;
    if (click.ids.includes(this.host.id()) || this.host.contains(click.x, click.y)) return;
    this.hideIn(click.own ? OWN_CLICK_DELAY_MS : HIDE_DELAY_MS);
  }

  private hideIn(delay: number): void {
    this.cancel();
    this.timer = setTimeout(() => {
      this.timer = null;
      this.host.hide();
    }, delay);
  }

  private cancel(): void {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }
}
