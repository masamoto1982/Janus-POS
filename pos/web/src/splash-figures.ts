// 二枚目のスプラッシュ画面の図（user 2026-12-31）。店の最小構成（仕様 3）と、床面誘導シールの設置と運用（仕様 付録 B）。
// 向きは付録 B の図と同じ：上が棚（お客様の側）、下がレジカウンター（スタッフの側）。
// お客様の用件は色ではなく「有」「セ」の文字で示す
const LINE = "var(--grey-4)";
/** 床面誘導シールの色：どの列も同じ目立つオレンジ。レジ画面の色（緑・赤）や列の役割と結び付けない（user 2026-12-31：役割を交代したときに混乱する） */
const STICKER = "var(--orange-3)";

const text = (x: number, y: number, s: string, bold = false, size = 12): string =>
  `<text x="${x}" y="${y}" font-size="${size}"${bold ? ' font-weight="700"' : ""} text-anchor="middle">${s}</text>`;
type Point = [number, number];
/** 先頭：次のお客様が待つ大きな丸 */
const head = (x: number, y: number, r: number): string => `<circle cx="${x}" cy="${y}" r="${r}" fill="${STICKER}" stroke="${LINE}" stroke-width="1.2" data-lane-head=""/>`;
/** 一本線（tip が 0）と矢印。丸の点線ではなく一本線で道筋を示す（user 2026-12-31） */
const line = ([x1, y1]: Point, [x2, y2]: Point, tip = 0): string => {
  const len = Math.hypot(x2 - x1, y2 - y1);
  const neck = len - tip;
  const outline: Point[] = tip ? [[0, -2.5], [neck, -2.5], [neck, -6], [len, 0], [neck, 6], [neck, 2.5], [0, 2.5]] : [[0, -2.5], [len, -2.5], [len, 2.5], [0, 2.5]];
  const [ux, uy] = [(x2 - x1) / len, (y2 - y1) / len];
  const points = outline.map(([a, b]) => `${+(x1 + a * ux - b * uy).toFixed(1)},${+(y1 + a * uy + b * ux).toFixed(1)}`).join(" ");
  return `<polygon points="${points}" fill="${STICKER}" stroke="${LINE}" stroke-width="1.2" stroke-linejoin="round"${tip ? ' data-lane-arrow=""' : ""}/>`;
};
const arrow = (from: Point, to: Point): string => line(from, to, 9);
/** 島ゴンドラ（売り場の棚）。どの図でも縦長に描く（user 2026-12-31）。一つの図の中でも、並べて見せる図どうしでも幅をそろえる（user 2026-12-31） */
const shelves = (xs: number[], w: number, h = 42): string => xs.map((x) => `<rect x="${x}" y="4" width="${w}" height="${h}" fill="var(--grey-1)" stroke="${LINE}"/>`).join("");
const register = (cx: number, y: number, w: number, name: string, off = false): string =>
  `<rect x="${cx - w / 2}" y="${y}" width="${w}" height="28" rx="6" fill="${off ? "var(--grey-1)" : "var(--white)"}" stroke="${LINE}" stroke-width="1.5"/>${text(cx, y + 18, name, true)}`;
const person = (x: number, y: number, want: string): string =>
  `<circle cx="${x}" cy="${y}" r="10" fill="var(--white)" stroke="${LINE}" stroke-width="1.5"/>${text(x, y + 4, want, true)}`;
/** 進めないことを示す否定の赤の「×」 */
const cross = (x: number, y: number): string =>
  `<path d="M${x - 6} ${y - 6}L${x + 6} ${y + 6}M${x + 6} ${y - 6}L${x - 6} ${y + 6}" stroke="var(--red-3)" stroke-width="3.5"/>`;
const svg = (w: number, h: number, label: string, body: string, x = 0): string =>
  `<svg viewBox="${x} 0 ${w} ${h}" role="img" aria-label="${label}" fill="var(--ink)">${body}</svg>`;

const SHELF_X = [56, 128, 200, 272];

/** 店の最小構成：有人レジ・セルフレジ・呼び鈴の三つの端末。床には床面誘導シール */
export function storeFigure(): string {
  const lane = (x: number) => line([x, 8], [x, 98]) + arrow([x, 98], [x, 149]) + head(x, 98, 11);
  return svg(
    360,
    359,
    "店を上から見た図。棚のあいだから二本の床面誘導シールの列が伸び、一本は有人レジ、もう一本はキャッシュレス専用のセルフレジに続く。据え付け端末はレジカウンターではなく、バックヤードなどレジから離れた箇所にある。店舗入り口は有人レジの側にあり、セルフレジは入り口から遠い。スタッフの手に可搬性端末、事務所にストアコンピューターがある",
    // 据え付け端末はレジから離れた場所に置いてこそ意味がある（user 2026-12-31）。カウンターには描かない
    `<rect x="16" y="4" width="328" height="44" fill="var(--grey-1)" stroke="${LINE}"/>` +
      text(180, 22, "🔔 据え付け端末", true) + text(180, 39, "（バックヤードなどレジから離れた箇所への設置が効果的）", false, 11) +
      '<g transform="translate(0 56)">' +
      // 壁（16・344）と棚、棚と棚のあいだはどこも 40（user 2026-12-31）
      shelves(SHELF_X, 32, 76) + SHELF_X.flatMap((x) => [..."商品棚"].map((c, i) => text(x + 16, 31 + i * 15, c))).join("") +
      lane(108) + lane(252) +
      text(180, 102, "床面誘導シール") +
      // セルフレジは防犯上、店舗入り口から遠ざける（user 2026-12-31）。入り口は有人レジの側に描く
      // 間取り図のように左右の壁を描き、左の壁の切れ目に入る向きの矢印を置く
      `<path d="M16 -8V90M16 138V156M344 -8V156" stroke="${LINE}" stroke-width="2" fill="none"/>` +
      `<path d="M2 114H25M19 108L25 114L19 120" stroke="${LINE}" stroke-width="2" fill="none"/>` + text(60, 118, "店舗入り口", true) +
      `<rect x="16" y="156" width="328" height="85" fill="var(--white)" stroke="${LINE}" stroke-width="1.5"/>` +
      [108, 252].map((x) => `<rect x="${x - 57}" y="168" width="114" height="40" rx="6" fill="var(--white)" stroke="${LINE}" stroke-width="1.5"/>`).join("") +
      text(108, 192, "有人レジ", true) + text(252, 185, "セルフレジ", true) + text(252, 200, "（キャッシュレス専用）", false, 10) +
      text(180, 229, "セルフレジは防犯上の観点から店舗入り口から遠ざけて設置します", false, 10) +
      text(97, 269, "📱 スタッフの手元") + text(97, 289, "可搬性端末", true) +
      `<rect x="196" y="251" width="148" height="48" fill="var(--grey-1)" stroke="${LINE}"/>` +
      text(270, 269, "🖥️ 事務所") + text(270, 289, "ストアコンピューター", true) +
      "</g>",
  );
}

