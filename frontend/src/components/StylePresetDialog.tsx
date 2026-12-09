import { DialogKeys } from "./DialogKeys";
import { STYLE_PRESETS, appliedClasses, presetSummary, type StylePreset } from "../lib/stylepreset";

interface Props {
  current: string;
  onPick: (id: string) => void;
  onClose: () => void;
}

// Pick a table appearance. Each row previews exactly the classes it would add,
// so what you see is what the grid gets.
export function StylePresetDialog({ current, onPick, onClose }: Props) {
  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog preset-dialog" role="dialog" aria-modal="true" aria-labelledby="style-preset-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="style-preset-dialog-title">表格样式</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <p className="hint">当前：{presetSummary(current)}；样式只改外观，不动数据和打印设置。</p>

        <ul className="preset-list" aria-label="可选样式">
          {STYLE_PRESETS.map((preset) => (
            <li key={preset.id}>
              <button
                className={preset.id === current ? "preset-row active" : "preset-row"}
                data-preset-row={preset.id}
                aria-pressed={preset.id === current}
                onClick={() => onPick(preset.id)}
              >
                <span className="preset-preview" aria-hidden>
                  <PresetPreview preset={preset} />
                </span>
                <span className="preset-text">
                  <strong>{preset.label}</strong>
                  <span className="hint">{preset.hint}</span>
                </span>
                <span className="preset-count" title="这个样式会加到表格上的类名">
                  {appliedClasses(preset.id).length} 个样式
                </span>
              </button>
            </li>
          ))}
        </ul>

        <footer className="dialog-actions">
          <span className="hint">选择立即生效，并按表记住。</span>
          <button className="link-button" onClick={onClose}>
            完成
          </button>
        </footer>
      </section>
    </div>
  );
}

/** A 3×3 mini grid painted with the same classes the real grid would get. */
function PresetPreview({ preset }: { preset: StylePreset }) {
  return (
    <span className={`preset-mini ${preset.classes.join(" ")}`}>
      {Array.from({ length: 9 }, (_, index) => (
        <span key={index} className={index < 3 ? "mini-head" : "mini-cell"} />
      ))}
    </span>
  );
}
