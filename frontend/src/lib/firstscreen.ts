// The first screen decides whether someone stays. Right now an empty folder is a dead
// end: it explains the situation and offers nothing to click, so the only way forward is
// to guess that ⚙ has a directory field in it.

export type LandingAction =
  | "create-sample"
  | "open-first"
  | "recent"
  | "choose-folder"
  | "none";

export interface LandingPlan {
  /** One sentence, in the order a person reads it: what happened, then what to do. */
  text: string;
  action: LandingAction;
  label: string;
}

export interface LandingInput {
  /** The directory could not be listed at all. */
  loadError: string;
  /** How many csv/tsv files the directory has. */
  fileCount: number;
  /** Every tab was closed on purpose, so "reopen" is the right verb. */
  landing: boolean;
  /** A recent file exists to reopen. */
  hasRecent: boolean;
}

export function landingPlan(input: LandingInput): LandingPlan {
  if (input.loadError) {
    return {
      text: `无法读取目录：${input.loadError}`,
      action: "choose-folder",
      label: "换一个目录…",
    };
  }
  if (input.fileCount === 0) {
    return {
      // A first run has no file to open, so the screen offers one: `create-sample` asks the server to write the same
      // sheet `csvx demo` produces and opens it. Without that the only way forward was to find a CSV on disk first,
      // which is a dead end for someone who just installed the tool to look at it.
      // 空态也说一句这台机器还能干什么：只开一张表的人永远撞不到「目录体检」，
      // 而它正是「表多的时候」最值钱的能力（12-15 判据：30 秒内知道这台机器还能干这个）。
      text:
        "这个文件夹里还没有表格。先看一个示例（会在当前文件夹里生成 orders.csv，不覆盖已有文件），" +
        "或换成你自己的文件夹；表多起来之后，右上角「目录体检」能一次看完并排好序。",
      action: "create-sample",
      label: "先看一个示例",
    };
  }
  if (input.landing) {
    return {
      text: "标签已全部关闭——重新打开一个就行。",
      action: input.hasRecent ? "recent" : "open-first",
      label: input.hasRecent ? "重新打开最近的文件" : "打开第一个文件",
    };
  }
  return { text: "正在自动打开文件…", action: "none", label: "" };
}