type Pattern = { title: string; note: string; figure: string };

const G = 15; // 島ゴンドラの幅
const panel = (label: string, body: string): string => svg(128, 174, label, body, -4);
const B = 19; // 先頭から枝の先までの横の距離。どの枝も同じにして、矢印の傾きをそろえる（user 2026-12-31）
const counter = `<rect x="-3" y="132" width="126" height="38" fill="var(--white)" stroke="${LINE}"/>`;

/** 禁じる運用：有人レジを待つお客様とセルフレジでもよいお客様を一本の列に混ぜる */
export function mixedFigure(): string {
  return panel(
    "禁止する運用。一本の列の先頭に有人レジを待つお客様、後ろにセルフレジでもよいお客様が並ぶ。セルフレジが空いていても、三番目のお客様は二番目のお客様を飛ばして進めない",
    // 棚は描かない（user 2026-12-31：この図だけ）。三番目のお客様が空いたセルフレジへ進めない様子を、×で止めた矢印で示す
    person(60, 14, "セ") + person(60, 46, "セ") + person(60, 78, "有") + text(28, 50, "三番目", false, 11) + text(28, 82, "二番目", false, 11) +
      `<path d="M73 46H82V108M77 103L82 108L87 103" stroke="${LINE}" stroke-width="1.8" fill="none"/>` + cross(82, 78) +
      person(38, 118, "有") + text(82, 122, "空き") + counter + register(38, 137, 40, "有人") + register(82, 137, 40, "セルフ", true),
  );
}

/** 最小構成の二本の列にお客様が並ぶ図 */
const twoRegisters = (): string =>
  shelves([8.5, 52.5, 96.5], G) +
  [38, 82].map((x) => line([x, 8], [x, 60]) + arrow([x, 60], [x, 107]) + head(x, 60, 13)).join("") +
  ["有", "セ"].map((want, i) => person([38, 82][i], 60, want) + person([38, 82][i], 118, want)).join("") +
  counter + register(38, 137, 40, "有人") + register(82, 137, 40, "セルフ");

/** 三台の図。左の列は二台、右の列は一台へ矢印を伸ばす。役割を交代しても、変わるのはレジの名前だけで、シールは同じ */
const threeRegisters = (names: [string, string, string], stopped = -1): string =>
  shelves([8.5, 52.5, 96.5], G) +
  line([38, 8], [38, 62]) + arrow([38, 62], [38 - B, 129]) + arrow([38, 62], [38 + B, 129]) + head(38, 62, 13) +
  line([82, 8], [82, 62]) + arrow([82, 62], [82 + B, 129]) + head(82, 62, 13) +
  counter +
  [38 - B, 38 + B, 82 + B].map((x, i) => register(x, 137, 34, names[i], i === stopped).replace('font-size="12"', names[i] === "セルフ" ? 'font-size="10"' : 'font-size="12"')).join("");

/** 床面誘導シールの運用：理想・台数が増えたとき・有人レジのトラブルで役割を交代したとき（user 2026-12-31） */
export function queuePatterns(): Pattern[] {
  return [
    {
      title: "理想的な運用",
      note: "列を分ければ、どちらの列も自分のレジへ進めます",
      figure: panel("有人レジとセルフレジに一本ずつ列があり、どちらのレジも使われている", twoRegisters()),
    },
    {
      title: "台数が増えたら",
      note: "先頭の丸から、同じ種類のレジへ矢印を分けます",
      figure: panel(
        "三台の例。有人レジの列は先頭の大きな丸から二台の有人レジへ矢印が分かれ、セルフレジの列は一台に続く",
        threeRegisters(["有人", "有人", "セルフ"]),
      ),
    },
    {
      title: "役割交代のとき",
      note: "中央と右が交代しても、シールはそのままです",
      figure: panel(
        "三台のうち中央の有人レジのトラブルで、右のセルフレジと役割を交代した図。シールはそのままで、左の列は左の有人レジへ、右の列は有人レジになった右のレジへ進む。中央のレジは直るまで使わない",
        threeRegisters(["有人", "セルフ", "有人"], 1) +
          person(38, 62, "有") + person(82, 62, "有") + cross(48, 97) +
          `<path d="M66 122H90M70 118L66 122L70 126M86 118L90 122L86 126" stroke="${LINE}" stroke-width="1.8" fill="none"/>`,
      ),
    },
  ];
}
