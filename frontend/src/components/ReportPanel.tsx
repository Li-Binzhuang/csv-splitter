import { useRef, useState } from "react";
import { gate, reportUrl, type GateResponse } from "../lib/api";
import { formatError } from "../lib/errors";
import { REPORT_KINDS, reportSpec } from "../lib/reportkinds";
import { reportBudgetSeconds, reportFailureText, reportRoot, reportTimeoutText, stripReportRoot } from "../lib/reportpaths";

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
  // A report on a big sheet can take a while; before this it simply never gave up, and the
  // reader had nothing to click. Twenty seconds, and a 取消 to stop early.
  const [rendering, setRendering] = useState(false);
  // What the last render asked for: a failure offers 重试, and 重试 must ask for the same
  // report rather than whatever the buttons say now.
  const [askedSpec, setAskedSpec] = useState("");
  const abortRef = useRef<AbortController | null>(null);

  const cancelRender = () => {
    abortRef.current?.abort();
    abortRef.current = null;
    setRendering(false);
  };

  const show = (specTextValue: string) => {
    setError("");
    setAskedSpec(specTextValue);
    abortRef.current?.abort();
    const controller = new AbortController();
    abortRef.current = controller;
    setRendering(true);
    const budget = reportBudgetSeconds(specTextValue);
    const timer = globalThis.setTimeout(() => controller.abort("timeout"), budget * 1000);
    const next = reportUrl(path, { specText: specTextValue.trim() || "summary", format });
    setUrl(next);
    // The backend prints the absolute source path; the reader only needs the file name.
    // Fetch it here so the cleaned copy can be shown instead of the raw response.
    void fetch(next, { signal: controller.signal })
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
        // `abort("timeout")` and the 取消 button both land here; they are not the same thing.
        const reason = controller.signal.reason;
        if (reason === "timeout") {
          setError(reportTimeoutText(budget));
        } else if (problem instanceof DOMException && problem.name === "AbortError") {
          setError("已取消这次生成");
        } else {
          setError(reportFailureText(0, problem instanceof Error ? problem.message : String(problem)));
        }
      })
      .finally(() => {
        globalThis.clearTimeout(timer);
        if (abortRef.current === controller) abortRef.current = null;
        setRendering(false);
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
      {error ? (
        <div className="error">
          {error}
          <button className="link-button" onClick={() => show(askedSpec || specText)} disabled={rendering}>
            重试
          </button>
        </div>
      ) : null}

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
        <button onClick={renderReport} disabled={busy || rendering}>
          {rendering ? "生成中…" : "渲染"}
        </button>
        {rendering ? (
          <button className="link-button" onClick={cancelRender}>
            取消
          </button>
        ) : null}
        </div>
      </details>

      {url ? (
        <p className="hint report-glossary">
          报告正文由后端按报告格式生成，里面出现的英文是它的字段名（rows / columns / sampled），不是漏翻。
          报告里「采样」那一列，是这一列的统计用了多少行样本；「明细」后面的数字是取了几行明细。
          两者都不是整张表的行数——整表行数在「概览」里写着。
        </p>
      ) : null}
      {url ? (
        <iframe
          className="report-frame"
          title="csvx 报表"
          src={shown ? undefined : url}
          srcDoc={shown || undefined}
        />
      ) : (
        <p className="hint">点上面的报告按钮，后端生成后在这里显示。</p>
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
