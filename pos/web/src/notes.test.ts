import { describe, expect, it } from "vitest";
import { NOTES } from "./notes";

/// 仕様 15.11：説明欄の文
describe("説明欄", () => {
  it("改行を入れず、文末に句点を付けず、欄に収まる長さにする", () => {
    for (const n of NOTES) {
      expect(n.what, n.id).not.toBe("");
      for (const line of [n.what, n.why]) {
        expect(line, n.id).not.toMatch(/。$|\n/);
        expect(line.length, `${n.id} ${line}`).toBeLessThanOrEqual(80);
      }
    }
  });
});
