// Small router on the History API. The server answers any path with the page.

let path = $state(location.pathname);
/** Asked before leaving a page with unsaved changes. */
let guard: ((to: string) => boolean) | null = null;

export const router = {
  get path() {
    return path;
  },
};

export function setGuard(next: ((to: string) => boolean) | null) {
  guard = next;
}

export function navigate(to: string, replace = false) {
  if (to === path) return;
  if (guard && !guard(to)) return;
  history[replace ? 'replaceState' : 'pushState'](null, '', to);
  path = to;
  document.querySelector('.page')?.scrollTo(0, 0);
}

addEventListener('popstate', () => {
  if (guard && !guard(location.pathname)) {
    history.pushState(null, '', path);
    return;
  }
  path = location.pathname;
});

/** Lets plain links to this site change the page without a reload. */
export function onLinkClick(e: MouseEvent) {
  const link = (e.target as Element).closest?.('a');
  if (!link || e.defaultPrevented || e.button !== 0) return;
  if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
  if (link.origin !== location.origin || link.target || link.hash) return;
  e.preventDefault();
  navigate(link.pathname);
}
