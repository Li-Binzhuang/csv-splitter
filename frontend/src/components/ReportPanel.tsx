import { useState } from "react";
import { ApiError, gate, reportUrl, type GateResponse } from "../lib/api";

interface Props {
  path: string;
}

// Everything on this page is the backend's answer: reports come back as the
// HTML that `csvx report` writes, gates come back as the `csvx gate --json`
// shape. The panel never recomputes a summary or a pass/fail verdict.
export function ReportPanel({ path }: Props) {
  const [specText, setSpecText] = useState("summary");
  const [format, setFormat] = useState<"html" | "md">("html");
  const [url, setUrl] = useState("");
  const [minRows, setMinRows] = useState("");
  const [maxEmpty, setMaxEmpty] = useState("");
  const [unique, setUnique] = useState("");
  const [gateResult, setGateResult] = useState<GateResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const renderReport = () => {
    setError("");
    setUrl(reportUrl(path, { specText: specText.trim() || "summary", format }));
  };

  const runGate = async () => {
    setBusy(true);
    setError("");
    try {
      const result = await gate({
        path,
        minRows: minRows ? Number(minRows) : undefined,
        maxEmpty: maxEmpty ? Number(maxEmpty) : undefined,
        unique: unique.trim() || undefined,
      });
      setGateResult(result);
    } catch (problem) {
      setGateResult(null);
      setError(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="report-panel">
      <h2>report &amp; gate</h2>
      {error ? <div className="error">{error}</div> : null}

      <div className="report-controls">
        <label>
          spec
          <input
            value={specText}
            placeholder="summary / columns,b / quality;summary"
            onChange={(event) => setSpecText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") renderReport();
            }}
            size={34}
          />
        </label>
        <label>
          format
          <select
            value={format}
            onChange={(event) => setFormat(event.target.value as "html" | "md")}
          >
            <option value="html">html</option>
            <option value="md">md</option>
          </select>
        </label>
        <button onClick={renderReport} disabled={busy}>
          render
        </button>
      </div>

      {url ? (
        <iframe className="report-frame" title="csvx report" src={url} />
      ) : (
        <p className="hint">render sends the spec to the backend; the frame shows its HTML.</p>
      )}

      <div className="report-controls">
        <label>
          minRows
          <input
            value={minRows}
            placeholder="0"
            onChange={(event) => setMinRows(event.target.value)}
            size={8}
          />
        </label>
        <label>
          maxEmpty
          <input
            value={maxEmpty}
            placeholder="0"
            onChange={(event) => setMaxEmpty(event.target.value)}
            size={8}
          />
        </label>
        <label>
          unique
          <input
            value={unique}
            placeholder="column"
            onChange={(event) => setUnique(event.target.value)}
            size={12}
          />
        </label>
        <button onClick={() => void runGate()} disabled={busy}>
          run gate
        </button>
        {gateResult ? (
          <span className={gateResult.passed ? "gate-pass" : "gate-fail"}>
            {gateResult.passed ? "passed" : `failed (${gateResult.failures.length})`} · rows{" "}
            {gateResult.rows} · empty {gateResult.empty} · unique{" "}
            {gateResult.uniqueValues}
          </span>
        ) : null}
      </div>

      {gateResult && gateResult.failures.length > 0 ? (
        <ul className="gate-failures">
          {gateResult.failures.map((failure, index) => (
            <li key={`${failure}-${index}`}>{failure}</li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
