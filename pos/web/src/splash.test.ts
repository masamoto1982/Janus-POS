import { describe, expect, it } from "vitest";
import { queuePatterns, storeFigure } from "./splash-figures";
import { storePage } from "./splash";

const heads = (svg: string) => svg.match(/data-lane-head/g)?.length ?? 0;

/// 仕様 15.1：二枚目のスプラッシュ画面（店の最小構成と床面誘導シールの設置と運用）
describe("二枚目のスプラッシュ画面", () => {
  it("最小構成の機器をすべて図に示し、列を二本に分ける", () => {
    const svg = storeFigure();
    for (const t of ["有人レジ", "セルフレジ", "🔔 据え付け端末", "可搬性端末", "ストアコンピューター", "床面誘導シール"]) expect(svg).toContain(`>${t}</text>`);
    expect(heads(svg)).toBe(2);
  });

  it("床面誘導シールは、混ぜた図には置かず、分けた図と台数が増えた図では二本の列にする", () => {
    expect(queuePatterns().map((p) => heads(p.figure))).toEqual([0, 2, 2]);
  });

  it("島ゴンドラの幅は、図の中でも三つの図のあいだでもそろえる", () => {
    const widths = (svg: string) => new Set([...svg.matchAll(/y="4" width="([\d.]+)" height="42"/g)].map((m) => m[1]));
    expect(widths(storeFigure()).size).toBe(1);
    expect(widths(queuePatterns().map((p) => p.figure).join("")).size).toBe(1);
  });

  it("閉じ方の案内はその端末の操作だけを書き、文末に句点を付けない", () => {
    expect(storePage(true)).toContain("タップでデモンストレーションを開始します");
    expect(storePage(false)).toContain("クリックでデモンストレーションを開始します");
    expect(storePage(true)).not.toContain("。<");
    for (const p of queuePatterns()) expect(p.note).not.toMatch(/。/);
  });
});
