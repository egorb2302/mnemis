import { expect, test } from "bun:test";
import {
  BridgeError,
  codeOf,
  connectionMessage,
  errorFromReply,
  isConnectionCode,
} from "../src/errors";

test("structured connection codes replace fragile text matching", () => {
  for (const code of [
    "CONNECTION_LOST",
    "WINDOW_CLOSED",
    "RECORDER_TIMEOUT",
    "RECORDER_CLOSED",
    "SESSION_CHANGED",
  ]) {
    expect(isConnectionCode(code)).toBe(true);
    expect(codeOf({ code, error: "anything" })).toBe(code);
  }
  expect(isConnectionCode("REQUEST_FAILED")).toBe(false);
  expect(isConnectionCode(undefined)).toBe(false);
});

test("legacy message fallback stays conservative", () => {
  expect(codeOf({ error: "Recorder is not responding" })).toBe(
    "RECORDER_TIMEOUT",
  );
  expect(codeOf({ error: "Recorder window is closed" })).toBe(
    "RECORDER_CLOSED",
  );
  expect(codeOf({ error: "Lost connection to the recorder. Start it again." })).toBe(
    "CONNECTION_LOST",
  );
  expect(codeOf({ error: "Some other failure" })).toBe("REQUEST_FAILED");
  expect(errorFromReply({})).toBeUndefined();
});

test("connection errors carry the last reply time and warning", () => {
  const error = errorFromReply({
    code: "SESSION_CHANGED",
    error: "The session changed. Open the window again.",
  });
  expect(error).toBeInstanceOf(BridgeError);
  expect(error!.code).toBe("SESSION_CHANGED");
  expect(connectionMessage("Lost connection", "12:30:01")).toBe(
    "Lost connection Last reply at 12:30:01. Unsaved history may be lost.",
  );
  expect(connectionMessage("Lost connection", "")).toBe(
    "Lost connection Unsaved history may be lost.",
  );
});
