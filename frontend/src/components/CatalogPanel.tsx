import { useState } from "react";
import { ops, spec, type OpsResponse, type SpecResponse } from "../lib/api";
import { groupOperations, summarizeSpec } from "../lib/catalog";
import { formatError } from "../lib/errors";
import { CollapsibleSection } from "./CollapsibleSection";

// `/spec` and `/ops` are served by the backend; this panel is a read-only view so
// nobody has to curl the API to learn its routes or write operations.
export function CatalogPanel() {
  const [specDoc, setSpecDoc] = useState<SpecResponse | null>(null);
  const [opsDoc, setOpsDoc] = useState<OpsResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const load = async () => {
    setBusy(true);
    setError("");
    try {
      const [specResult, opsResult] = await Promise.all([spec(), ops()]);
      setSpecDoc(specResult);
      setOpsDoc(opsResult);
    } catch (problem) {
      setSpecDoc(null);
      setOpsDoc(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const summary = specDoc ? summarizeSpec(specDoc) : null;
  const groups = opsDoc ? groupOperations(opsDoc) : [];

  return (
    <CollapsibleSection id="catalog" title="api catalog" className="catalog-panel">
      <div className="report-controls">
        <button onClick={() => void load()} disabled={busy}>
          read /spec + /ops
        </button>
        {specDoc ? (
          <span className="matched">
            v{specDoc.version} · {summary?.reads} reads · {summary?.writes} writes ·{" "}
            {summary?.params} param blocks · limit {summary?.rowsPerRequest}
          </span>
        ) : null}
      </div>
      {error ? <div className="error">{error}</div> : null}
      {groups.length > 0 ? (
        <div className="cards">
          {groups.map((group) => (
            <article className="card" key={group.effect}>
              <h3>{group.effect}</h3>
              <p className="hint">{group.items.map((item) => item.name).join(" · ")}</p>
            </article>
          ))}
        </div>
      ) : (
        <p className="hint">reads the backend's own contract; nothing is kept in the browser.</p>
      )}
    </CollapsibleSection>
  );
}
