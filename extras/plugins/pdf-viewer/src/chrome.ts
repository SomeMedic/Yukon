import type { SidebarTab } from "./types.ts";

export const PDF_BAR = 53;
export const PDF_RAIL = 173;
export const PDF_DETAILS = 236;
export const PDF_TILE = 112;
export const PDF_TOP = 26;
export const THUMB_GAP = 18;
export const THUMB_TOP = 21;
export const THUMB_EXTRA = 8 + 5 + 16 + THUMB_GAP;

export function railWidth(tab: SidebarTab, open: boolean): number {
  return open ? (tab === "pages" ? PDF_RAIL : PDF_DETAILS) : 0;
}

export function thumbRange(heights: number[], scrollTop: number, viewHeight: number): [number, number] {
  let y = THUMB_TOP;
  let first = -1;
  let last = heights.length;
  for (let i = 0; i < heights.length; i++) {
    const bottom = y + heights[i] + THUMB_EXTRA;
    if (first < 0 && bottom >= scrollTop - 200) first = i;
    if (y > scrollTop + viewHeight + 200) {
      last = i;
      break;
    }
    y = bottom;
  }
  return [first < 0 ? Math.max(0, heights.length - 1) : first, last];
}

export function thumbWindow(heights: number[], scrollTop: number, viewHeight: number): { from: number; to: number; topSpacer: number; bottomSpacer: number } {
  const [from, to] = thumbRange(heights, scrollTop, viewHeight);
  let top = 0;
  for (let i = 0; i < from; i++) top += heights[i] + THUMB_EXTRA;
  let bottom = 0;
  for (let i = to; i < heights.length; i++) bottom += heights[i] + THUMB_EXTRA;
  return {
    from,
    to,
    topSpacer: Math.max(0, top - THUMB_GAP),
    bottomSpacer: Math.max(0, bottom - THUMB_GAP),
  };
}
