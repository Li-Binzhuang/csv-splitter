// The first screen most people actually meet is not the empty folder — it is the server they have not started yet. Until now
// that screen said 「连不上本地服务 · 先运行 csvx serve，再刷新这一页」: the command is there, in prose, and has to be retyped by
// hand from a page they are reading in another window.
//
// A command you can copy is the difference between "I know what to do" and "I did it".

export interface ServeInvocation {
  /** The whole command, ready to paste into a terminal. */
  command: string;
  /** What each part means, one line each, in the order they appear. */
  notes: string[];
  /** Where it will serve from, in words. */
  where: string;
}

/**
 * The command to start a server for this page.
 *
 * `apiBase` is whatever the page is already pointing at (storage wins over the default), so the command matches the address
 * the page will call: telling someone to run a command on the default port while the page waits on another one is how a
 * "it still doesn't work" round trip starts.
 */
export function serveInvocation(apiBase: string, root = "."): ServeInvocation {
  let host = "127.0.0.1";
  let port = "8765";
  try {
    const url = new URL(apiBase);
    if (url.hostname) host = url.hostname;
    if (url.port) port = url.port;
  } catch {
    // A half-typed address in storage is not worth an error: the defaults are the documented ones.
  }
  return {
    command: `csvx serve --root ${root} --addr ${host}:${port}`,
    notes: [
      `--root ${root}：把当前目录当作要展示的文件夹，表格放在这里`,
      `--addr ${host}:${port}：页面正在这个地址上找服务`,
    ],
    where: root === "." ? "当前目录" : root,
  };
}

/** One line under the command: what to expect once it is running. */
export function serveStartedHint(apiBase: string): string {
  return `看到「csvx API on ${apiBase}」就说明起来了，回来点「重试」即可。`;
}
