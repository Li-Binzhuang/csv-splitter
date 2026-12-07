import { useState } from "react";
import { gate, reportUrl, type GateResponse } from "../lib/api";
import { formatError } from "../lib/errors";
import { REPORT_KINDS, reportSpec } from "../lib/reportkinds";
import { reportFailureText, reportRoot, stripReportRoot } from "../lib/reportpaths";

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

  const [shown, setShown] = useState("");

  const show = (specTextValue: string) => {
    setError("");
    const next = reportUrl(path, { specText: specTextValue.trim() || "summary", format });
    setUrl(next);
    // The backend prints the absolute source path; the reader only needs the file name.
    // Fetch it here so the cleaned copy can be shown instead of the raw response.
    void fetch(next)
      .then(async (response) => {
        const text = await response.text();
        if (!response.ok) {
          setShown("");
          setError(reportFailureText(response.status, text));
          return;
        }
        setShown(stripReportRoot(text, reportRoot(text, path)));
      })
      // A rejected fetch is a network failure, and a blank box told the reader nothing.
      .catch((problem) => {
        setShown("");
        setError(reportFailureText(0, problem instanceof Error ? problem.message : String(problem)));
      });
  };

  const renderReport = () => show(specText);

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
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="report-panel">
      <h2>报表与门禁</h2>
      {error ? <div className="error">{error}</div> : null}

      {/* One button per report: nobody should have to learn `summary / columns,b`. */}
      <div className="report-kinds">
        {REPORT_KINDS.map((kind) => (
          <button
            key={kind.id}
            className={specText === reportSpec(kind) ? "chip active" : "chip"}
            title={kind.hint}
            onClick={() => {
              setSpecText(reportSpec(kind));
              show(reportSpec(kind));
            }}
          >
            {kind.label}
          </button>
        ))}
      </div>
      <p className="hint">
        {REPORT_KINDS.find((kind) => kind.id === specText)?.hint ?? "下面可以手写更复杂的报告"}
      </p>
      <details className="report-advanced">
        <summary>高级：手写报告表达式</summary>
        <div className="report-controls">
        <label>
          报告内容
          <input
            value={specText}
            placeholder="summary,columns,quality"
            onChange={(event) => setSpecText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") renderReport();
            }}
            size={34}
          />
        </label>
        <label>
          输出格式
          <select
            value={format}
            onChange={(event) => setFormat(event.target.value as "html" | "md")}
          >
            <option value="html">html</option>
            <option value="md">md</option>
          </select>
        </label>
        <button onClick={renderReport} disabled={busy}>
          渲染
        </button>
        </div>
      </details>

      {url ? (
        <iframe
          className="report-frame"
          title="csvx 报表"
          src={shown ? undefined : url}
          srcDoc={shown || undefined}
        />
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
          运行门禁
        </button>
        {gateResult ? (
          <span className={gateResult.passed ? "gate-pass" : "gate-fail"}>
            {gateResult.passed ? "通过" : `未通过（${gateResult.failures.length} 项）`} ·{" "}
            {gateResult.rows.toLocaleString()} 行 · {gateResult.empty.toLocaleString()} 个空值 ·{" "}
            {gateResult.uniqueValues.toLocaleString()} 个不同值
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
