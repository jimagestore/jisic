// Width of the content area: the inside of <main>, without its margins.
// CSS reads the same width as the container "col".

/** Below this width, popups are bottom sheets. */
const SHEET_BELOW = 560;

let width = $state(0);

export const layout = {
  get narrow() {
    return width < SHEET_BELOW;
  },
  setWidth(next: number | undefined) {
    // Undefined while the page is being removed.
    if (next) width = next;
  },
};
