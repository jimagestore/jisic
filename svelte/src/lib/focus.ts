const FOCUSABLE =
  'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), [tabindex="0"]';

/**
 * Attachment for popups: focuses the element marked `data-autofocus` (or the first one),
 * keeps Tab inside, and gives the focus back when the popup closes.
 */
export function trapFocus(node: HTMLElement) {
  const before = document.activeElement as HTMLElement | null;
  const items = () =>
    [...node.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((e) => e.offsetParent !== null);
  (node.querySelector<HTMLElement>('[data-autofocus]') ?? items()[0])?.focus();

  const onKey = (e: KeyboardEvent) => {
    if (e.key !== 'Tab') return;
    const list = items();
    const [first, last] = [list[0], list.at(-1)];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last?.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first?.focus();
    }
  };
  node.addEventListener('keydown', onKey);
  return () => {
    node.removeEventListener('keydown', onKey);
    before?.focus();
  };
}

/**
 * Moves a popup out of every container element: a container would hold elements with
 * `position: fixed` inside itself instead of on the screen.
 * Returns what to do when the popup closes: Svelte does not find a moved node by itself.
 */
function moveToBody(node: HTMLElement) {
  document.body.append(node);
  return () => node.remove();
}

/** For a popup that covers the whole screen. */
export function overlay(node: HTMLElement) {
  const remove = moveToBody(node);
  const release = trapFocus(node);
  return () => {
    release();
    remove();
  };
}

/** Arrow keys, Home and End move the focus between `[role=option]` or `[role=tab]` items. */
export function moveFocus(e: KeyboardEvent, selector: string): HTMLElement | null {
  const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
  if (step === undefined && e.key !== 'Home' && e.key !== 'End') return null;
  e.preventDefault();
  const list = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>(selector)];
  const now = list.indexOf(document.activeElement as HTMLElement);
  const next =
    step === undefined ? (e.key === 'Home' ? 0 : -1) : (now + step + list.length) % list.length;
  const target = list.at(next) ?? null;
  target?.focus();
  return target;
}
