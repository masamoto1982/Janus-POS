// 二枚目のスプラッシュ画面の図（user 2026-12-31）。店の最小構成（仕様 3）と、床面誘導シールの設置と運用（仕様 付録 B）。
// 向きは付録 B の図と同じ：上が棚（お客様の側）、下がレジカウンター（スタッフの側）。
// シールの色は列を見分けるためのもので役割の意味は持たない。お客様の用件は色ではなく「有」「セ」の文字で示す
const LINE = "var(--grey-4)";
const LANE = ["oklch(0.92 0.08 205)", "oklch(0.89 0.08 330)"] as const;

const text = (x: number, y: number, s: string, bold = false, size = 12): string =>
  `<text x="${x}" y="${y}" font-size="${size}"${bold ? ' font-weight="700"' : ""} text-anchor="middle">${s}</text>`;
const dot = (x: number, y: number, lane: number, r = 4): string =>
  `<circle cx="${x}" cy="${y}" r="${r}" fill="${LANE[lane]}" stroke="${LINE}" stroke-width="1.2"${r > 4 ? ' data-lane-head=""' : ""}/>`;
const dots = (from: [number, number], to: [number, number], lane: number, n = 3): string =>
  Array.from({ length: n }, (_, i) => dot(from[0] + ((to[0] - from[0]) * i) / (n - 1), from[1] + ((to[1] - from[1]) * i) / (n - 1), lane)).join("");
/** 島ゴンドラ（売り場の棚）。一つの図の中でも、並べて見せる図どうしでも幅をそろえる（user 2026-12-31） */
const shelves = (xs: number[], w: number): string => xs.map((x) => `<rect x="${x}" y="4" width="${w}" height="42" fill="var(--grey-1)" stroke="${LINE}"/>`).join("");
const register = (cx: number, y: number, w: number, name: string, off = false): string =>
  `<rect x="${cx - w / 2}" y="${y}" width="${w}" height="28" rx="6" fill="${off ? "var(--grey-1)" : "var(--white)"}" stroke="${LINE}" stroke-width="1.5"/>${text(cx, y + 18, name, true)}`;
const person = (x: number, y: number, want: string): string =>
  `<circle cx="${x}" cy="${y}" r="10" fill="var(--white)" stroke="${LINE}" stroke-width="1.5"/>${text(x, y + 4, want, true)}`;
const svg = (w: number, h: number, label: string, body: string): string =>
  `<svg viewBox="0 0 ${w} ${h}" role="img" aria-label="${label}" fill="var(--ink)">${body}</svg>`;

/** 店の最小構成：有人レジ・セルフレジ・呼び鈴の三つの端末。床には床面誘導シール */
export function storeFigure(): string {
  const lane = (x: number, i: number) => dots([x, 14], [x, 42], i) + dot(x, 64, i, 11) + dots([x, 86], [x, 110], i);
  return svg(
    360,
    282,
    "店を上から見た図。棚のあいだから二本の床面誘導シールの列が伸び、一本は有人レジ、もう一本はセルフレジに続く。据え付け端末はレジカウンターではなく、バックヤードなどレジから離れた箇所にある。スタッフの手に可搬性端末、事務所にストアコンピューターがある",
    // 据え付け端末はレジから離れた場所に置いてこそ意味がある（user 2026-12-31）。カウンターには描かない
    `<rect x="16" y="4" width="328" height="44" fill="var(--grey-1)" stroke="${LINE}"/>` +
      text(180, 22, "🔔 据え付け端末", true) + text(180, 39, "（バックヤードなどレジから離れた箇所への設置が効果的）", false, 11) +
      '<g transform="translate(0 56)">' +
      shelves([16, 142, 268], 76) + text(180, 29, "売り場の棚") +
      lane(117, 0) + lane(243, 1) +
      text(180, 68, "床面誘導シール") +
      `<rect x="16" y="122" width="328" height="42" fill="var(--white)" stroke="${LINE}" stroke-width="1.5"/>` +
      register(117, 129, 68, "有人レジ") + register(243, 129, 68, "セルフレジ") +
      text(97, 192, "📱 スタッフの手元") + text(97, 212, "可搬性端末", true) +
      `<rect x="196" y="174" width="148" height="48" fill="var(--grey-1)" stroke="${LINE}"/>` +
      text(270, 192, "🖥️ 事務所") + text(270, 212, "ストアコンピューター", true) +
      "</g>",
  );
}

