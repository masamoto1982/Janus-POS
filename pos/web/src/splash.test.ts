import { describe, expect, it } from "vitest";
import { mixedFigure, queuePatterns, storeFigure } from "./splash-figures";
import { storePage } from "./splash";

const heads = (svg: string) => svg.match(/data-lane-head/g)?.length ?? 0;

/// 仕様 15.1：二枚目のスプラッシュ画面（店の最小構成と床面誘導シールの設置と運用）
describe("二枚目のスプラッシュ画面", () => {
  it("最小構成の機器をすべて図に示し、列を二本に分ける", () => {
    const svg = storeFigure();
    for (const t of ["有人レジ", "セルフレジ", "🔔 据え付け端末", "可搬性端末", "ストアコンピューター", "床面誘導シール"]) expect(svg).toContain(`>${t}</text>`);
    expect(heads(svg)).toBe(2);
  });

  it("列を混ぜる運用は×で禁じ、運用例の三つはどれも二本の列にする", () => {
    expect(storePage(false)).toContain("列を混ぜる運用は禁止");
    expect(storePage(false)).toContain("有人レジに続くシールとセルフレジに続くシールを共有したり、シールを未設置にするとセルフレジの活用度が低下します");
    expect(heads(mixedFigure())).toBe(0);
    expect(queuePatterns().map((p) => p.title)).toEqual(["理想的な運用", "台数が増えたら", "役割交代のとき"]);
    expect(queuePatterns().map((p) => heads(p.figure))).toEqual([2, 2, 2]);
  });

  it("島ゴンドラの幅は、図の中でも三つの図のあいだでもそろえる", () => {
    const widths = (svg: string) => new Set([...svg.matchAll(/y="4" width="([\d.]+)" height="42"/g)].map((m) => m[1]));
    expect(widths(storeFigure()).size).toBe(1);
    expect(widths(mixedFigure() + queuePatterns().map((p) => p.figure).join("")).size).toBe(1);
  });

  it("閉じ方の案内はその端末の操作だけを書き、文末に句点を付けない", () => {
    expect(storePage(true)).toContain("タップでデモンストレーションを開始します");
    expect(storePage(false)).toContain("クリックでデモンストレーションを開始します");
    expect(storePage(true)).not.toContain("。<");
    for (const p of queuePatterns()) expect(p.note).not.toMatch(/。/);
  });

  it("床面誘導シールはどの列も同じオレンジで、レジの役割を色で示さない", () => {
    const svg = storeFigure() + queuePatterns().map((p) => p.figure).join("");
    const fills = [...svg.matchAll(/<(?:circle|polygon) [^>]*fill="([^"]+)"/g)].map((m) => m[1]).filter((f) => f !== "var(--white)");
    expect([...new Set(fills)]).toEqual(["var(--orange-3)"]);
  });

  it("先頭からどのレジへも一本の矢印が伸びる", () => {
    const arrows = (f: string) => f.match(/data-lane-arrow/g)?.length ?? 0;
    expect(arrows(storeFigure())).toBe(2);
    expect(queuePatterns().map((p) => arrows(p.figure))).toEqual([2, 3, 2]);
  });

  it("枝分かれした矢印の傾きはどれも同じ（左右は対称）", () => {
    // 多角形の四つ目の点が矢印の先
    const tips = [...queuePatterns()[1].figure.matchAll(/points="([^"]+)"[^>]*data-lane-arrow/g)].map((m) => Number(m[1].split(" ")[3].split(",")[0]));
    const [left, right] = [...queuePatterns()[1].figure.matchAll(/cx="([\d.]+)"[^>]*data-lane-head/g)].map((m) => Number(m[1]));
    expect([left - tips[0], tips[1] - left, tips[2] - right]).toEqual([19, 19, 19]);
  });
});
