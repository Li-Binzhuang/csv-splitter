// One CDP connection helper, so each E2E script stops growing its own copy of connect/send/evaluate.
//
// The copies had already drifted: some retried 40 times, some 60; some threw on an exception inside the
// page, some returned undefined and let the caller fail with a confusing message.

/** Connect to the page target on `cdp` (e.g. http://127.0.0.1:9333) and return { send, evaluate, close }. */
export async function connect(cdp, { attempts = 60, waitMs = 250 } = {}) {
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    try {
      const list = await (await fetch(`${cdp}/json/list`)).json();
      const page = list.find((item) => item.type === "page");
      if (page) {
        const socket = new WebSocket(page.webSocketDebuggerUrl);
        await new Promise((resolve, reject) => {
          socket.onopen = resolve;
          socket.onerror = reject;
        });
        return wrap(socket);
      }
    } catch {
      // Chrome is still starting; the loop is the retry.
    }
    await new Promise((resolve) => setTimeout(resolve, waitMs));
  }
  throw new Error(`no Chrome page target on ${cdp}`);
}

function wrap(socket) {
  let id = 0;
  const pending = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (!message.id || !pending.has(message.id)) return;
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    message.error ? reject(new Error(JSON.stringify(message.error))) : resolve(message.result);
  };
  const send = (method, params = {}) => {
    id += 1;
    const mine = id;
    socket.send(JSON.stringify({ id: mine, method, params }));
    return new Promise((resolve, reject) => pending.set(mine, { resolve, reject }));
  };
  const evaluate = async (expression) => {
    const result = await send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    }
    return result.result?.value;
  };
  return { send, evaluate, close: () => socket.close() };
}
