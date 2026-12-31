import { describe, expect, it } from "vitest";
import { mixedFigure, queuePatterns, storeFigure } from "./splash-figures";
import { storePage } from "./splash";

const heads = (svg: string) => svg.match(/data-lane-head/g)?.length ?? 0;

/// 仕様 15.1：二枚目のスプラッシュ画面（店の最小構成と床面誘導シールの設置と運用）
describe("二枚目のスプラッシュ画面", () => {
  it("最小構成の機器をすべて図に示し、列を二本に分ける", () => {
    const svg = storeFigure();
    for (const t of ["有人レジ", "セルフレジ", "（キャッシュレス専用）", "🔔 据え付け端末", "可搬性端末", "ストアコンピューター", "床面誘導シール", "店舗入り口", "セルフレジは防犯上の観点から店舗入り口から遠ざけて設置します"]) expect(svg).toContain(`>${t}</text>`);
    expect(heads(svg)).toBe(2);
    // セルフレジは有人レジより店舗入り口から遠い
    const x = (t: string) => Number(svg.match(new RegExp(`<text x="([\\d.]+)"[^>]*>${t}</text>`))![1]);
    expect(x("セルフレジ") - x("店舗入り口")).toBeGreaterThan(x("有人レジ") - x("店舗入り口"));
  });

  it("列を混ぜる運用は×で禁じ、運用例の三つはどれも二本の列にする", () => {
    expect(storePage(false)).toContain("列を混ぜる運用は禁止");
    expect(storePage(false)).toContain("有人レジに続くシールとセルフレジに続くシールを共有したり、シールを未設置にするとセルフレジの活用度が低下します");
    expect(storePage(false)).toContain("三番目のお客様は、二番目のお客様がどちらのレジを待っているのかわからず、順番を飛ばせません");
    expect(heads(mixedFigure())).toBe(0);
    expect(mixedFigure()).not.toContain('y="4"'); // この図だけ棚を描かない
    expect(queuePatterns().map((p) => p.title)).toEqual(["理想的な運用", "台数が増えたら", "役割交代のとき"]);
    expect(queuePatterns().map((p) => heads(p.figure))).toEqual([2, 2, 2]);
  });

  it("島ゴンドラは縦長で、幅は図の中でも三つの図のあいだでもそろえる", () => {
    // 据え付け端末の帯（height="44"）を除いた、図の上端に並ぶ四角
    const sizes = (svg: string) => [...new Set([...svg.matchAll(/y="4" (width="[\d.]+" height="(?!44")[\d.]+")/g)].map((m) => m[1]))].map((s) => s.match(/[\d.]+/g)!.map(Number));
    for (const svg of [storeFigure(), queuePatterns().map((p) => p.figure).join("")]) {
      const found = sizes(svg);
      expect(found).toHaveLength(1);
      expect(found[0][1]).toBeGreaterThan(found[0][0]);
    }
  });

  it("最小構成の図は、壁と棚・棚と棚のあいだをすべて同じ幅にする", () => {
    const xs = [...storeFigure().matchAll(/<rect x="([\d.]+)" y="4" width="32"/g)].map((m) => Number(m[1]));
    const edges = [16, ...xs.flatMap((x) => [x, x + 32]), 344];
    const gaps = edges.flatMap((e, i) => (i % 2 ? [e - edges[i - 1]] : []));
    expect(new Set(gaps).size).toBe(1);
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
