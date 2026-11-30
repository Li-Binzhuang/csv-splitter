// Shareable view links: the hash carries path + filter + order, never credentials.
// Opening the link restores the same view; computing the filter stays on the
// backend exactly as before.

export interface ShareView {
  path: string;
  where: string;
  order: string;
}

/** `#path=big.csv&where=city%3DPuebla&order=amount%3Adesc` */
export function shareHash(view: ShareView): string {
  const params = new URLSearchParams();
  params.set("path", view.path);
  if (view.where.trim() !== "") params.set("where", view.where.trim());
  if (view.order.trim() !== "") params.set("order", view.order.trim());
  return `#${params.toString()}`;
}

/** Full absolute link from the current location (hash replaced). */
export function shareUrl(href: string, view: ShareView): string {
  const withoutHash = href.split("#")[0] ?? href;
  return `${withoutHash}${shareHash(view)}`;
}

/** Null for a hash that carries no usable view (or a traversal path). */
export function parseShareHash(hash: string): ShareView | null {
  const raw = hash.replace(/^#/, "");
  if (raw === "") return null;
  const params = new URLSearchParams(raw);
  const path = (params.get("path") ?? "").trim();
  if (path === "" || path.includes("..") || path.startsWith("/")) return null;
  return {
    path,
    where: (params.get("where") ?? "").trim(),
    order: (params.get("order") ?? "").trim(),
  };
}
