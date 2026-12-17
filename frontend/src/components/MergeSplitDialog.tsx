import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { concatFiles, job, schema, startPartition, startSplit, mergeArchive, listFiles } from "../lib/api";
import {
  defaultMergeSelection,
  mergeHint,
  chunkArchiveName,
  mergedOutputName,
  partitionArchiveName,
  SPLIT_FORMATS,
  splitArchiveTarget,
  splitSizeBytes,
  type SplitFormat,
} from "../lib/merge";
import { formatError } from "../lib/errors";

/** 格式名就是它们自己的名字（gzip、zstd…），翻译反而认不出来；括号里是后端口令。 */
const FORMAT_LABELS: Record<SplitFormat, string> = {
  none: "不压缩（none）",
  gz: "gzip（gz）",
  zst: "zstd（zst）",
  bz2: "bzip2（bz2）",
  xz: "xz（xz）",
  zip: "zip（zip）",
};

interface Props {
  path: string;
  files: string[];
  onClose: () => void;
  onOpenFile: (path: string) => void;
}

async function waitForJob(id: string, onProgress: (text: string) => void): Promise<string> {
  for (let attempt = 0; attempt < 600; attempt += 1) {
    const state = await job(id);
    if (state.state === "done") {
      return state.messages?.join(" · ") ?? "完成";
    }
    if (state.state === "error" || state.error) throw new Error(state.error || "任务失败");
    onProgress(`处理中… ${Math.round((state.fraction ?? 0) * 100)}%`);
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error("任务超时；后台仍在运行");
}

async function waitForJobState(id: string, onProgress: (text: string) => void) {
  for (let attempt = 0; attempt < 600; attempt += 1) {
    const state = await job(id);
    if (state.state === "done") return state;
    if (state.state === "error" || state.error) throw new Error(state.error || "任务失败");
    onProgress(`处理中… ${Math.round((state.fraction ?? 0) * 100)}%`);
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error("任务超时；后台仍在运行");
}

// Three file-level operations: merge several CSVs into one, partition the sheet by a
// column, split it into blocks, or reassemble a block archive back into one CSV.
export function MergeSplitDialog({ path, files, onClose, onOpenFile }: Props) {
  const [tab, setTab] = useState<"merge" | "split" | "chunks" | "mergearchive">("merge");
  const [selected, setSelected] = useState<string[]>(() => defaultMergeSelection(files));
  const [out] = useState(() => mergedOutputName(selected));
  const [by, setBy] = useState("");
  const [columns, setColumns] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  // 「按块数拆分」的三个字段：块数、压缩格式、级别（无压缩时级别灰着）。
  const [chunks, setChunks] = useState(1000);
  const [format, setFormat] = useState<SplitFormat>("none");
  // 输出名跟着输入走，但用户能改：批量跑时同一个表要拆好几份（不同块数/格式）。
  const [archiveName, setArchiveName] = useState(() => chunkArchiveName(path));
  // 两种拆法二选一：按块数（要几份）或按大小（每份不超过多少 MB）。
  const [splitMode, setSplitMode] = useState<"blocks" | "size">("blocks");
  const [sizeMb, setSizeMb] = useState(8);
  const [level, setLevel] = useState(3);
  const [splitConflict, setSplitConflict] = useState(false);
  // 「从归档拼回」只有两个字段：归档（从目录里的 .tar/.zip 选）与输出 CSV（可改）。
  const [archives, setArchives] = useState<string[]>([]);
  const [archive, setArchive] = useState("");
  const [mergeOut, setMergeOut] = useState("");
  const [mergeConflict, setMergeConflict] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    schema(path)
      .then((sheet) => {
        if (!alive) return;
        const names = sheet.columns.map((column) => column.name);
        setColumns(names);
        setBy((current) => current || names[0] || "");
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const loadArchives = async (prefer?: string) => {
    try {
      const listing = await listFiles(".", 100, "tar,zip,tgz,gz");
      const names = listing.files.map((entry) => entry.path || entry.name || "").filter(Boolean);
      setArchives(names);
      if (prefer && names.includes(prefer)) {
        setArchive(prefer);
        setMergeOut(mergedOutputName([prefer]));
      } else {
        setArchive((current) => current || names[0] || "");
        setMergeOut((current) => current || (names[0] ? mergedOutputName([names[0]]) : ""));
      }
    } catch {
      // A directory with no archives is a normal state, not an error worth a red line.
    }
  };

  useEffect(() => {
    void loadArchives();
    // Loaded once on mount; a split that creates a new archive refreshes it explicitly.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const toggle = (name: string) => {
    setSelected((current) =>
      current.includes(name) ? current.filter((entry) => entry !== name) : [...current, name],
    );
  };

  const runMerge = async () => {
    if (selected.length < 2) return;
    setBusy(true);
    setError("");
    try {
      const started = await concatFiles({ paths: selected, out });
      const message = await waitForJob(started.job, setStatus);
      setStatus(`已合并 ${selected.length} 份：${message} · ${out}`);
      onOpenFile(out);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const runSplit = async () => {
    if (!by) return;
    setBusy(true);
    setError("");
    const archive = partitionArchiveName(path);
    try {
      const started = await startPartition({ path, by, out: archive });
      const message = await waitForJob(started.job, setStatus);
      setStatus(`已按 ${by} 拆分：${message} · ${archive}`);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const runSplitChunks = async (overwrite = false) => {
    setBusy(true);
    setError("");
    setSplitConflict(false);
    const archive = splitArchiveTarget(archiveName, path);
    try {
      const started = await startSplit({
        path,
        out: archive,
        splits: Math.max(1, chunks),
        format,
        level: format === "none" ? 0 : level,
        ...(splitMode === "size" ? { size: splitSizeBytes(sizeMb) } : {}),
        overwrite,
      });
      const message = await waitForJob(started.job, setStatus);
      const how = splitMode === "size" ? `每卷不超过 ${sizeMb} MB` : `按 ${Math.max(1, chunks)} 块`;
      setStatus(`已${how}拆分：${message} · ${archive}`);
      // The archive did not exist when this dialog opened; the 「从归档拼回」 list must see it.
      await loadArchives(archive);
    } catch (problem) {
      const text = formatError(problem);
      if (text.includes("already exists")) {
        setSplitConflict(true);
        setError("这个归档名已经存在（上一轮留下的）。删除旧文件或点下面的「替换已有归档」。");
      } else {
        setError(text);
      }
    } finally {
      setBusy(false);
    }
  };

  const runMergeArchive = async (overwrite = false) => {
    if (!archive || !mergeOut.trim()) return;
    setBusy(true);
    setError("");
    setMergeConflict(false);
    try {
      const started = await mergeArchive({ path: archive, out: mergeOut.trim(), overwrite });
      const state = await waitForJobState(started.job, setStatus);
      const absolute = state.output ?? mergeOut;
      // Keep the dialog open: the requirement is to report the chunk/record counts and the
      // absolute path here; jumping to another tab would hide the sentence just written.
      setStatus(`已拼回：${state.messages?.join(" · ") ?? "完成"} → ${absolute}`);
    } catch (problem) {
      const text = formatError(problem);
      if (text.includes("already exists")) {
        setMergeConflict(true);
        setError("这个 CSV 已经存在（上一轮留下的）。换个名字，或点下面的「替换已有文件」。");
      } else {
        setError(text);
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog merge-dialog" role="dialog" aria-modal="true" aria-labelledby="merge-split-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="merge-split-dialog-title">合并 / 拆分文件</h2>
        <div className="clean-tabs">
          <button className={tab === "merge" ? "chip active" : "chip"} onClick={() => setTab("merge")}>
            合并多份表
          </button>
          <button className={tab === "split" ? "chip active" : "chip"} onClick={() => setTab("split")}>
            按列拆分
          </button>
          <button className={tab === "chunks" ? "chip active" : "chip"} onClick={() => setTab("chunks")}>
            按块数拆分
          </button>
          <button className={tab === "mergearchive" ? "chip active" : "chip"} onClick={() => setTab("mergearchive")}>
            从归档拼回
          </button>
        </div>

        {tab === "merge" ? (
          <>
            <label>
              选择要合并的表（按表头拼接）
              <div className="merge-files">
                {files.map((name) => (
                    <label key={name}>
                      <input
                        type="checkbox"
                        checked={selected.includes(name)}
                        onChange={() => toggle(name)}
                      />
                      {name}
                    </label>
                  ))}
              </div>
            </label>
            <p className="hint">
              {mergeHint(selected.length)} → {out}（原始文件不变）
            </p>
            <div className="clean-actions">
              <button onClick={onClose}>取消</button>
              <button className="primary" disabled={busy || selected.length < 2} onClick={() => void runMerge()}>
                合并并打开
              </button>
            </div>
          </>
        ) : tab === "chunks" ? (
          <>
            <label>
              拆分方式
              <select
                value={splitMode}
                onChange={(event) => setSplitMode(event.target.value as "blocks" | "size")}
                aria-label="拆分方式"
              >
                <option value="blocks">按块数（平均分成几份）</option>
                <option value="size">按大小（每卷不超过几 MB）</option>
              </select>
            </label>
            {splitMode === "blocks" ? (
              <label>
                拆成几块
                <input
                  type="number"
                  min={1}
                  value={chunks}
                  onChange={(event) => setChunks(Math.max(1, Number(event.target.value) || 1))}
                  aria-label="拆成几块"
                />
              </label>
            ) : (
              <label title="每卷的目标上限；实际会按记录边界切，单卷可能略小于或略大于它">
                每卷不超过（MB）
                <input
                  type="number"
                  min={0.1}
                  step={0.1}
                  value={sizeMb}
                  onChange={(event) => setSizeMb(Math.max(0.1, Number(event.target.value) || 0.1))}
                  aria-label="每卷不超过多少 MB"
                />
              </label>
            )}
            <label>
              压缩格式
              <select
                value={format}
                onChange={(event) => setFormat(event.target.value as SplitFormat)}
                aria-label="压缩格式"
              >
                {SPLIT_FORMATS.map((name) => (
                  <option key={name} value={name}>
                    {FORMAT_LABELS[name]}
                  </option>
                ))}
              </select>
            </label>
            <label
              title={format === "none" ? "没选压缩格式，压缩级别不适用" : "1–9；越大越慢、文件越小"}
            >
              压缩级别
              <input
                type="number"
                min={1}
                max={9}
                value={level}
                disabled={format === "none"}
                onChange={(event) => setLevel(Math.min(9, Math.max(1, Number(event.target.value) || 1)))}
                aria-label="压缩级别"
              />
            </label>
            <p className="hint">
              {format === "none"
                ? "压缩级别灰着：没选压缩格式，这个参数不适用。"
                : `压缩级别 ${level}：1 最快、9 最小。`}
            </p>
            <label>
              输出归档
              <input
                value={archiveName}
                placeholder={chunkArchiveName(path)}
                onChange={(event) => setArchiveName(event.target.value)}
                aria-label="输出归档路径"
              />
            </label>
            <p className="hint">原始文件不变；同名归档会拒绝覆盖，点「替换已有归档」才替换。</p>
            <div className="clean-actions">
              <button onClick={onClose}>取消</button>
              <button className="primary" disabled={busy} onClick={() => void runSplitChunks()}>
                开始按块数拆分
              </button>
            </div>
          </>
        ) : tab === "mergearchive" ? (
          <>
            <label>
              要拼回的归档
              <select
                value={archive}
                onChange={(event) => {
                  setArchive(event.target.value);
                  setMergeOut(mergedOutputName([event.target.value]));
                  setMergeConflict(false);
                }}
                aria-label="要拼回的归档"
              >
                {archives.length === 0 ? (
                  <option value="">这个目录里没有 .tar/.zip 归档</option>
                ) : (
                  archives.map((name) => (
                    <option key={name} value={name}>
                      {name}
                    </option>
                  ))
                )}
              </select>
            </label>
            <label>
              输出 CSV
              <input
                value={mergeOut}
                onChange={(event) => setMergeOut(event.target.value)}
                aria-label="输出 CSV 路径"
              />
            </label>
            <p className="hint">
              分片按 manifest 顺序拼回；输出已存在会<b>拒绝覆盖</b>，点「替换已有文件」才替换。
            </p>
            <div className="clean-actions">
              <button onClick={onClose}>取消</button>
              <button className="primary" disabled={busy || !archive || !mergeOut.trim()} onClick={() => void runMergeArchive()}>
                从归档拼回
              </button>
            </div>
          </>
        ) : (
          <>
            <label>
              按哪一列拆分成多个表
              <select value={by} onChange={(event) => setBy(event.target.value)}>
                {columns.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            <p className="hint">
              输出 {partitionArchiveName(path)}：tar 内每个取值一份 CSV；原表不变。
            </p>
            <div className="clean-actions">
              <button onClick={onClose}>取消</button>
              <button className="primary" disabled={busy || !by} onClick={() => void runSplit()}>
                开始拆分
              </button>
            </div>
          </>
        )}

        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
        {mergeConflict ? (
          <div className="clean-actions">
            <button className="primary" disabled={busy} onClick={() => void runMergeArchive(true)}>
              替换已有文件
            </button>
            <button onClick={onClose}>取消</button>
          </div>
        ) : null}
        {splitConflict ? (
          <div className="clean-actions">
            <button className="primary" disabled={busy} onClick={() => void runSplitChunks(true)}>
              替换已有归档
            </button>
            <button onClick={onClose}>取消</button>
          </div>
        ) : null}
      </section>
    </div>
  );
}
