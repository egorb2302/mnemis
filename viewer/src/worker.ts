import { parseReport, ReportError } from "./strict";

type Input = { id: number; buffer: ArrayBuffer };

self.onmessage = (event: MessageEvent<Input>) => {
  const { id, buffer } = event.data;
  try {
    const model = parseReport(new Uint8Array(buffer));
    self.postMessage({ id, ok: true, model });
  } catch (e) {
    if (e instanceof ReportError) {
      self.postMessage({ id, ok: false, code: e.code, message: e.message });
    } else {
      self.postMessage({
        id,
        ok: false,
        code: "REPORT_INVALID",
        message: "Invalid report format",
      });
    }
  }
};
