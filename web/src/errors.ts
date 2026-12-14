export const CONNECTION_CODES = [
  "CONNECTION_LOST",
  "WINDOW_CLOSED",
  "RECORDER_TIMEOUT",
  "RECORDER_CLOSED",
  "SESSION_CHANGED",
] as const;

export type ConnectionCode = (typeof CONNECTION_CODES)[number];

export const LEGACY_CODES: Record<string, string> = {
  "Recorder is not responding": "RECORDER_TIMEOUT",
  "Recorder window is closed": "RECORDER_CLOSED",
  "Lost connection to the recorder. Start it again.": "CONNECTION_LOST",
  "The window is closed. Reopen it from the tray.": "WINDOW_CLOSED",
};

export class BridgeError extends Error {
  code: string;
  constructor(code: string, message: string) {
    super(message);
    this.name = "BridgeError";
    this.code = code;
  }
}

export function isConnectionCode(code: string | undefined | null): boolean {
  return !!code && (CONNECTION_CODES as readonly string[]).includes(code);
}

export function codeOf(reply: { code?: string; error?: string }): string {
  if (reply.code) return reply.code;
  if (reply.error && LEGACY_CODES[reply.error]) return LEGACY_CODES[reply.error];
  return "REQUEST_FAILED";
}

export function connectionMessage(message: string, lastReply: string): string {
  return (
    message +
    (lastReply ? " Last reply at " + lastReply + "." : "") +
    " Unsaved history may be lost."
  );
}

export function errorFromReply(reply: {
  code?: string;
  error?: string;
}): BridgeError | undefined {
  if (!reply.error) return undefined;
  return new BridgeError(codeOf(reply), reply.error);
}
