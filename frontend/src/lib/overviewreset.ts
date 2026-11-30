// One click returns the column overview to the sheet's own column order.
// Sorting and chips are view-only, so "reset" is purely local state.

import { NO_FILTER, activeFilters, type OverviewFilter } from "./overviewfilter.ts";
import type { OverviewSort } from "./overviewsort.ts";

export interface OverviewView {
  sort: OverviewSort | null;
  filter: OverviewFilter;
}

export function isDefaultOverview(view: OverviewView): boolean {
  return view.sort === null && activeFilters(view.filter) === 0;
}

export function resetOverview(): OverviewView {
  return { sort: null, filter: NO_FILTER };
}

export function resetLabel(view: OverviewView): string {
  return isDefaultOverview(view) ? "默认顺序" : "恢复默认顺序";
}