type Pattern = { title: string; note: string; figure: string };

const G = 22; // 島ゴンドラの幅
const counter = `<rect x="2" y="112" width="116" height="38" fill="var(--white)" stroke="${LINE}"/>`;

/** 禁じる運用：有人レジを待つお客様とセルフレジでもよいお客様を一本の列に混ぜる */
export function mixedFigure(): string {
  return svg(
    120,
    154,
    "禁止する運用。一本の列の先頭に有人レジを待つお客様、後ろにセルフレジでもよいお客様が並び、セルフレジが空いている",
    shelves([25, 73], G) + person(60, 14, "セ") + person(60, 37, "セ") + person(60, 60, "有") +
      person(36.5, 98, "有") + text(83.5, 102, "空き") + counter + register(36.5, 117, 42, "有人") + register(83.5, 117, 42, "セルフ", true),
  );
}

/** 最小構成の二本の列にお客様が並ぶ図。役割を交代しても、変わるのはレジの名前と並ぶお客様だけで、シールは同じ */
const twoLanes = (left: [string, string], right: [string, string]): string =>
  shelves([2, 49, 96], G) +
  [36.5, 83.5].map((x, i) => dots([x, 14], [x, 34], i, 2) + dot(x, 60, i, 13) + dot(x, 80, i)).join("") +
  [36.5, 83.5].map((x, i) => person(x, 60, [left, right][i][0]) + person(x, 98, [left, right][i][0])).join("") +
  counter + register(36.5, 117, 42, left[1]) + register(83.5, 117, 42, right[1]);

/** 床面誘導シールの運用：理想・台数が増えたとき・有人レジのトラブルで役割を交代したとき（user 2026-12-31） */
export function queuePatterns(): Pattern[] {
  return [
    {
      title: "理想的な運用",
      note: "列を分ければ、どちらの列も自分のレジへ進めます",
      figure: svg(120, 154, "有人レジとセルフレジに一本ずつ列があり、どちらのレジも使われている", twoLanes(["有", "有人"], ["セ", "セルフ"])),
    },
    {
      title: "台数が増えたら",
      note: "先頭の大きな丸から、同じ種類のレジへ枝を分けます",
      figure: svg(
        120,
        154,
        "三台の例。有人レジの列は先頭の大きな丸から二台の有人レジへ枝が分かれ、セルフレジの列は一台に続く",
        shelves([2, 49, 96], G) +
          dots([36.5, 10], [36.5, 40], 0) + dot(36.5, 62, 0, 10) + dots([30, 78], [22, 104], 0) + dots([43, 78], [58, 104], 0) +
          dots([83.5, 10], [83.5, 40], 1) + dot(83.5, 62, 1, 10) + dots([88, 78], [98, 104], 1) +
          counter + register(22, 117, 34, "有人") + register(60, 117, 34, "有人") + register(98, 117, 34, "セルフ").replace('font-size="12"', 'font-size="10"'),
      ),
    },
    {
      title: "役割交代のとき",
      note: "有人レジのトラブル時も、シールは貼り替えずに使えます",
      figure: svg(
        120,
        154,
        "有人レジのトラブルで役割を交代した図。シールはそのままで、左がセルフレジ、右が有人レジに入れ替わり、並ぶお客様も入れ替わる",
        twoLanes(["セ", "セルフ"], ["有", "有人"]) +
          `<path d="M52 98H68M56 94L52 98L56 102M64 94L68 98L64 102" stroke="${LINE}" stroke-width="1.8" fill="none"/>`,
      ),
    },
  ];
}
