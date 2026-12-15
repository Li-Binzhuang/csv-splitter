// 批量转换：一个目录里编码不一样的 CSV，一次统一到 UTF-8，**只写到新目录**。
//
// 红线：批量动作绝不原地改。所以这里只做三件事——拼目标路径、拒绝重名、把每张的成败翻译成人话。
// 真正的写入由后端 `/convert` 做（一次一张，逐张返回成败）。

export interface BatchTask {
  path: string;
  /** 目标路径（新目录里同名）。 */
  out: string;
  /** 不能做的原因；有值就不发请求。 */
  blocked?: string;
}

export interface BatchResult {
  path: string;
  out: string;
  ok: boolean;
  /** 成功时是给用户看的一句话；失败时是原因。 */
  message: string;
}

/** 目标目录名带时间戳：连跑两次不会互相覆盖，也不会覆盖上一次的结果。 */
export function batchDirName(now: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `utf8-${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
}

function baseName(path: string): string {
  return path.split("/").pop() ?? path;
}

/**
 * 目标路径 = `<dir>/<原文件名>`。重名（同一目录里两个文件同名不同目录）会让后一个**覆盖前一个**，
 * 而「批量 + 悄悄覆盖」正是要禁止的，所以重复的直接标成 blocked 并说清楚撞了谁。
 */
export function batchTargets(paths: readonly string[], dir: string): BatchTask[] {
  const taken = new Map<string, string>();
  return paths.map((path) => {
    const out = `${dir}/${baseName(path)}`;
    const previous = taken.get(out);
    if (previous) {
      return { path, out, blocked: `目标名和 ${previous} 撞了（同名不同目录），这次不转，改名后再来` };
    }
    taken.set(out, path);
    return { path, out };
  });
}

/** 失败原因要能直接照着做：编码不支持 / 目标重名 / 磁盘写满 / 其他由后端句子兜底。 */
export function batchFailureReason(detail: string): string {
  const text = detail.trim();
  if (/unknown encoding/i.test(text)) return "不支持这个源编码：换一个（或选「自动识别」）";
  if (/already exists|已存在/i.test(text)) return "新目录里已经有同名文件：换一个目录名再跑";
  if (/No space left|ENOSPC|磁盘/i.test(text)) return "磁盘空间不足：清出空间后重试";
  if (/out must stay inside root/i.test(text)) return "目标目录在服务目录之外：换个目录名（或先建好这个目录）";
  if (text === "") return "后端没有给出原因（这本身是个缺陷）";
  return text;
}

export function batchSummary(results: readonly BatchResult[]): string {
  if (results.length === 0) return "还没有开始";
  const ok = results.filter((result) => result.ok).length;
  const failed = results.length - ok;
  return failed === 0 ? `${ok} 张全部转好了` : `${ok} 张转好，${failed} 张没转成（下面逐条写了原因）`;
}

/** 看不了的表的理由：把后端那句英文翻成能照着做的一句，并保留「这张表还在，只是体检看不了」。 */
export function unreadableReason(detail: string): string {
  if (/utf-16/i.test(detail)) {
    return "这张表是 UTF-16 编码，体检需要随机读，只能整表转码——可以先批量转成 UTF-8 再看";
  }
  const text = detail.trim();
  return text === "" ? "读这张表时后端没有给原因（这本身是个缺陷）" : text;
}

/**
 * 一次批量转换只用一个目录名。界面在结果里写「新目录 utf8-…」，那串必须**就是文件真正落进去的那个**：
 * 名字在渲染时才现算的话，转换中每刷新一次就会换一串，用户照着一串找不到文件。
 */
export function batchRunDir(frozen: string | null, now: Date): string {
  return frozen !== null && frozen !== "" ? frozen : batchDirName(now);
}

/**
 * 按了「停下来」之后要说的一句话。
 *
 * 用户按下停止时最怕的不是「没转完」，而是**不知道已经转好的算不算数**——所以这句话必须
 * 先说「已转好的可以保留」，再说「剩下几张没转」。只说「已取消」等于把已经产出的文件悬在半空。
 */
export function batchStopSentence(converted: number, skipped: number, dir: string): string {
  if (converted === 0) return `已经停下来：这张都没转，新目录 ${dir}/ 里是空的`;
  const tail = skipped > 0 ? `；剩下 ${skipped} 张没有转` : "";
  // 不要用 ** 加粗：这是**显示给用户的一句话**，星号会原样出现在界面上（和之前那次 markdown 泄漏同一类）。
  return `已停下来：转好的 ${converted} 张在 ${dir}/ 里，已完成，可保留${tail}`;
}

/** 停下时每条成功记录的尾巴：让用户逐条确认「这一张已经落盘了」。 */
export function keptNote(stopped: boolean): string {
  return stopped ? "（已完成，可保留）" : "";
}
