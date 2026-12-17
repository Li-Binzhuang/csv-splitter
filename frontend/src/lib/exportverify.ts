// The sentence under an export when 「导出后校验」 is ticked. The backend does the work
// (split → merge → byte compare); this only picks its result out of the job messages.
export function verifyResultLine(messages: readonly string[] | undefined): string | null {
  for (const message of messages ?? []) {
    if (message.startsWith("校验通过") || message.startsWith("校验失败")) return message;
  }
  return null;
}
