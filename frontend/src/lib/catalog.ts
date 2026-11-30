// `/spec` and `/ops` are the backend's own contract documents. The catalog panel
// only counts and groups what they declare — it never keeps a second copy.

export interface SpecDoc {
  version: string;
  cors: boolean;
  etag: boolean;
  reads: string[];
  writes: string[];
  pathRequired: string[];
  limits: { rowsPerRequest: number; queryRows: number; querySeconds: number };
  params: Record<string, string[]>;
  fields: Record<string, string[]>;
  [key: string]: unknown;
}

export interface OperationDoc {
  name: string;
  effect: string;
  summary: string;
  input: string;
  output: string;
}

export interface OpsDoc {
  version: string;
  operations: OperationDoc[];
  errorCodes: string[];
}

export interface CatalogSummary {
  reads: number;
  writes: number;
  pathRequired: number;
  params: number;
  rowsPerRequest: number;
}

export function summarizeSpec(spec: SpecDoc): CatalogSummary {
  return {
    reads: spec.reads.length,
    writes: spec.writes.filter((route) => route.trim() !== "").length,
    pathRequired: spec.pathRequired.length,
    // `writes` entries look like "POST /edit": count the verbs, not the commas.
    params: Object.keys(spec.params).length,
    rowsPerRequest: spec.limits.rowsPerRequest,
  };
}

/** Operations grouped by their declared effect, in the backend's own order. */
export function groupOperations(ops: OpsDoc): { effect: string; items: OperationDoc[] }[] {
  const groups: { effect: string; items: OperationDoc[] }[] = [];
  for (const operation of ops.operations) {
    const group = groups.find((entry) => entry.effect === operation.effect);
    if (group) group.items.push(operation);
    else groups.push({ effect: operation.effect, items: [operation] });
  }
  return groups;
}
