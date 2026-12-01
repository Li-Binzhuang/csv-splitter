import { useState } from "react";
import { favCountLabel, favEmptyHint, favLabel, type FilterFavourite } from "../lib/filterfav";
import { favDeleteCount, favDeletePrompt } from "../lib/favdelete";
import { favOverwriteCount, favOverwritePrompt } from "../lib/favoverwrite";

interface Props {
  clauses: string[];
  mode: "all" | "any";
  favourites: FilterFavourite[];
  onCreate: (name: string, clauses: string[], mode: "all" | "any") => void;
  onApply: (fav: FilterFavourite) => void;
  onDelete: (name: string) => void;
  onClose: () => void;
}

// Save the current filter set under a name and reapply it later. Ordering and
// the journal are untouched; only the filter clauses and all/any mode change.
export function FilterFavouritesDialog({
  clauses,
  mode,
  favourites,
  onCreate,
  onApply,
  onDelete,
  onClose,
}: Props) {
  const [name, setName] = useState("");
  const [pendingDelete, setPendingDelete] = useState("");
  const [pendingOverwrite, setPendingOverwrite] = useState("");

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog fav-dialog" onClick={(event) => event.stopPropagation()}>
        <h2>筛选收藏夹 <span className="hint">{favCountLabel(favourites.length)}</span></h2>
        <p className="hint">
          当前 {clauses.length} 条筛选（{mode === "any" ? "任一" : "全部"}）；收藏后只替换筛选，不影响排序与数据。
        </p>
        <div className="dialog-grid">
          <input value={name} placeholder="收藏名，如：CDMX 大单" onChange={(event) => setName(event.target.value)} />
          <button
            className="primary"
            disabled={!name.trim() || clauses.length === 0}
            onClick={() => {
              const clean = name.trim();
              if (favourites.some((fav) => fav.name === clean) && pendingOverwrite !== clean) {
                setPendingOverwrite(clean);
                return;
              }
              onCreate(clean, clauses, mode);
              setPendingOverwrite("");
              setName("");
            }}
          >
            收藏当前筛选
          </button>
        </div>
        {pendingOverwrite ? (
          <div className="hint">
            {favOverwritePrompt(pendingOverwrite)}确认项 {favOverwriteCount()}。
            <button className="button-link" onClick={() => setPendingOverwrite("")}>取消</button>
          </div>
        ) : null}
        {favourites.length === 0 ? (
          <p className="hint">{favEmptyHint()}</p>
        ) : (
          <div className="groups-list">
            {favourites.map((fav) => (
              <div className="group-item" key={fav.name}>
                <strong>{fav.name}</strong>
                <span className="hint">{favLabel(fav)}</span>
                <button className="button-link" onClick={() => onApply(fav)}>
                  套用
                </button>
                {pendingDelete === fav.name ? (
                  <>
                    <span className="hint">{favDeletePrompt(fav.name)}确认项 {favDeleteCount()}。</span>
                    <button
                      className="button-link"
                      onClick={() => {
                        onDelete(fav.name);
                        setPendingDelete("");
                      }}
                    >
                      确认删除
                    </button>
                    <button className="button-link" onClick={() => setPendingDelete("")}>取消</button>
                  </>
                ) : (
                  <button className="button-link" onClick={() => setPendingDelete(fav.name)}>
                    删除
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
