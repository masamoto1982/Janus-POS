import { describe, expect, it } from "vitest";
import { NOTES } from "./notes";

/// 仕様 15.11：説明欄の文
describe("説明欄", () => {
  it("働きと理由をそれぞれ一行に収め、句点を付けない", () => {
    for (const n of NOTES) {
      for (const line of [n.what, n.why]) {
        expect(line, n.id).not.toBe("");
        expect(line, n.id).not.toMatch(/[。\n]/);
        expect(line.length, `${n.id} ${line}`).toBeLessThanOrEqual(60);
      }
    }
  });
});
