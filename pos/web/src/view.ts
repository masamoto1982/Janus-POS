import type {
  Band,
  PlanLine,
  PrintedPlan,
  Action,
    ActionState,
  EmoneyKind,
  ShortChoice,
  BillRow,
  Parcel,
  PointsView,
  Receipt,
  Pickup,
  Unavailable,
  CouponView as Coupon,
  Dates,
  ReturnedCoupon as Returned,
  Command,
  PaymentMethod,
  FloorView,
  FfState,
  FfBatchView,
  NavButtonView,
  NavTabView,
  MenuScreen,
  RegisterView,
  Snapshot,
  Rounding,
  CounterLine,
  CounterView,
  TaxKind,
  TaxTotal,
  TicketRow,
} from "./types";

type Gate = Pick<ActionState, "allowed" | "reason">;

export function esc(s: unknown): string {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export const yen = (n: number): string => `${n.toLocaleString("ja-JP")}円`;

const secs = (now: number, at: number): string => `${Math.max(0, Math.floor((now - at) / 1000))}秒`;

function find(actions: ActionState[], name: Action): Gate {
  return actions.find((a) => a.action === name) ?? { action: name, allowed: false, reason: null };
}

/** FF 単品ボタンの絵文字。ボタンは一行目に絵文字、二行目に商品名を一行で（user 2026-11-17：主役＋添え字の二行表記は廃止）。
 * 絵文字のない商品は、絵文字のある商品へメニューごと差し替えた（user 同日の許可）。名前は明細・レシートと同じ商品名 */
export const FF_EMOJI: Record<string, string> = {
  FF01: "🍗",
  FF02: "🌶️",
  FF03: "🌭",
  FF04: "🍟",
  FF21: "🍤",
  FF22: "🐟",
  FF23: "🍠",
  FF24: "🍩",
  FF31: "☕",
  FF32: "☕",
  FF33: "☕",
  FF34: "🧊",
  FF35: "🧊",
  FF36: "🧊",
  FF37: "🍵",
  FF39: "🥛",
  FF51: "🍦",
  FF52: "🍨",
  FF53: "🍧",
  FF54: "🥤",
  FF05: "🥟",
  FF61: "🍕",
  FF62: "🫘",
  FF63: "🍛",
  FF71: "🥔",
  FF72: "🐙",
  FF73: "🍢",
  FF74: "🥚",
  FF76: "🦐",
  FF77: "🥬",
  FF78: "🦑",
  FF79: "🍄",
};
const ffLabel = (code: string, name: string): string => (FF_EMOJI[code] ? `${FF_EMOJI[code]}\n${name}` : name);
const twoLine = (label: string): string => {
  const [main, sub] = label.split("\n");
  return sub === undefined ? esc(label) : `<b>${esc(main)}</b><small>${esc(sub)}</small>`;
};

export function btn(label: string, cmd: Command, a?: Gate, cls = ""): string {
  const disabled = a && !a.allowed;
  const title = disabled && a.reason ? ` title="${esc(a.reason)}"` : "";
  // 二行のボタンは主役（一行目）と添え字（二行目）で文字の段を分ける（同じ大きさの文字で二行にしない、user 2026-11-17）
  const inner = twoLine(label);
  return `<button class="${cls}" data-cmd="${esc(JSON.stringify(cmd))}"${disabled ? " disabled" : ""}${title}>${inner}</button>`;
}

export function backBtn(cmd: Command, a?: Gate): string {
  return btn("バック", cmd, a, "md ghost back-btn");
}
const backFootRow = (cmd: Command, a?: Gate): string => `<div class="screen-foot">${backBtn(cmd, a)}</div>`;
const backCorner = (cmd: Command, a?: Gate): string => `<div class="back-foot">${backBtn(cmd, a)}</div>`;
const cashCorner = (reg: number, side: Side, method: string | null, st: Gate): string =>
  `<div class="skip-foot">${btn("現金", { type: "select_payment", register: reg, side, method: "cash" }, st, `md skip${method === "cash" ? " on" : ""}`)}</div>`;

const skipCorner = (cmd: Command, a?: Gate): string => `<div class="skip-foot">${btn("スキップ", cmd, a, "md skip")}</div>`;

const flagSpan = (label: string): string => `<span class="flag">${esc(label)}</span>`;

/** 仮登録のたばこ（棚番号だけで、まだどの商品か決まっていない明細） */
type ShelfLike = { kind: string; shelf?: number; carton?: boolean };
const isShelf = (l: ShelfLike): boolean => l.kind === "shelf";
/** 五段目：棚番号と数量の入力欄、単位の「パック」「カートン」。銘柄のタブは置かず、「たばこ」を選ぶとすぐこの入力になる（user 2026-11-26）。
 *  「パック」「カートン」はどちらも消極で選択中の状態を持たず、押した方の単位でその一件を明細に仮登録して欄を空ける（user 2026-11-27、
 *  旧「個」「カートン」の選択＋「次の銘柄」）。ほかにもお求めの銘柄があれば続けて入力できる（宅配便の複数口と同じ考え方）。
 *  棚番号と数量がそろうまでは押せない（グレー）。仮登録した行は三段目の明細ですぐに確かめられる */
/** 試作（ロッカー）のあいだ売り場側では使わない（ロッカーを採らなければ戻す） */
export function shelfRow(reg: number, side: Side, st: Gate): string {
  const shelf = padValue.get(padValueKey(reg, "shf")) ?? "";
  const qty = padValue.get(padValueKey(reg, "shq")) ?? "";
  const ready = shelf !== "" && qty !== "" && st.allowed;
  const off = ready ? "" : ` disabled${st.reason ? ` title="${esc(st.reason)}"` : ""}`;
  const unit = (carton: boolean) =>
    `<button type="button" class="seg" data-shelf-unit="${reg}:${side}:${carton ? 1 : 0}"${off}>${carton ? "カートン" : "パック"}</button>`;
  return `<div class="shelf-row nav-body">
      <p class="shelf-guide">棚番号とお求めの数量をご入力ください</p>
      <div class="shelf-inputs">${padField(reg, side, "shf", shelf, "棚番号", "棚番号", undefined, "", st)}${padField(reg, side, "shq", qty, "数量", "お求めの数量", undefined, "", st)}<span class="shelf-unit">${unit(false)}${unit(true)}</span></div>
    </div>`;
}

/** 明細の品目名。仮登録のたばこは「たばこ 棚番号」（カートンなら「たばこ 棚番号 カートン」） */
export function lineName(l: ShelfLike & { name: string }): string {
  return isShelf(l) ? `${l.name} ${l.shelf}${l.carton ? " カートン" : ""}` : l.name;
}

/** お渡し照合を待つ明細のフラグ：FF の「お渡し前」と仮登録のたばこの「仮登録」。仕組み（会計の止め方・済んだ案内）は共通だが、
 *  確認の画面は分ける（user 2026-11-26）：「お渡し前」は FF のお渡し照合、「仮登録」はたばこの本登録の画面を開く。
 *  「お渡し前」はお客様側に出さない、「仮登録」はお客様が入力したものなので売り場側にも（押せない札で）出す */
function ffFlag(reg: number, side: Side, l: { kind: string; state?: FfState }, a: Gate, ro: boolean): string {
  if (isShelf(l)) {
    if (ro) return flagSpan("仮登録");
    const title = a.allowed ? "押して、仮登録のたばこを読み取る" : (a.reason ?? "");
    return `<button type="button" class="flag ff-verify" data-shelfverify="${reg}:${side}" title="${esc(title)}"${a.allowed ? "" : " disabled"}>仮登録</button>`;
  }
  if (l.kind !== "ff" || l.state !== "waiting" || ro) return "";
  const title = a.allowed ? "押してお渡しした個数を照合" : (a.reason ?? "");
  return `<button type="button" class="flag ff-verify" data-ffverify="${reg}:${side}" title="${esc(title)}"${a.allowed ? "" : " disabled"}>お渡し前</button>`;
}

export const ffVerifying = new Set<string>();
/** たばこの本登録の画面を開いているレジ・側（`${reg}:${side}`）。FF のお渡し照合とは別の画面（user 2026-11-26） */
export const shelfVerifying = new Set<string>();
export const ffvInput = new Map<string, string>();

function closeFfVerify(reg: number, side: Side): void {
  ffVerifying.delete(`${reg}:${side}`);
  for (const k of [...ffvInput.keys()]) if (k.startsWith(`${reg}:${side}:`)) ffvInput.delete(k);
}

/** お渡し照合の行：お渡し前の FF（照合した行も入力が残るあいだ） */
function ffVerifyRows<L extends { id: number; kind: string; state?: FfState }>(reg: number, side: Side, lines: L[]): L[] {
  return lines.filter((l) => l.kind === "ff" && (l.state === "waiting" || ffvInput.has(`${reg}:${side}:${l.id}`)));
}

/** お渡し照合の画面で、次に読み取ったたばこを充てる仮登録の明細（入力した順に一つずつ） */
export function shelfTarget<L extends { id: number; kind: string }>(lines: L[]): L | undefined {
  return lines.filter(isShelf).sort((a, b) => a.id - b.id)[0];
}

function ffVerifyOpen<L extends { id: number; kind: string; state?: FfState }>(reg: number, side: Side, lines: L[]): boolean {
  if (!ffVerifying.has(`${reg}:${side}`)) return false;
  const rows = ffVerifyRows(reg, side, lines);
  return rows.length > 0 && !rows.every((l) => l.state === "received");
}

function ffVerifyScreen(reg: number, side: Side, lines: { id: number; name: string; kind: string; state?: FfState; touched: number; qty: number; ff_base?: number; shelf?: number; carton?: boolean }[], floor: boolean): string {
  const ff = ffVerifyRows(reg, side, lines).sort((a, b) => b.touched - a.touched);
  const rows = ff
    .map((l) => {
      const key = `${reg}:${side}:${l.id}`;
      const base = l.ff_base ?? 0;
      const need = l.qty - base;
      const name = base > 0 ? `${l.name}（追加分）` : l.name;
      const value = ffvInput.get(key) ?? (l.state === "received" ? String(need) : "");
      const judge = value === "" ? "" : l.state === "received" ? `<span class="ffv-ok">OK</span>` : `<span class="ffv-ng">NG</span>`;
      if (need === 1) {
        const done = l.state === "received";
        return `<tr><td>${esc(name)}</td><td class="num">1</td><td class="num"><input type="checkbox" class="ffv-check" data-ffcheck="${l.id}" data-ffreg="${reg}:${side}" ${done ? "checked disabled" : ""} aria-label="${esc(l.name)}の${floor ? "お受け取り" : "お渡し"}を確認した" /></td><td class="ffv-judge">${done ? `<span class="ffv-ok">OK</span>` : ""}</td></tr>`;
      }
      return `<tr><td>${esc(name)}</td><td class="num">${need}</td><td class="num">${padField(reg, side, "ffv", value, "", `${l.name}の${floor ? "お受け取り" : "お渡し"}数`, l.id, "ffv-input")}</td><td class="ffv-judge">${judge}</td></tr>`;
    })
    .join("");
  const head = floor ? "お受け取りした数を入力してください" : "お渡しした数を入力してください";
  return `<div class="ffv-screen">
      <div class="big">${head}</div>
      <table class="lines ffv"><thead><tr><th>品目</th><th class="num">注文数</th><th class="num">${floor ? "お受け取り数" : "お渡し数"}</th><th class="ffv-judge">照合</th></tr></thead><tbody>${rows}</tbody></table>
      <div class="ffv-foot"><button type="button" class="md ghost back-btn" data-ffverify-close="${reg}:${side}" >バック</button></div>
    </div>`;
}

function shelfVerifyOpen<L extends { kind: string }>(reg: number, side: Side, lines: L[]): boolean {
  return side === "counter" && shelfVerifying.has(`${reg}:${side}`) && lines.some(isShelf);
}

/** たばこの本登録の画面（user 2026-11-26：FF のお渡し照合とは分ける）。1 個読み取って銘柄が決まった行は、読み取り数を
 *  FF のお渡し数と同じ入力欄でテンキーから打てる（user 2026-11-27：仮登録が多いとスキャンが大変）。仮登録の行を入力した順に並べ、棚から取ったたばこを
 *  読み取ると上の行から順に充てて本登録にする（照合の列に「読み取り待ち」）。読み取りで照合するので、数を打つ欄はない */
function shelfVerifyScreen(reg: number, side: Side, lines: { id: number; name: string; kind: string; qty: number; shelf?: number; carton?: boolean; read?: number }[]): string {
  const shelves = lines.filter(isShelf).sort((a, b) => a.id - b.id);
  const target = shelfTarget(shelves);
  const rows = shelves
    .map((l) => `<tr${l === target ? ` class="shelf-target"` : ""}><td>${esc(lineName(l))}</td><td class="num">${l.qty}</td><td class="num">${l.read ? padField(reg, side, "shr", String(l.read), "", `${lineName(l)}の読み取り数`, l.id, "ffv-input") : "0"}</td><td class="ffv-judge">${l === target ? `<span class="ffv-wait">読み取り待ち</span>` : ""}</td></tr>`)
    .join("");
  return `<div class="ffv-screen shelf-verify">
      <div class="big">棚のたばこを読み取ってください</div>
      <table class="lines ffv"><thead><tr><th>品目</th><th class="num">個数</th><th class="num">読み取り数</th><th class="ffv-judge">照合</th></tr></thead><tbody>${rows}</tbody></table>
      <div class="ffv-foot"><button type="button" class="md ghost back-btn" data-shelfverify-close="${reg}:${side}" >バック</button></div>
    </div>`;
}

const METHOD_LABEL: Record<string, string> = { cash: "現金", emoney: "電子マネー", qr: "バーコード決済", credit: "クレジットカード", points: "ポイント利用" };
const METHODS = ["cash", "emoney", "qr", "credit", "points"] as const;

type Side = "counter" | "floor";

function thanks(rc: Receipt | null = null): string {
  return `<div class="thanks">${msg("ありがとうございました", "お忘れ物にご注意ください")}${pointResult(rc)}</div>`;
}

/** お会計のあと：今回のポイント（利用・付与）と残高。カードを読んでいなければ出さない */
function pointResult(rc: Receipt | null): string {
  if (!rc || rc.point_balance === null) return "";
  const used = rc.points_used ? `ご利用 ${pt(rc.points_used)}、` : "";
  return `<p class="small point-result">${used}付与 ${pt(rc.points)}、ポイント残高 ${pt(rc.point_balance)}</p>`;
}

// 釣り銭の取り忘れ：お釣りを受け取るべき人はもうそこにいないかもしれないので、お釣り・お礼の案内を両画面ともこれに置き換える
// 大きなテキストは警告の赤、背景はやわらかい黄色（小さなテキストを足すときはオレンジ）
function changeLeft(): string {
  return `<div class="confirm change-alert">${msg("釣り銭が残っています")}</div>`;
}

function changeDue(side: Side, amount: number, tendered: number): string {
  const msg = side === "counter" ? `お釣り ${yen(amount)} をお返ししてください` : `お釣り ${yen(amount)} と<br>レシートをお受け取りください`;
  // お預かりを併記する（B-4）
  return `<div class="thanks"><div class="big">${msg}</div>${tendered ? `<p class="small">お預かり ${yen(tendered)}</p>` : ""}</div>`;
}

export function isoDate(t: Date): string {
  return `${t.getFullYear()}-${pad(t.getMonth() + 1)}-${pad(t.getDate())}`;
}

function idCard(reg: number, age: number, v: CounterView, a: (n: Action) => Gate): string {
  const choose = (idCheck: boolean, label: string, cls = "") =>
    btn(label, { type: "choose_age_check", register: reg, side: "counter", id_check: idCheck }, a("choose_age_check"), cls);
  if (v.age_choice_pending) {
    return `<div class="point-screen">
        <div class="big">${age}歳以上の年齢確認をしますか？</div>
        <div class="point-choices">${choose(true, "する", "primary")}</div>
      </div>${skipCorner({ type: "choose_age_check", register: reg, side: "counter", id_check: false }, a("choose_age_check"))}`;
  }
  const st = a("check_id");
  // 法令の年齢制限（酒・たばこ）は免許証・マイナンバーカード、店舗が任意で決めた年齢制限だけなら学生証など顔写真付きの身分証も可。
  // デジタル身分証は偽造が容易なので、どちらでも認めない
  // 外国人の在留カード・特別永住者証明書・パスポートは法令の年確でも認める
  const ids = v.age_official_id ? "運転免許証またはマイナンバーカードで確認してください<br>在留カード・特別永住者証明書・パスポートも可" : "学生証など顔写真付きの身分証で確認できます<br>デジタル身分証は不可";
  return `<div class="point-screen id-entry">
      ${msg("身分証の生年月日を入力してください", ids)}
      ${padField(reg, "counter", "birth", padValue.get(padValueKey(reg, "birth")) ?? "", "例 19821002", "身分証の生年月日（西暦8桁）", undefined, "birth-field", st)}
    </div>${skipCorner({ type: "choose_age_check", register: reg, side: "counter", id_check: false }, a("choose_age_check"))}`;
}

function pickupStep(reg: number, p: Pickup, st: Gate): string {
  const found = (v: boolean | null): Command => ({ type: "pickup_found", register: reg, found: v });
  const end: Command = { type: "pickup_handover", register: reg };
  if (p.missing) {
    return `<div class="point-screen pickup-step">
        <p class="pickup-no">${esc(p.no)} ${flagSpan("見つかりません")}</p>
        <div class="big">お客様にお詫びし、運送会社へお問い合わせください</div>
        <div class="point-choices">${btn("探し直す", found(null), st, "ghost")}${btn("お受け取りを終える", end, st, "primary")}</div>
      </div>`;
  }
  return `<div class="point-screen pickup-step">
      <p class="pickup-no">${esc(p.no)} <span class="tag">代金引換</span></p>
      <div class="big">保管場所に荷物はありましたか？</div>
      <div class="point-choices">${btn("無し", found(false), st, "ghost")}${btn("有り", found(true), st, "primary")}</div>
    </div>`;
}

function pickupHandover(reg: number, side: Side, no: string, change = 0): string {
  if (side === "floor")
    return `<div class="point-screen pickup-step">
      ${msg("受け取りのサインをお願いします", change ? "レシートとお釣りをお受け取りください" : "レシートをお受け取りください")}
    </div>`;
  return `<div class="point-screen pickup-step">
      <p class="pickup-no">${esc(no)}</p>
      <div class="big">店舗控えにサインをいただき、荷物をお渡しください</div>
      <div class="point-choices">${btn("お渡ししました", { type: "pickup_handover", register: reg }, undefined, "primary")}</div>
    </div>`;
}

function serviceFlag(l: { kind: string; done?: boolean; cash_only: boolean; parcel?: Parcel | boolean; pickup?: Pickup | boolean }): string {
  if (l.kind !== "service" || l.done) return "";
  if (l.pickup) return flagSpan(typeof l.pickup === "object" && l.pickup.missing ? "見つかりません" : "照合待ち");
  if (l.parcel) return flagSpan(typeof l.parcel === "object" && l.parcel.size ? "届け先未定" : "受付中");
  return flagSpan("受付待ち");
}

/** 個数制限のフラグ。販売個数の上限を超えて登録しようとした明細にだけ出す（押せない、お会計は止めない） */
function limitFlag(l: { limit: number | null; limit_hit: boolean }): string {
  return l.limit && l.limit_hit ? flagSpan(`限定${l.limit}`) : "";
}

/** 販売個数の上限があるとき、この明細にできる最大の数量（同じ商品のほかの明細の分を引く） */
type LimitLine = { id: number; name: string; qty: number; limit: number | null };
export function lineMax(l: LimitLine, lines: LimitLine[]): number | undefined {
  if (!l.limit) return undefined;
  return l.limit - lines.filter((x) => x.name === l.name && x.id !== l.id).reduce((n, x) => n + x.qty, 0);
}

function ageFlag(l: { age: number | null; age_checked?: boolean }, cmd?: Command, st?: Gate): string {
  if (!l.age || l.age_checked) return "";
  return cmd && st?.allowed ? btn(`年確${l.age}`, cmd, st, "flag age-start") : flagSpan(`年確${l.age}`);
}

// 販売期限・賞味期限：core はいまからの分で持つので、ページを開いた時刻を起点に日時へ直す
// （画面を描くたびに時刻がずれないよう起点は固定、日配食品は時刻まで・加工食品は日付まで）
const DATES_FROM = Date.now();
export function expiryLabel(min: number, fresh: boolean): string {
  const t = new Date(DATES_FROM + min * 60_000);
  if (!fresh) return `${t.getFullYear()}/${t.getMonth() + 1}/${t.getDate()}`;
  t.setMinutes(0, 0, 0);
  return `${t.getMonth() + 1}/${t.getDate()} ${pad(t.getHours())}:00`;
}

// 販売期限切れ：明細に「期限切れ」のフラグ。押すと案内の画面を開く（会計はグレーアウト）。
// 期限切れの品を読むとその場で自動的に開き、バックで閉じると、次に期限切れの品を読むまで開かない
export const expiredClosed = new Map<string, string>();
type ExpiredLine = { id: number; touched: number; name: string; qty: number; expired: boolean; fresh: boolean; dates: Dates | null };
const expiredSig = (lines: ExpiredLine[]): string =>
  lines
    .filter((l) => l.expired)
    .map((l) => `${l.id}x${l.qty}`)
    .join(",");
function expiredOpen(reg: number, side: Side, lines: ExpiredLine[]): boolean {
  const sig = expiredSig(lines);
  if (!sig) expiredClosed.delete(`${reg}:${side}`);
  return !!sig && expiredClosed.get(`${reg}:${side}`) !== sig;
}

function expiredFlag(reg: number, side: Side, l: { expired: boolean }, operable: boolean): string {
  if (!l.expired) return "";
  if (!operable) return flagSpan("期限切れ");
  return `<button type="button" class="flag" data-expiredview="${reg}:${side}" title="押して新しい商品との取り替えを案内">期限切れ</button>`;
}

/** 販売期限切れの案内（回収イベント）。期限切れの品はレジを通るたびに一点ずつ出てくるので、直近の一点だけを出す。
 *  操作できる側には「回収しました」と左下のバック（明細のフラグで開き直せる）、お客様が見るだけの側は案内だけ */
function expiredScreen(reg: number, side: Side, lines: ExpiredLine[], st: Gate | null, counter: boolean): string {
  const l = lines.filter((x) => x.expired).sort((a, b) => b.touched - a.touched)[0];
  if (!l) return "";
  const back = st ? `<div class="back-foot"><button type="button" class="md ghost back-btn" data-expired-close="${reg}:${side}" data-expired-sig="${expiredSig(lines)}">バック</button></div>` : "";
  return (
    collectScreen(
      counter ? "販売期限が切れています" : "この商品は販売期限が切れているためお売りできません",
      // 期限切れの品はスキャンした瞬間に一点ずつ止まるので、回収は常に一点。点数は出さず、販売期限を出す
      [{ name: l.name, note: l.dates ? `販売期限 ${expiryLabel(l.dates.sell_by_min, l.fresh)}` : "" }],
      counter ? "お客様にお詫びし、販売期限切れ商品を回収してください" : "店員が対応いたします",
      st ? btn("回収しました", { type: "remove_line", register: reg, side, line_id: l.id }, st, "primary") : "",
    ) + back
  );
}

/** 回収イベント（年確で販売できない商品・お渡し済みFFの取り消し・販売期限切れ）の共通の画面。
 *  縦横中央に、大きなテキスト＝なぜ回収するか／回収する品の一覧（点数、販売期限切れは販売期限）／小さなテキスト＝スタッフへの指示またはお客様へのお詫び、
 *  レジカウンター側だけ「回収しました」 */
function collectScreen(head: string, items: { name: string; qty?: number; note?: string }[], sub: string, action = ""): string {
  const list = items.length
    ? `<ul class="collect-list">${items.map((c) => `<li><b>${esc(c.name)}</b><span>${esc(c.note ?? `${c.qty}点`)}</span></li>`).join("")}</ul>`
    : "";
  return `<div class="point-screen collect">${msg(esc(head), esc(sub))}${list}${action ? `<div class="point-choices">${action}</div>` : ""}</div>`;
}

/** 照合イベント（年確・FFのお渡し）が済んだ。レジカウンター側にはシステムのお墨付き（緑の照合OK）と「次へ」、
 *  売り場側には完了とご協力へのお礼。年確は責任の重い作業なので、手ごたえなしに次の画面へ進めない */
function passedCard(reg: number, side: Side, v: CounterView): string {
  const p = v.passed;
  if (!p) return "";
  const mark = `<div class="pass-mark" aria-hidden="true">✓</div>`;
  const next = `<div class="point-choices">${btn("次へ", { type: "dismiss_passed", register: reg }, { allowed: true, reason: null }, "primary")}</div>`;
  if (p.kind === "age")
    return side === "counter"
      ? `<div class="point-screen passed">${mark}${msg(`${p.age}歳以上であることを確認しました`, "身分証をお返しください")}${next}</div>`
      : `<div class="point-screen passed">${mark}${msg("年齢確認が完了しました", "ご協力ありがとうございました")}</div>`;
  // FF はスタッフが取り仕切るので、スタッフ操作モードの売り場側には出さない。たばこの本登録の画面で済んだときは、その画面の言葉で
  if (side !== "counter") return "";
  return shelfVerifying.has(`${reg}:counter`)
    ? `<div class="point-screen passed">${mark}${msg("たばこを本登録しました", "仮登録がすべて済みました")}${next}</div>`
    : `<div class="point-screen passed">${mark}${msg("お渡しを確認しました", "お渡し照合がすべて済みました")}${next}</div>`;
}

export function pendingParcel(lines: CounterLine[]): CounterLine | undefined {
  return lines.find((l) => l.kind === "service" && !l.done && l.parcel);
}


export const parcelError = new Map<number, string>();
const parcelErr = (reg: number): string => {
  const e = parcelError.get(reg);
  return e ? `<span class="parcel-error" role="alert">${esc(e)}</span>` : "";
};

function parcelNote(reg: number, l: CounterLine): string {
  const p = l.parcel as Parcel;
  const [head, sub] = p.size
    ? ["お届け先を入力しています", `${p.size}サイズでお取り扱いします`]
    : p.sum_cm
      ? ["重さを計測しています", "重さが30kg以内の荷物についてお取り扱いします"]
      : ["長さを計測しています", "三辺の合計が200cm以内の荷物についてお取り扱いします"];
  return pairNote(head, parcelError.get(reg) ?? sub);
}

function parcelWait(): string {
  return `<div class="point-screen pair-note parcel-wait">
      ${msg("スタッフがお伺いします", "伝票を貼り付けてお待ちください<br>伝票の貼り付け、梱包はお客様責となります")}
    </div>`;
}

function parcelStep(reg: number, l: CounterLine, st: Gate, count: number): string {
  const p = l.parcel as Parcel;
  const no = count > 1 ? `<span class="parcel-no">${count}個目</span>` : "";
  const back = () => backCorner({ type: "parcel_back", register: reg, line_id: l.id }, st);
  const field = (target: PadTarget, placeholder: string, aria: string) =>
    padField(reg, "counter", target, padValue.get(padValueKey(reg, target, l.id)) ?? "", placeholder, aria, l.id, `parcel-${target}`, st);
  if (!p.size && !p.sum_cm) {
    return `<div class="point-screen parcel-entry">
        ${msg(`${no}取り扱いサイズを決定してください`, parcelErr(reg) || "三辺の長さの合計を入力してください")}
        <div class="parcel-fields"><label>長さ${field("pcm", "例 120", "荷物の三辺の合計（cm）")}<span>cm</span></label></div>
      </div>${back()}`;
  }
  if (!p.size) {
    return `<div class="point-screen parcel-entry">
        ${msg(`${no}取り扱いサイズを決定してください`, parcelErr(reg) || "重量を入力してください")}
        <div class="parcel-fields"><label>重さ${field("pkg", "例 4.5", "荷物の重さ（kg）")}<span>kg</span></label></div>
      </div>${back()}`;
  }
  return `<div class="point-screen parcel-entry">
      ${msg(`${no}お届け先の郵便番号を入力してください`, parcelErr(reg))}
      ${field("post", "例 100-0001", "お届け先の郵便番号（7桁）")}
    </div>${back()}`;
}

/** 複数口の伝票で、この荷物が何個口目か。同じお届け先へ続けて受け付けた複数口だけを数え、ほかの伝票は混ぜない */
function multiPiece(lines: CounterLine[], l: CounterLine): number {
  if (!l.parcel?.multi) return 0;
  const parcels = lines.filter((x) => x.parcel).sort((a, b) => a.id - b.id);
  let n = 1;
  for (let i = parcels.findIndex((x) => x.id === l.id) - 1; i >= 0; i--) {
    const q = parcels[i].parcel;
    if (!q?.multi || !l.parcel.postal || q.postal !== l.parcel.postal) break;
    n++;
  }
  return n;
}

function parcelAsk(reg: number, lines: CounterLine[], st: Gate): string {
  const done = lines.filter((l) => l.parcel && l.kind === "service" && l.done);
  const last = done.reduce<CounterLine | undefined>((a, l) => (!a || l.touched > a.touched ? l : a), undefined);
  const p = last?.parcel;
  const pieces = last ? multiPiece(lines, last) : 0;
  return `<div class="point-screen parcel-ask">
      ${msg("同じお届け先の荷物はありますか？", p && last ? `${p.size}サイズ・${esc(p.region ?? "")}あて（〒${esc(p.postal ?? "")}）<b class="parcel-fee">${p.collect ? "着払い" : yen(last.amount)}</b>` : "")}
      <div class="point-choices">
        ${btn("ある", { type: "parcel_next", register: reg, more: true }, st)}
        ${btn("ない", { type: "parcel_next", register: reg, more: false }, st, "primary")}
      </div>
      <p class="muted">受付済み ${pieces}個</p>
    </div>`;
}

function confiscatedCard(reg: number, side: Side, v: CounterView): string {
  if (!v.confiscated.length) return "";
  return side === "counter"
    ? collectScreen("年齢制限により販売できない商品があります", v.confiscated, "お客様にお詫びし、商品を回収してください", btn("回収しました", { type: "dismiss_confiscated", register: reg }, { allowed: true, reason: null }, "primary"))
    : collectScreen("年齢制限によりお売りできない商品があります", v.confiscated, "申し訳ございません、こちらの商品はお会計から外させていただきます");
}

function ffCollectCard(reg: number, v: CounterView): string {
  if (!v.ff_collect.length) return "";
  return collectScreen("お渡し済みのFFが取り消されました", v.ff_collect, "お客様からFFを回収してください", btn("回収しました", { type: "dismiss_ff_collect", register: reg }, { allowed: true, reason: null }, "primary"));
}

/** 売り場側には回収の案内を出さない（FF はスタッフがリードする、user 2026-11-09） */
function ffReturnCard(v: CounterView): string {
  if (!v.ff_collect.length) return "";
  return collectScreen(v.ff_collect.map((c) => `${c.name}の数量を変更しました`).join("、"), [], "");
}

function backFoot(reg: number, side: Side, st: Gate): string {
  return backCorner({ type: "back_to_registering", register: reg, side }, st);
}

const billN = (n: number): string => `<span class="bill-n">${n}枚</span>`;

export function billVerifyScreen(reg: number, side: Side, bills: BillRow[], st: Gate): string {
  const off = st.allowed ? "" : ` disabled title="${esc(st.reason ?? "")}"`;
  const rows = bills
    .map(
      (b) =>
        `<tr><td>${esc(b.name)}</td><td>${yen(b.amount)}</td><td class="bill-no">${esc(b.slip_no)}</td><td class="bill-tick"><input type="checkbox" ${b.checked ? "checked" : ""} data-bill-check="${reg}:${side}:${b.line_id}" aria-label="${esc(b.name)} ${yen(b.amount)}を確認した"${off} /></td></tr>`,
    )
    .join("");
  const total = bills.reduce((n, b) => n + b.amount, 0);
  return `<div class="ffv-screen bill-verify">
      <div class="big">受付 ${billN(bills.length)}<span class="bill-sum">合計 ${yen(total)}</span></div>
      <table class="lines ffv bill-table"><thead><tr><th>事業者</th><th>金額</th><th>バーコード番号</th><th class="bill-tick">確認</th></tr></thead><tbody>${rows}</tbody></table>
      <p class="muted">事業者・金額・バーコード番号が合っていれば、一枚ずつチェックを入れてください</p>
    </div>`;
}

// 収入印紙の貼り付け確認：FF のお渡し確認と同じく、明細のフラグ「印紙貼付前」から開き、
// お会計では払込票の確認のあとに自動で出る。確認が済むまで決済できない
export const stampVerifying = new Set<string>();

const stampRows = (bills: BillRow[]): BillRow[] => bills.filter((b) => b.stamp > 0);
const stampPending = (bills: BillRow[]): boolean => stampRows(bills).some((b) => !b.stamped);

function stampFlag(reg: number, side: Side, b: BillRow | undefined, st: Gate, ro: boolean): string {
  if (!b || !b.stamp || b.stamped) return "";
  if (ro) return flagSpan("印紙貼付前");
  const title = st.allowed ? "押して収入印紙の貼り付けを確認" : (st.reason ?? "");
  return `<button type="button" class="flag ff-verify" data-stampverify="${reg}:${side}" title="${esc(title)}"${st.allowed ? "" : " disabled"}>印紙貼付前</button>`;
}

export function stampVerifyScreen(reg: number, side: Side, bills: BillRow[], st: Gate, close: boolean): string {
  const off = st.allowed ? "" : ` disabled title="${esc(st.reason ?? "")}"`;
  const rows = stampRows(bills)
    .map(
      (b) =>
        `<tr><td>${esc(b.name)}</td><td>${yen(b.amount)}</td><td class="bill-no">${esc(b.slip_no)}</td><td>${yen(b.stamp)}</td><td class="bill-tick"><input type="checkbox" ${b.stamped ? "checked" : ""} data-stamp-check="${reg}:${side}:${b.line_id}" aria-label="${esc(b.name)} ${yen(b.amount)}の領収証に収入印紙${yen(b.stamp)}を貼り付けた"${off} /></td></tr>`,
    )
    .join("");
  return `<div class="ffv-screen bill-verify stamp-verify">
      <div class="big">収入印紙の貼り付け確認</div>
      <table class="lines ffv bill-table stamp-table"><thead><tr><th>事業者</th><th>金額</th><th>バーコード番号</th><th>印紙</th><th class="bill-tick">貼付</th></tr></thead><tbody>${rows}</tbody></table>
      <p class="muted">領収証に収入印紙を貼り付けたら、一枚ずつチェックを入れてください</p>
      ${close ? `<div class="ffv-foot"><button type="button" class="md ghost back-btn" data-stampverify-close="${reg}:${side}">バック</button></div>` : ""}
    </div>`;
}

// 通常のお買い物：税抜 5 万円以上をクレジットカード以外で受け取ると、レシートに収入印紙が要る。
// レシートは決済のあとに出るので、確認も決済のあと（お釣り・お礼の案内の前）
export function receiptStampScreen(reg: number, side: Side, rs: { stamp: number; base: number }, receiptNo: number | undefined, st: Gate, staffPresent = true): string {
  if (side === "floor")
    return `<div class="point-screen pair-note">${staffPresent ? msg("レシートに収入印紙を貼り付けています", "少々お待ちください") : msg("レシートに収入印紙を貼り付けます", "スタッフが向かっています")}</div>`;
  const off = st.allowed ? "" : ` disabled title="${esc(st.reason ?? "")}"`;
  return `<div class="ffv-screen bill-verify stamp-verify">
      <div class="big">収入印紙の貼り付け確認</div>
      <table class="lines ffv bill-table receipt-stamp-table"><thead><tr><th>レシート</th><th>金額（税抜）</th><th>印紙</th><th class="bill-tick">貼付</th></tr></thead><tbody><tr><td>No.${receiptNo ?? ""}</td><td>${yen(rs.base)}</td><td>${yen(rs.stamp)}</td><td class="bill-tick"><input type="checkbox" data-receipt-stamp="${reg}:${side}" aria-label="レシートに収入印紙${yen(rs.stamp)}を貼り付けた"${off} /></td></tr></tbody></table>
      <p class="muted">レシートに収入印紙を貼り付けたら、チェックを入れてください</p>
    </div>`;
}

export function billPayCard(count: number, selfOperated = false): string {
  return `<div class="point-screen bill-pay">
      ${msg(`公共料金${billN(count)}を受け付けます`, selfOperated ? "現金はスタッフがお預かりします<br>スタッフをお呼びください" : "現金でお支払いください")}
    </div>`;
}

export function billHandover(reg: number, side: Side, count: number, st: Gate, change = 0): string {
  // お釣りがないときは「お釣り」を外す（B-6）
  if (side === "floor")
    return `<div class="point-screen bill-done">
      ${msg(`公共料金${billN(count)}　支払いが完了しました`, change ? "払込票とレシート、お釣りをお受け取りください" : "払込票とレシートをお受け取りください")}
    </div>`;
  return `<div class="point-screen bill-done">
      ${msg(`公共料金${billN(count)}`, "払込票に収納印を押してお渡しください")}
      <div class="point-choices">${btn("お渡し済", { type: "hand_over_bills", register: reg, side }, st, "primary")}</div>
    </div>`;
}

/** 宅配便の決済のあと：お客様控えの伝票のお渡し。伝票ごとに1枚、複数口は何個口でも1枚。枚数は両画面に出す */
export function parcelHandover(reg: number, side: Side, count: number, st: Gate): string {
  if (side === "floor")
    return `<div class="point-screen bill-done">
      ${msg(`控え伝票${billN(count)}`, "控え伝票をお受け取りください")}
    </div>`;
  return `<div class="point-screen bill-done">
      ${msg(`控え伝票${billN(count)}`, "お客様控えの伝票をお渡しください")}
      <div class="point-choices">${btn("お渡し済", { type: "hand_over_bills", register: reg, side }, st, "primary")}</div>
    </div>`;
}

/** 決済後のチケットのお渡し。スタッフはお渡しした枚数、お客様は受け取った枚数を、それぞれ入力欄に入力する（発券枚数は見せない）。
 *  どちらの入力も発券枚数とだけ比べ（スタッフとお客様の入力どうしは比べない）、一致しない側にだけ警告を出す。
 *  両方が一致したらお渡し完了。それまでレシートもお釣りも出さず、完了するとお釣り・お礼の画面に進む */
export function ticketHandover(reg: number, side: Side, rows: TicketRow[], issued = true, received: number | null = null, handed: number | null = null, st?: Gate): string {
  const total = rows.reduce((n, t) => n + t.issued, 0);
  // 発券はお店全体で先入れ先出し。先に支払ったレジのお渡しが済むまで、このレジは発券を待つ
  if (!issued)
    return `<div class="point-screen ticket-wait">
      ${side === "floor" ? msg(`チケット${billN(total)}`, "発券の順番をお待ちください") : msg("チケットの発券待ち", "ほかのレジのチケットのお渡しが済むと発券します")}
    </div>`;
  const counter = side === "counter";
  const value = counter ? handed : received;
  const field = st?.allowed === false
    ? `<button type="button" class="pad-field" data-fit="000" disabled>${value ?? ""}</button>`
    : padField(reg, side, counter ? "tkh" : "tkr", value === null ? "" : String(value), "", counter ? "お渡し枚数" : "受け取り枚数");
  const note = value === null || value === total
    ? ""
    : `<p class="ticket-alert">${counter ? "発券枚数とお渡し枚数が一致しません" : "申込数と受け取り数が一致しません"}<br>再度ご確認ください</p>`;
  return `<div class="point-screen ticket-done ${counter ? "counter-only" : "floor-only"}">
      ${msg(counter ? "お渡し枚数を入力してください" : "受け取り枚数をご入力ください")}
      <div class="parcel-fields"><label>${field}<span>枚</span></label></div>
      ${note}
    </div>`;
}

function billNote(count: number, sub: string): string {
  return `<div class="point-screen pair-note">${msg(`公共料金${billN(count)}`, esc(sub))}</div>`;
}

const confirm = (body: string): string => `<div class="confirm">${body}</div>`;

/** 大きなテキストと小さなテキスト（アプリ全体で共通、待ち受け画面が基準）
 *  大きなテキスト＝濃いグレー・太字、小さなテキスト＝薄いグレー。大きなテキストは必ず小さなテキストより上に置く
 *  引数は HTML（呼び出し側でエスケープする） */
export function msg(big: string, small = ""): string {
  return `<div class="msg"><div class="big">${big}</div>${small ? `<p class="small">${small}</p>` : ""}</div>`;
}

function pairNote(head: string, sub = ""): string {
  return `<div class="point-screen pair-note">${msg(esc(head), esc(sub))}</div>`;
}

const firstOf = (cards: string[]): string => cards.find((c) => c) ?? "";

const INSERT_DONE_MS = 30_000;

/** お客様がかざすもの（レジ画面にデモ用の「Wallet」という言葉は出さない） */
const TAP_THING: Record<string, string> = { emoney: "電子マネー", qr: "決済用バーコード", credit: "クレジットカード", points: "ポイントカード" };
/** 案内文の中の機器名（決済端末・スキャナ・入金ボックス）に下線を引き、かざす・入れる先を取り違えないようにする（user 2026-11-23） */
const device = (name: string): string => `<u class="device">${name}</u>`;
/** かざす機器：電子マネー・クレジットカードは決済端末、バーコード・ポイントカードはスキャナ（同じボックスの表示が切り替わる） */
const TAP_DEVICE = (method: string): string => device(method === "emoney" || method === "credit" ? "決済端末" : "スキャナ");

/** 現金のみの商品があるとき：キャッシュレスで払う分と、そのあと現金で払う分 */
const splitNote = (method: string, cashlessDue: number, due: number): string =>
  `${METHOD_LABEL[method]}で <b>${yen(cashlessDue)}</b>、切手・チケット・お支払いの <b>${yen(due - cashlessDue)}</b> はそのあと現金で`;

/** 支払方法を選んだときの案内。選んだ側には青文字（p.guide）で出す。
 *  inert＝その画面からは操作できない（セルフ操作モードのレジカウンター側）。青文字にせず、操作できない部品と同じグレー */
function payHint(method: string | null, blocker: string | null, inserted: number, due: number, cashlessDue = due, counter = false, settleIn: number | null = null, selfOperated = false, inert = false): string {
  if (blocker) return `<p class="muted">${esc(blocker)}</p>`;
  const guide = inert ? `<p class="guide off">` : `<p class="guide">`;
  if (method && method !== "cash") {
    // スタッフ操作モードのレジカウンター側は、キャッシュレスでスタッフのなすべき作業を出す（かざすのはお客様、バーコード決済はスタッフがスキャン）
    const op = counter ? (method === "qr" ? "決済用バーコードをスキャンしてください" : `お客様に${TAP_DEVICE(method)}の位置を案内してください`) : `${TAP_THING[method]}を${TAP_DEVICE(method)}にかざしてください`;
    const split = cashlessDue < due ? `<br>${splitNote(method, cashlessDue, due)}` : "";
    return `${guide}${op}${split}</p>`;
  }
  if (selfOperated) return "";
  if (inserted && due > 0) return `<div class="big">不足額 ${yen(due)}</div>`;
  const sec = Math.ceil((settleIn ?? INSERT_DONE_MS) / 1000);
  if (inserted) return counter ? `<div class="big">${sec}秒の無操作で、お支払いを確定します</div>` : `<div class="big">追加投入の受付 残り${sec}秒</div>`;
  if (method === "cash" && counter) return `${guide}お預かりした現金を${device("入金ボックス")}に入れ、「投入おわり」を押してください</p>`;
  if (method === "cash") return `${guide}スタッフが現金をお預かりします</p>`;
  return counter ? `<p>お預かりした現金を${device("入金ボックス")}に入れるか、支払方法を選んでください</p>` : `<p>お支払い方法をお申しつけください</p>`;
}

/** スタッフ操作モードの売り場側：スタッフが支払方法を選んだら、その決済の操作を案内する。
 *  お客様が押したボタンの案内ではないので青文字にせず、大きなテキスト／小さなテキストで出す */
function floorPayGuide(method: string, cashlessDue: number, due: number): string {
  if (method === "cash") return msg("スタッフが現金をお預かりします");
  const split = cashlessDue < due ? splitNote(method, cashlessDue, due) : "";
  // バーコード決済はスタッフがスキャンするので、お客様には提示をお願いする
  const big = method === "qr" ? "決済用バーコードをご提示ください" : `${TAP_THING[method]}を${TAP_DEVICE(method)}にかざしてください`;
  return msg(big, split || (method === "points" ? "ポイントアプリもお使いいただけます" : ""));
}

function methodRow(reg: number, side: Side, method: string | null, inserted: number, st: Gate, cls = "", unavailable: Unavailable[] = [], noCash = false): string {
  if (method === "cash" && inserted) return "";
  const off = (m: string): Gate => {
    const u = unavailable.find((x) => x.method === m);
    return u ? { allowed: false, reason: u.reason } : st;
  };
  return `<div class="row method-row ${cls}">${METHODS.filter((m) => !(noCash && m === "cash"))
    .map((m) => btn(METHOD_LABEL[m], { type: "select_payment", register: reg, side, method: m }, off(m), `seg ${method === m ? "on" : ""}`))
    .join("")}</div>`;
}

const CASH_ONLY_NOTE = "現金のみ取り扱いいたします";

function methodList(method: string | null, inserted: number, unavailable: Unavailable[] = []): string {
  if (method === "cash" && inserted) return "";
  return `<div class="row wrap method-list">${METHODS.map((m) => `<span class="seg ${method === m ? "on" : ""}${unavailable.some((u) => u.method === m) ? " off" : ""}">${METHOD_LABEL[m]}</span>`).join("")}</div>`;
}

const LINE_COLS = `<colgroup><col /><col class="c-qty" /><col /></colgroup>`;

function taxNote(v: { taxes: TaxTotal[] }): string {
  return `<span class="muted tax-note">内税 ${v.taxes.map((t) => `${esc(t.rate)} ${yen(t.tax)}`).join(" / ")}</span>`;
}

function counterLine(reg: number, l: CounterLine, v: CounterView, side: Side): string {
  const ro = side === "floor";
  const tags = [
    expiredFlag(reg, side, l, !ro),
    ffFlag(reg, side, l, find(v.actions, "check_handover"), ro),
    stampFlag(reg, side, v.bills.find((b) => b.line_id === l.id), find(v.actions, "affix_stamp"), ro),
    serviceFlag(l),
    ro ? ageFlag(l) : ageFlag(l, { type: "early_age_check", register: reg, side: "counter", start: true }, find(v.actions, "early_age_check")),
    limitFlag(l),
  ].filter(Boolean);
  const coupon = couponFlags(reg, side, v.coupons, l.id, l.qty, find(v.actions, "remove_coupon"), ro);
  const remove = find(v.actions, "remove_line");
  let svc = "";
  if (l.kind === "service" && !l.done && !ro && !l.parcel && !l.pickup) {
    const a = find(v.actions, "complete_service");
    svc = `<div class="svc">
      <input type="number" inputmode="numeric" min="0" placeholder="金額" data-fit="000000" data-key="svc-${reg}-${l.id}" ${a.allowed ? "" : "disabled"} />
      <button data-form="service" data-reg="${reg}" data-line="${l.id}" ${a.allowed ? "" : "disabled"}>受付</button>
    </div>`;
  }
  // チケットは一件ずつの取り扱いで数量に意味がないので、数量の代わりに発券枚数を出す
  const n = l.tickets || l.qty;
  const qty =
    ro || isBill(l) || l.pickup || l.parcel
      ? `${n}`
      : qtyCell(reg, side, { id: l.id, qty: n }, remove, { type: "remove_line", register: reg, side, line_id: l.id }, l.kind === "service", l.fresh, lineMax(l, v.lines));
  return `<tr class="${flash(reg, l.id)}${tags.length ? " flagged" : ""}">
    <td>${esc(lineName(l))} ${[...tags, ...coupon].join(" ")}${svc}</td>
    <td class="num">${qty}</td>
    <td class="num">${l.kind === "service" && !l.done && !l.amount ? "—" : amountCell(l.amount, v.coupons, l.id)}</td>
  </tr>`;
}

/** チケットはほかの商品と同じ会計にしないので、チケットの明細があれば数量の列は「発券枚数」 */
const qtyHead = (lines: { tickets: number }[]): string => (lines.some((l) => l.tickets > 0) ? "発券枚数" : "数量");

const isBill = (l: { kind: string; done?: boolean; cash_only: boolean }): boolean => l.kind === "service" && !!l.done && l.cash_only;

export const qtyEntry = new Map<string, { id: number; digits: string }>();

/** 数量 0 の確認（user 2026-11-25）。テンキーで 0 を決定したら、すぐには取り除かず年確と同じ形の確認の画面を出す。
 *  同じ商品の行が複数あると（ソフトドリンク×3・サンドイッチ×1・ソフトドリンク×24）どの行が消えたかわかりにくく、
 *  とくにセルフ操作モードで困るので、「はい」で取り除いたら回収イベントと同じ形で、取り除いた品名と点数を見せてから明細に戻る。
 *  received：お渡し済みの FF（取り除くと回収の案内が出るので、取り除いた案内は出さない） */
export const zeroAsk = new Map<string, { id: number; name: string; qty: number; received: boolean }>();
export const zeroDone = new Map<string, { name: string; qty: number }>();
/** 取り除いた案内を出しておく時間 */
export const ZERO_DONE_MS = 2500;

function zeroAskScreen(reg: number, side: Side, id: number, st: Gate): string {
  return `<div class="point-screen">
      <div class="big">数量が0の行を明細から削除しますか？</div>
      <div class="point-choices">${btn("はい", { type: "set_qty", register: reg, side, line_id: id, qty: 0 }, st, "primary")}</div>
    </div><div class="back-foot"><button type="button" class="md ghost back-btn" data-zero-back="${reg}:${side}">バック</button></div>`;
}

/** 数量 0 の確認と取り除いた案内。どちらもなければ "" */
function zeroScreen(reg: number, side: Side, lines: { id: number }[], st: Gate): string {
  const key = `${reg}:${side}`;
  const done = zeroDone.get(key);
  if (done) return collectScreen("数量が0の行を明細から取り除きました", [done], "");
  const ask = zeroAsk.get(key);
  if (ask && !lines.some((l) => l.id === ask.id)) zeroAsk.delete(key);
  return zeroAsk.has(key) ? zeroAskScreen(reg, side, ask!.id, st) : "";
}

/** 日配食品は数量を増やせない。同じ商品でも一点ずつ販売期限が違うので、一つを読んで数量を増やすと
 *  期限切れの品がお客様に渡ってしまう（ポカヨケ）。続けて読んでも一点ずつ別の行になるので、
 *  数量の欄は「削除」と数字だけ（サービス商品と同じ固定の形）。数字の枠は数量フォームと同じ幅にして、
 *  削除・数字・空きの位置を数量フォームのある明細（−・数字・＋）とそろえる（user 2026-11-21） */

/** 数量の欄。販売個数の上限（max）に達した明細は＋を出さない（幅は残して列をそろえる） */
function qtyCell(reg: number, side: Side, l: { id: number; qty: number }, st: Gate, remove: Command, fixed = false, fresh = false, max?: number): string {
  if (!st.allowed) return `${l.qty}`;
  if (fresh) return qtyCell(reg, side, l, st, remove, true);
  if (fixed) return `<span class="qty-step">${btn("削除", remove, st, "small neg")}<b class="qty-fixed" data-fit="00">${l.qty}</b><i class="qty-pad" aria-hidden="true"></i></span>`;
  const step = (d: number): Command => ({ type: "set_qty", register: reg, side, line_id: l.id, qty: l.qty + d });
  const minus = l.qty <= 1 ? btn("削除", remove, st, "small neg") : btn("−", step(-1), st, "small neg");
  const e = qtyEntry.get(`${reg}:${side}`);
  const typing = e?.id === l.id;
  const shown = typing ? e.digits || "　" : String(l.qty);
  const key = `<button type="button" class="pad-field qty-key${typing ? " typing" : ""}" data-fit="00" data-qtyentry="${reg}:${side}:${l.id}" aria-label="数量 ${l.qty}、押すとテンキーで数量を入力">${esc(shown)}</button>`;
  const plus = max !== undefined && l.qty >= max ? `<i class="qty-plus-gone" aria-hidden="true"></i>` : btn("＋", step(1), st, "small neg");
  return `<span class="qty-step">${minus}${key}${plus}</span>`;
}

/** テンキーの空きのます目 */
const PAD_GAP = `<span class="pad-gap"></span>`;

export function qtyPopup(r: RegisterView, side: Side): string {
  const reg = r.id;
  const e = qtyEntry.get(`${reg}:${side}`);
  const l = e && r.counter.lines.find((x) => x.id === e.id);
  if (!e || !l) return "";
  const k = (key: string, label = key, cls = "pad-key") => `<button type="button" class="${cls}" data-qtypad="${reg}:${side}:${key}">${label}</button>`;
  const ok = e.digits !== "";
  return `<div class="qty-pop" data-qtypad-backdrop="${reg}:${side}">
      <div class="qty-pop-box" role="dialog" aria-label="${esc(l.name)}の数量">
        <div class="qty-pop-name">${esc(l.name)}</div>
        <div class="qty-pop-value">${esc(e.digits) || `<span class="muted">新しい数量</span>`}</div>
        <div class="qty-pop-note muted">いまの数量 ${l.qty}</div>
        <div class="qty-pop-keys">${["7", "8", "9", "4", "5", "6", "1", "2", "3"].map((d) => k(d)).join("")}${PAD_GAP}${k("0")}${PAD_GAP}${k("cancel", "バック", "pad-key pad-fn ghost back-btn")}${k("back", "←", "pad-key pad-fn neg")}<button type="button" class="pad-key pad-fn primary" data-qtypad="${reg}:${side}:ok"${ok ? "" : " disabled"}>決定</button></div>
      </div>
    </div>`;
}

export type PadTarget = "pcm" | "pkg" | "post" | "birth" | "ffv" | "tkh" | "tkr" | "inlet" | "mamt" | "mpw" | "ppt" | "cpn" | "shf" | "shq" | "shr";
/** error：テンキーの「決定」で送った入力が受け付けられなかった理由。テンキーを開いたまま表示し、次のキーで消す */
export type PadEntry = { target: PadTarget; line?: number; digits: string; error?: string };
export const padEntry = new Map<string, PadEntry>();
export const padValue = new Map<string, string>();
export const padValueKey = (reg: number, target: PadTarget, line?: number): string => `${reg}:${target}:${line ?? ""}`;
export const PAD: Record<PadTarget, { title: string; unit: string; max: number; decimal?: boolean; code?: boolean }> = {
  pcm: { title: "三辺の長さの合計", unit: "cm", max: 3 },
  pkg: { title: "荷物の重さ", unit: "kg", max: 3, decimal: true },
  post: { title: "お届け先の郵便番号（7桁）", unit: "", max: 7, code: true },
  birth: { title: "身分証の生年月日（西暦8桁）", unit: "", max: 8, code: true },
  ffv: { title: "お渡し数", unit: "", max: 3, code: true },
  tkh: { title: "お渡し枚数", unit: "枚", max: 3, code: true },
  tkr: { title: "受け取り枚数", unit: "枚", max: 3, code: true },
  inlet: { title: "入金", unit: "円", max: 6 },
  mamt: { title: "出金する金額", unit: "円", max: 6 },
  mpw: { title: "店舗パスワード", unit: "", max: 8, code: true },
  ppt: { title: "使うポイント数", unit: "P", max: 5 },
  cpn: { title: "取り消す枚数", unit: "枚", max: 3 },
  shf: { title: "棚番号", unit: "番", max: 3 },
  shq: { title: "お求めの数量", unit: "", max: 2 },
  shr: { title: "読み取り数", unit: "", max: 2, code: true },
};
/** 入力フォームの幅の見本：いちばん長く打ち込んだときの表示（law.ts fitForms が幅を決める） */
const padFit = (target: PadTarget): string => padShow(target, "0".repeat(PAD[target].max)) + (PAD[target].decimal ? "." : "");
export const padShow = (target: PadTarget, digits: string): string =>
  target === "mpw" ? "●".repeat(digits.length) : target === "post" && digits.length > 3 ? `${digits.slice(0, 3)}-${digits.slice(3)}` : digits;

/** 入力欄。st を渡した欄はテンキーの「決定」でそのまま送信する（画面側に決定ボタンを置かない）ので、操作できないときは欄ごと押せなくする */
function padField(reg: number, side: Side, target: PadTarget, value: string, placeholder: string, aria: string, line?: number, cls = "", st?: Gate): string {
  const typing = padEntry.get(`${reg}:${side}`);
  const on = typing?.target === target && typing.line === line;
  const shown = padShow(target, value);
  const off = st && !st.allowed ? ` disabled title="${esc(st.reason ?? "")}"` : "";
  return `<button type="button" class="pad-field ${cls}${on ? " typing" : ""}" data-fit="${esc(padFit(target))}" data-padopen="${reg}:${side}:${target}:${line ?? ""}" aria-label="${esc(aria)}（押すとテンキーで入力）"${off}>${
    shown ? esc(shown) : `<span class="placeholder">${esc(placeholder)}</span>`
  }</button>`;
}

export function padPopup(r: RegisterView, side: Side): string {
  const reg = r.id;
  const e = padEntry.get(`${reg}:${side}`);
  if (!e) return "";
  const d = PAD[e.target];
  const k = (key: string, label = key, cls = "pad-key") => `<button type="button" class="${cls}" data-pad="${reg}:${side}:${key}">${label}</button>`;
  const inserted = e.target === "inlet" ? (r.emoney && !r.menu ? r.emoney.inserted : !r.menu ? r.counter.inserted : 0) : 0;
  const ok = e.digits !== "" ? d.code || Number(e.digits) > 0 : e.target === "inlet" && !r.menu && inserted > 0;
  const now = e.target === "inlet" && inserted ? `<div class="qty-pop-note muted">入金済み ${yen(inserted)}</div>` : "";
  const name = e.target === "ffv" ? r.counter.lines.find((l) => l.id === e.line)?.name : undefined;
  const held = e.target === "shr" ? r.counter.lines.find((l) => l.id === e.line) : undefined;
  const title = name ? `${name}の${side === "floor" ? "お受け取り数" : "お渡し数"}` : held ? `${lineName(held)}の読み取り数` : d.title;
  // 最下段は左から バック・削除（←）・決定、どれも数字のキーと同じ大きさ（user 2026-11-17）
  const last = `${PAD_GAP}${k("0")}${d.decimal ? k(".", ".") : PAD_GAP}${k("cancel", "バック", "pad-key pad-fn ghost back-btn")}${k("back", "←", "pad-key pad-fn neg")}<button type="button" class="pad-key pad-fn primary" data-pad="${reg}:${side}:ok"${ok ? "" : " disabled"}>決定</button>`;
  const shown = padShow(e.target, e.digits);
  // チケットの枚数は売り場側・レジカウンター側それぞれ専用の入力。その側では操作可能部品として青で描く
  const only = e.target === "tkr" ? " floor-only" : e.target === "tkh" ? " counter-only" : "";
  return `<div class="qty-pop${only}" data-pad-backdrop="${reg}:${side}">
      <div class="qty-pop-box" role="dialog" aria-label="${esc(title)}">
        <div class="qty-pop-name">${esc(title)}</div>
        <div class="qty-pop-value">${shown ? `${esc(shown)}${d.unit ? `<small> ${d.unit}</small>` : ""}` : `<span class="muted">${d.unit || "　"}</span>`}</div>
        ${now}${e.error ? `<div class="pad-error" role="alert">${esc(e.error)}</div>` : ""}
        <div class="qty-pop-keys">${["7", "8", "9", "4", "5", "6", "1", "2", "3"].map((x) => k(x)).join("")}${last}</div>
      </div>
    </div>`;
}

/** 二千円札は取り扱わないので、自動釣銭機がそのまま出金ボックスに返す。なぜ戻ってきたかを両画面に出し、出金ボックスから取り出すと消える。
 *  現金は自動釣銭機のあるレジカウンター側で扱うので、お客様にはスタッフが返す */
function returned2000(side: Side): string {
  return confirm(
    side === "counter"
      ? msg("二千円札を返却しました", "取り扱い対象外の紙幣です<br>出金ボックスからお客様にお返しください")
      : msg("二千円札はご利用いただけません", "スタッフがお返しいたします"),
  );
}

/** 呼び鈴が不通（セルフ操作モード）：呼び出しが届かないので、お客様に店員へ直接声をかけてもらう */
function bellDeadScreen(): string {
  return confirm(msg("呼び出し端末が動作していません", "お手数ですが、店員に直接お声かけください"));
}

/** 店舗の緊急連絡先：オーナーと担当スーパーバイザー（シミュレーターの架空の番号） */
const STORE_CONTACTS = [
  ["オーナー：", "090-0000-0000"],
  ["担当スーパーバイザー：", "090-0000-0001"],
] as const;
/** 非常事態モードのレシートに印字する店舗住所（シミュレーターの架空の住所） */
const STORE_ADDRESS = "〒000-0000 〇〇県〇〇市〇〇町1-2-3";

/** シミュレーターの時刻（snap.now の時間軸）を壁時計の時刻にして「11月14日 13:52:10」 */
function simClock(snap: Snapshot, t: number): string {
  const d = new Date(Date.now() - (snap.now - t));
  return `${d.getMonth() + 1}月${d.getDate()}日 ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

/** 非常事態モード（旧 エマージェンシーモード）：セルフ操作モードでスタッフがログインしないまま、呼び鈴を3分以上押しっ放し、
 *  または3分以内に30回以上鳴らした（core emergency_due）。両画面を警告（赤の大きなテキスト・オレンジの小さなテキスト・やわらかい黄色）に置き換える。
 *  レジカウンター側は帯（二段目）を出さず、「非常事態モードを解除します」の案内と解除ボタンだけ。オーナーと担当スーパーバイザーの連絡先は最下段
 *  （emergencyContactsRow）。解除はログインなしで誰でも押せる（駆け付けた警察官・救急隊が解除する、user 2026-11-14）。ログインだけでは解除しない */
function emergencyScreen(r: RegisterView, side: Side): string {
  const body = `${msg(
    "スタッフの応答がありません",
    "事件または事故の可能性があります<br>ご自身の安全を確保の上、通報をお願いいたします",
  )}<div class="sos-contact"><p class="sos-tel"><span>警察：<b>110</b></span><span>消防救急：<b>119</b></span></p><p class="small">緊急連絡先と店舗住所を記載したレシートを出力します</p></div>`;
  if (side === "floor") return `<div class="confirm change-alert emergency">${body}</div>`;
  // 解除はログインなしで誰でも押せる（駆け付けた警察官・救急隊も、user 2026-11-14）。表示のみの側でも押せるよう counter-only に入れる
  const end = `<span class="counter-only">${btn("解除", { type: "end_emergency", register: r.id }, undefined, "primary")}</span>`;
  return `<div class="confirm change-alert emergency">${msg("非常事態モードを解除します")}${end}</div>`;
}

/** 非常事態モード中のレジカウンター側の最下段：オーナーと担当スーパーバイザーの連絡先（ヘッダーと同じ赤で点滅） */
function emergencyContactsRow(): string {
  return `<div class="call-row calling"><p class="sos-store">${STORE_CONTACTS.map(([who, tel]) => `<span>${who}<b>${tel}</b></span>`).join("")}</p></div>`;
}

/** 非常事態モードを解除した直後のレジカウンター側：発動時刻と解除時刻を印字したレシートを出した案内（次の操作か10秒で閉じる） */
function emergencyEnded(snap: Snapshot, log: { started_at: number; ended_at: number }): string {
  return confirm(`${msg("非常事態モードを解除しました", "発動時刻と解除時刻を記載したレシートを出力しました")}<p class="sos-log"><span>発動：${simClock(snap, log.started_at)}</span><span>解除：${simClock(snap, log.ended_at)}</span></p>`);
}

export function callScreen(r: RegisterView): string {
  const v = r.counter;
  // 用件は最初の呼び出しの一件だけ（「＆」で繋がない）。スタッフがレジに着けば、残りはお客様との対話でわかる（user 2026-11-14）。
  // 用件はコアが決める：ボタンの呼び出しはボタンの文言、商品登録・お会計からの呼び出しは「お支払い」「宅配便」など具体的に
  const first = [...v.calls].sort((a, b) => a.created_at - b.created_at || a.id - b.id)[0];
  const reason = first?.topic ?? "";
  const bill = first?.kind === "bill" ? first : undefined;
  // 用件だけを第一待ち受けの「セルフレジ」と同じ特大の文字で（呼び鈴の絵・詳細・経過時間は出さない。経過秒数は最下段に出す、user 2026-11-14）。
  // 公共料金の枚数だけは対応の準備に要るので残す。長い用件は画面の幅に収まるよう文字を小さくする
  return `<div class="call-screen">
      <b class="call-reason mode-big">${esc(reason)}</b>
      ${bill ? `<p class="bill-call"><span class="bill-n">${esc(bill.detail)}</span></p>` : ""}
      <p class="small">鳴動を止めるにはログインしてください</p>
    </div>`;
}

function cashOnlyWait(names: string[]): string {
  return `<div class="point-screen">
      ${msg(`${esc(names.join("・"))}は現金のみのお取り扱いです`, "スタッフをお呼びしました<br>そのままお待ちください")}
    </div>`;
}

/// 試作：電子錠のロッカー（user 2026-12-07）。お客様が売り場側で番号を選ぶ → 年齢制限のある商品は身分証をスキャナで読ませる
/// （身分証のない方はスタッフが可搬性端末で承認） → 扉が開く → 取り出してスキャナで読む。レジカウンター側は同じ案内を見るだけ
export function lockerScreen(r: RegisterView, side: Side): string {
  const l = r.locker;
  const reg = r.id;
  const floor = side === "floor";
  const st = find(r.floor.actions, "hold_shelf");
  const back = floor ? backCorner({ type: "locker_back", register: reg, side }) : "";
  if (l.ask != null && l.remote) return `<div class="point-screen">${msg("スタッフが確認しています", "そのままお待ちください")}</div>${back}`;
  if (l.ask != null)
    return `<div class="point-screen">${msg("身分証をスキャナにかざしてください", `ロッカー${l.ask}　${esc(l.name ?? "")}は${l.age ?? 20}歳以上の年齢確認が必要です`)}</div>${back}${
      floor ? `<div class="skip-foot">${btn("身分証がない", { type: "locker_no_id", register: reg, side }, st, "md skip")}</div>` : ""
    }`;
  if (l.open != null)
    return `<div class="point-screen">${msg(`ロッカー${l.open}の扉が開きました`, l.hand.length ? `取り出した商品をスキャナで読み取り、扉を閉めてください（あと${l.hand.length}点）` : "商品を取り出して、スキャナで読み取ってください")}</div>${back}`;
  if (l.hand.length) return `<div class="point-screen">${msg("取り出した商品をスキャナで読み取ってください", `あと${l.hand.length}点`)}</div>`;
  return "";
}

function cashCallWait(): string {
  return `<div class="point-screen">
      ${msg("現金は店員がお預かりいたします", "店員が向かっています")}
    </div>`;
}

function ageWait(age: number): string {
  return `<div class="point-screen">
      ${msg("年齢確認が必要な商品が含まれています", `${age}歳前後のお客様は身分証をご準備ください`)}
    </div>`;
}

/** 外国人の身分証（法令の年確でも認める）。並べると日本人にも外国人にも冗長なので、日本語の案内の下に英語で添える。
 *  店舗が任意で決めた年確（花火など）には添えない：日本語を介さない外国人の小中高生が買うのはまれ */
const FOREIGN_IDS = `<span lang="en" data-i18n-skip>Also OK: Residence Card, Special Permanent Resident Certificate, Passport</span>`;

/** 年確のあいだの売り場側。スタッフが「する」を選んだら身分証の提示をお願いし、
 *  スタッフが生年月日を打ち始めたら（テンキーを開いたら）判定中であることと、個人情報を残さないことを伝える */
function ageNote(reg: number, v: CounterView): string {
  if (!v.id_pending) return pairNote("年齢確認が必要な商品が含まれています");
  const typing = padEntry.get(`${reg}:counter`)?.target === "birth" || !!padValue.get(padValueKey(reg, "birth"));
  return typing
    ? pairNote("生年月日から年齢を判定しています", "端末は個人情報を保存しません")
    : `<div class="point-screen pair-note">${msg(
        "年齢確認が必要な商品が含まれています",
        v.age_official_id
          ? `免許証またはマイナンバーカードの提示をお願いいたします<br>${FOREIGN_IDS}`
          : "学生証など顔写真付きの身分証の提示をお願いいたします<br>デジタル身分証はご利用いただけません",
      )}</div>`;
}

function ageStep(reg: number, v: CounterView, side: Side, a: (n: Action) => Gate): string {
  const age = v.required_age;
  if (!age || side === "floor") return "";
  return v.age_choice_pending || v.id_pending ? idCard(reg, age, v, a) : "";
}

export const flashing = new Set<string>();
const flash = (reg: number, id: number): string => (flashing.has(`${reg}:${id}`) ? "flash" : "");

/** 適用先の決まっていないクーポンだけ行を出す。適用先が決まると行は消え、対象商品の明細にフラグが立つ */
export function couponRows(reg: number, side: Side, coupons: Coupon[], st: Gate, ro = false): Row[] {
  return coupons
    .filter((c) => c.line_id === null)
    .map((c) => [
      c.id,
      `<tr class="coupon ${flash(reg, c.id)}"><td>${waitingFlag(c)}</td><td class="num">${
        ro ? "1" : qtyCell(reg, side, { id: c.id, qty: 1 }, st, { type: "remove_coupon", register: reg, side, coupon_id: c.id }, true)
      }</td><td class="num"><span class="muted">対象商品待ち</span></td></tr>`,
    ]);
}

/** 適用先のないクーポンは品目の欄にフラグ一つだけ：「割引 50 サンドイッチ」「引換券 ソフトドリンク」。
 *  対象商品が見つかるとこのフラグが対象商品の明細へ移り（「値引き 50」「お引換え」）、紐づいたことが見て取れる */
function waitingFlag(c: Coupon): string {
  const head = c.kind.kind === "discount" ? `割引 ${c.kind.yen.toLocaleString("ja-JP")}` : "引換券";
  // 狭い欄では「割引 50」と商品名の間で折り返す（語の途中で折らない）
  return `<span class="flag coupon-flag wait"><span>${esc(head)}</span> <span>${esc(c.target_name)}</span></span>`;
}

/** 明細に効いているクーポンのフラグ。割引券は「値引き 50」、引換券は「お引換え」。数量が 2 以上の明細には
 *  効いている枚数を添える（「お引換え ×1」「値引き 50 ×2」）。三本のうち一本だけ引き換えたことが見て取れるように。
 *  取引を止めないので行は警告色に染めない。操作できる側では押すとそのクーポンを取り消す（返却の案内が出る） */
export function couponFlags(reg: number, side: Side, coupons: Coupon[], lineId: number, qty: number, st: Gate, ro: boolean): string[] {
  const on = coupons.filter((c) => c.line_id === lineId);
  const groups: [string, Coupon[]][] = [
    ["お引換え", on.filter((c) => c.kind.kind === "exchange")],
    ["値引き", on.filter((c) => c.kind.kind === "discount")],
  ];
  return groups
    .filter(([, cs]) => cs.length)
    .map(([label, cs]) => {
      const each = label === "値引き" ? ` ${(cs[0].discount ?? 0).toLocaleString("ja-JP")}` : "";
      const text = `${label}${each}${qty >= 2 ? ` ×${cs.length}` : ""}`;
      const last = cs[cs.length - 1];
      if (ro || !st.allowed) return `<span class="flag coupon-flag">${esc(text)}</span>`;
      // 一枚なら押すとそのまま取り消す。複数なら取り消す枚数を入力する画面を開く
      if (cs.length === 1) return btn(text, { type: "remove_coupon", register: reg, side, coupon_id: last.id }, st, "flag coupon-flag");
      return `<button type="button" class="flag coupon-flag" data-couponcancel="${reg}:${side}:${lineId}:${cs[0].kind.kind}">${esc(text)}</button>`;
    });
}

/** 取り消す枚数を入力する画面を開いている明細とクーポンの種類（レジ:側 → 明細の番号・種類） */
export const couponCancel = new Map<string, { line: number; kind: string }>();

/** 同じ明細に同じ種類のクーポンが複数付いているときの取り消し画面。取り消す枚数を入力欄に打ち込み、テンキーの決定で取り消す
 *  （新しく読んだクーポンから取り消す）。開く元の明細やクーポンが減って一枚以下になれば閉じる */
export function couponCancelTarget(reg: number, side: Side, coupons: Coupon[]): Coupon[] | null {
  const e = couponCancel.get(`${reg}:${side}`);
  if (!e) return null;
  const cs = coupons.filter((c) => c.line_id === e.line && c.kind.kind === e.kind);
  if (cs.length < 2) {
    couponCancel.delete(`${reg}:${side}`);
    return null;
  }
  return cs;
}

function couponCancelScreen(reg: number, side: Side, name: string, cs: Coupon[], st: Gate): string {
  const value = padValue.get(padValueKey(reg, "cpn")) ?? "";
  return `${msg(`${cs[0].name}を取り消します`, `${name}に ${cs.length}枚 適用中`)}
    <div class="parcel-fields"><label>取り消す枚数${padField(reg, side, "cpn", value, `例 1`, "取り消す枚数", undefined, "", st)}<span>枚</span></label></div>
    <div class="back-foot"><button type="button" class="md ghost back-btn" data-couponclose="${reg}:${side}">バック</button></div>`;
}

/** 小計。クーポンが効いている明細は小計に取り消し線を引き、その左に値引き後の金額（0 円なら「無料」）を出す */
export function amountCell(amount: number, coupons: Coupon[], lineId: number): string {
  const off = coupons.filter((c) => c.line_id === lineId).reduce((n, c) => n + (c.discount ?? 0), 0);
  if (!off) return yen(amount);
  const net = Math.max(0, amount - off);
  return `<span class="net">${net === 0 ? "無料" : yen(net)}</span><s class="gross">${yen(amount)}</s>`;
}

type Row = [number, string];

function newestFirst(rows: Row[]): string {
  return [...rows]
    .sort((x, y) => y[0] - x[0])
    .map(([, html]) => html)
    .join("");
}

function removeCoupon(reg: number, side: Side, c: Coupon, st: Gate): string {
  return btn("取消", { type: "remove_coupon", register: reg, side, coupon_id: c.id }, st, "small ghost");
}

export function unmatchedCard(reg: number, side: Side, coupons: Coupon[], st: Gate, ro = false): string {
  const list = coupons
    .filter((c) => c.discount === null)
    .map((c) => `<li><b>${esc(c.name)}</b> ${ro ? "" : removeCoupon(reg, side, c, st)}</li>`)
    .join("");
  const [head, body] =
    side === "counter"
      ? ["適用先のないクーポンがあります", "対象商品と似た別の商品を通していないか確かめてください<br>対象商品を登録するか、クーポンを取り消すまで決済できません"]
      : ["ご利用になれないクーポンがあります", "クーポンの対象商品とお買い上げの商品が同じか、お確かめください<br>対象商品を追加するか、クーポンを取り消すとお支払いに進めます"];
  return `<div class="point-screen coupon-screen">${msg(head, body)}<ul class="coupon-list">${list}</ul></div>`;
}

export function returnedCard(reg: number, side: Side, returned: Returned[], done: boolean): string {
  if (!returned.length) return "";
  const list = returned.map((c) => `<li><b>${esc(c.name)}</b></li>`).join("");
  const head =
    side === "counter"
      ? "取り消したクーポンをお客様に返却してください"
      : returned.every((c) => c.unmatched)
        ? "適用先のなかったクーポンをお返しします"
        : "取り消したクーポンをお返しします";
  const label = side === "counter" ? "返却しました" : "受け取りました";
  return `<div class="point-screen coupon-screen">${msg(head)}<ul class="coupon-list">${list}</ul>${
    done ? `<div class="point-choices">${btn(label, { type: "dismiss_returned", register: reg }, undefined, "primary")}</div>` : ""
  }</div>`;
}

export const scanGuide = new Map<string, GuideKind>();
export type GuideKind = "item" | "bag" | "point" | "pay" | "coupon" | "shop" | "parcel" | "bill";
/** セルフ操作モードの案内ボタン。一段目＝商品・レジ袋・お支払い・宅配便、二段目＝ポイント・クーポン（user 2026-11-16） */
// 並べ方（行の分け方・位置）はレイアウトの法則（law.ts）が決めるので、ここでは順番だけを書く
const GUIDES: [GuideKind, string, string][] = [
  ["item", "商品", "商品のバーコードをスキャンしてください"],
  ["bag", "レジ袋", "レジ袋のバーコードをスキャンしてください"],
  ["pay", "お支払い", "支払い用紙のバーコードをスキャンしてください"],
  ["parcel", "宅配便", "送り状または受け取り用のバーコードをスキャンしてください"],
  ["point", "ポイント", "ポイントカードまたはポイントアプリのバーコードをスキャンしてください"],
  ["coupon", "クーポン", "引換券、割引券のバーコードをスキャンしてください"],
];

const modeTitle = (staffOperated: boolean): string => `<span class="mode-title ${staffOperated ? "staff-operated" : "self-operated"}">${staffOperated ? "スタッフ操作モード" : "セルフ操作モード"}</span>`;

/** 待ち受けの帯：会計ボタンを含む帯（.reg-top）と同じ縦幅。呼び鈴（大きめ）を中央に、左に言語切り替え、右に電子マネー（チャージ・残高照会）を寄せる
 *  言語切り替えは押した側の画面だけを切り替える（日本語・英語、標準は英語）。セルフ操作モードのレジカウンター側は操作不可。
 *  電子マネーはスタッフ操作モードの売り場側では表示のみ。その側は呼び鈴がないので、言語と電子マネーを中央に詰める。商品登録が始まると呼び鈴はヘッダーに戻る */
function welcomeBand(r: RegisterView, side: Side, emoney: Gate, emoneyRo: boolean): string {
  const mirror = ' tabindex="-1" aria-disabled="true"';
  const big = (cls: string, main: string, sub: string, ro: boolean, attrs: string) =>
    `<button type="button" class="band-btn neg ${cls}${ro ? " mirror-only" : ""}"${cls === "lang-btn" ? " data-i18n-skip" : ""}${ro ? mirror : attrs}><b>${main}</b><small>${sub}</small></button>`;
  const langRo = r.mode === "self_operated" && side === "counter";
  const cmd = { type: "start_emoney", register: r.id, side, kind: "menu" };
  const lang = big("lang-btn", "Language", "言語", langRo, ` data-lang="${r.id}:${side}" title="この画面の言語を切り替える／Switch this screen's language"`);
  const money = big("emoney-btn", "電子マネー", "チャージ・残高照会", emoneyRo, ` data-cmd="${esc(JSON.stringify(cmd))}"${emoney.allowed ? "" : ` disabled title="${esc(emoney.reason ?? "")}"`}`);
  // 呼び鈴のない側（スタッフ操作モードの売り場側）は空きを作らず、両ボタンを中央に詰める
  const bell = bellBtn(r, side);
  return `<div class="reg-top welcome-band"><div class="band-row" data-law>${lang}${bell ? `<span class="bell-slot">${bell}</span>` : ""}${money}</div></div>`;
}

export function welcome(r: RegisterView, side: Side, emoney?: Gate): string {
  const reg = r.id;
  const on = scanGuide.get(`${reg}:${side}`);
  const guide = GUIDES.find(([k]) => k === on);
  return `<div class="welcome${emoney ? " scan-welcome" : ""}">
      ${msg("バーコードをスキャンしてください", "すべてのバーコードを受け付けます")}
      <div class="guide-row" data-law>${GUIDES.map(([k, label]) => `<button type="button" class="guide-btn ${k === on ? "on" : ""}" data-guide="${reg}:${side}:${k}">${label}</button>`).join("")}</div>
      ${guide ? `<p class="guide">${guide[2]}</p>` : ""}
    </div>`;
}

/** 取消しの段階：choose＝「取引を取り消す」「商品を取り消す」の二択、void＝取引の取り消しの確認、item＝取り消す商品のスキャン待ち */
export type CancelStage = "choose" | "void" | "item";
/** 取消しを押したレジと、押した側・段階（user 2026-11-20、旧「取引中止」） */
export const cancelAsk = new Map<number, { side: Side; stage: CancelStage }>();

/** 帯の左のボタンの名前：スタッフ操作モードは「取消し」、セルフ操作モードは「取引中止」（user 2026-11-21） */
const cancelLabel = (r: RegisterView) => (r.mode === "staff_operated" ? "取消し" : "取引中止");

/** 取消し：取引を取り消すか、明細があれば商品を取り消すかを選ぶ入口。取引を取り消せるときに押せる。
 *  商品取消し（取消しキー＋スキャン）はレジの素人のお客様には学習の負担が大きいので、スタッフ操作モードだけ（user 2026-11-21）。
 *  セルフ操作モードは「取引中止」で、押すとすぐ取引の中止の確認に進む */
function cancelBtn(r: RegisterView, side: Side, st: Gate): string {
  const staff = r.mode === "staff_operated";
  const title = st.allowed ? (staff ? "取引か商品を取り消す" : "取引を中止する（確認があります）") : (st.reason ?? "");
  return `<button type="button" class="void-btn"${st.allowed ? ` data-cancel-ask="${r.id}:${side}:${staff ? "choose" : "void"}"` : " disabled"} title="${esc(title)}">${cancelLabel(r)}</button>`;
}

function cancelScreen(r: RegisterView, side: Side, view: { lines: { qty: number }[]; total: number; inserted: number }): string {
  const reg = r.id;
  const staff = r.mode === "staff_operated";
  const stage = staff ? (cancelAsk.get(reg)?.stage ?? "choose") : "void";
  // 廃棄登録・FF鮮度管理の取消しは、取引ではなく登録（明細）を取り消す
  const whole = stockEntry(r) ? "登録" : "取引";
  const acts = r.mode === "staff_operated" ? r.counter.actions : r.floor.actions;
  if (r.mode === "staff_operated" && side === "floor") return pairNote(stage === "void" ? "取引の取り消しを確認しています" : "スタッフが取り消しの操作をしています");
  const backTo = (to: CancelStage | "") => `<div class="back-foot"><button type="button" class="md ghost back-btn" data-cancel-ask="${reg}:${side}:${to}">バック</button></div>`;
  if (stage === "choose") {
    const item = find(acts, "remove_line");
    const itemBtn = `<button type="button" class="primary"${item.allowed ? ` data-cancel-ask="${reg}:${side}:item"` : ` disabled title="${esc(item.reason ?? "")}"`}>商品を取り消す</button>`;
    return `<div class="point-screen cancel-screen">
      ${msg("取り消すものを選んでください")}
      <div class="point-choices pair"><button type="button" class="ghost" data-cancel-ask="${reg}:${side}:void">${whole}を取り消す</button>${itemBtn}</div>
    </div>${backTo("")}`;
  }
  // FF はスキャンできないので、最下段に FF タブを出し、押した FF を取り消す（itemsPanel、user 2026-11-21）
  if (stage === "item")
    return `<div class="point-screen cancel-screen">${msg("取り消す商品をスキャンしてください", "FFは下のボタンを押してください")}</div>${backTo("choose")}`;
  const st = find(acts, "void_transaction");
  const back = [
    view.inserted ? `入れたお金 ${yen(view.inserted)} は出金ボックスに戻ります` : "",
    r.prepaid && r.prepaid_method === "電子マネー" ? `電子マネーで払った ${yen(r.prepaid)} は残高に戻ります` : "",
    r.prepaid && r.prepaid_method === "ポイント利用" ? `ポイントで払った ${pt(r.prepaid)} は残高に戻ります` : "",
    r.prepaid && r.prepaid_method !== "電子マネー" && r.prepaid_method !== "ポイント利用" ? `${esc(r.prepaid_method ?? "")}で払った ${yen(r.prepaid)} は取り消します` : "",
  ]
    .filter(Boolean)
    .map((s) => `<br>${s}`)
    .join("");
  return `<div class="point-screen void-screen">
      ${msg(staff ? `${whole}を取り消しますか？` : "取引を中止しますか？", `登録した ${itemCount(view.lines)}点（合計 ${yen(view.total)}）をすべて取り消します${back}`)}
      <div class="point-choices">${btn("はい", { type: "void_transaction", register: reg }, st, "primary")}</div>
    </div>${backTo(staff ? "choose" : "")}`;
}

const STAFF_OP_GUIDES: [GuideKind, string, string][] = [
  ["shop", "お買い物", "商品のバーコードをスキャンしてください"],
  ["parcel", "宅配便", "送り状または受け取り用のバーコードをスキャンしてください"],
  ["bill", "お支払い", "支払い用紙のバーコードをスキャンしてください"],
];

function staffOperatedWelcome(r: RegisterView, side: Side): string {
  const reg = r.id;
  const on = scanGuide.get(`${reg}:counter`);
  const ro = side === "floor";
  const guide = STAFF_OP_GUIDES.find(([k]) => k === on);
  const guides = STAFF_OP_GUIDES.map(
    ([k, label]) =>
      `<button type="button" class="guide-btn ${k === on ? "on" : ""}${ro ? " mirror-only" : ""}"${ro ? ' tabindex="-1" aria-disabled="true"' : ` data-guide="${reg}:counter:${k}"`}>${label}</button>`,
  ).join("");
  const [head, sub] = ro ? ["いらっしゃいませ", "ご用件をお申し付けください"] : ["お辞儀とご挨拶をしましょう", "ご用件をお伺いしてください"];
  return `${welcomeBand(r, side, find(r.counter.actions, "emoney"), ro)}<div class="welcome staff-operated-welcome">${msg(head, sub)}
      <div class="guide-row" data-law>${guides}</div>
      ${guide && !ro ? `<p class="guide">${guide[2]}</p>` : ""}
      ${welcomeFoot(r, side)}
    </div>`;
}

export function staffOperatedScreen(r: RegisterView, side: Side = r.active_side ?? "counter", snap?: Snapshot): string {
  // 廃棄登録・FF鮮度管理はレジカウンター側に買い物の明細画面を流用し、売り場側は店舗メニュー中と同じ休止中
  const stock = stockEntry(r);
  if (r.menu && !(stock && side === "counter")) return side === "counter" ? storeMenu(r, snap) : pausedScreen();
  const v = r.counter;
  const reg = r.id;
  const a = (n: Action) => find(v.actions, n);
  if (stock) return stockScreen(r, snap);
  if (r.bill_handover && !v.lines.length) return confirm(billHandover(reg, side, r.bill_handover, a("hand_over_bills"), r.last_receipt?.change_total ?? 0));
  if (r.parcel_handover && !v.lines.length) return confirm(parcelHandover(reg, side, r.parcel_handover, a("hand_over_bills")));
  if (r.ticket_handover.length && !v.lines.length) return confirm(ticketHandover(reg, side, r.ticket_handover, r.tickets_issued, r.tickets_received, r.tickets_handed, side === "counter" ? find(r.counter.actions, "hand_tickets") : find(r.floor.actions, "receive_tickets")));
  if (r.pickup_handover && !v.lines.length) return confirm(pickupHandover(reg, side, r.pickup_handover, r.last_receipt?.change_total ?? 0));
  if (r.receipt_stamp && !v.lines.length) return confirm(receiptStampScreen(reg, side, r.receipt_stamp, r.last_receipt?.no, a("affix_receipt_stamp")));
  if (r.last_receipt && !v.lines.length) return (r.change_left ? changeLeft() : confirm(r.outlet ? changeDue(side, r.outlet, r.last_receipt.method.includes("現金") ? r.last_receipt.paid : 0) : thanks(r.last_receipt)));
  if (!v.lines.length && !v.coupons.length && !v.point_card) cancelAsk.delete(reg);
  // ポイントカード（アプリ）だけ読んだときも取引は始まっているので、登録画面に進む
  if (!v.lines.length && !v.coupons.length && !v.point_card && !v.returned.length && !v.confiscated.length && !v.ff_collect.length && !zeroDone.has(`${reg}:${side}`)) return staffOperatedWelcome(r, side);
  const ro = side === "floor";
  const rows = newestFirst([...couponRows(reg, side, v.coupons, a("remove_coupon"), ro), ...v.lines.map((l): Row => [l.touched, counterLine(reg, l, v, side)])]);
  const paying = v.phase === "paying";

  const pointPending = paying && v.point_pending;
  const agePending = (paying || v.age_early) && (v.age_choice_pending || v.id_pending);
  const payStage = paying && !pointPending && !agePending;
  const ask = side === "counter" ? "決済手段をお伺いしてください" : "決済手段をお申しつけください";
  // 「ポイント利用」を選んだら、ポイントの使い方（全部・端数・指定）を選ぶ画面に切り替わる
  const pointsUsing = payStage && v.method === "points" && r.points.balance !== null && !r.prepaid;
  const pay = pointsUsing
    ? pointsUse(r, side, a("select_payment"), side === "counter" ? "ポイントのご利用方法をお伺いしてください" : null)
    : payStage
    ? `<div class="paybox pay-stage">
        ${v.method || v.inserted ? "" : `<div class="big">${ask}</div>`}
        ${side === "counter" ? methodRow(reg, side, v.method, v.inserted, a("select_payment"), "", r.unavailable) : v.method ? "" : methodList(v.method, v.inserted, r.unavailable)}
        ${r.outlet && !v.inserted && !v.method ? cashBackNote(side, r.outlet) : r.prepaid && !v.inserted && !v.payment_blocker && (!v.method || v.method === "cash") ? prepaidNote(r, v.due, v.method) : side === "floor" && v.method && !v.inserted && !v.payment_blocker ? floorPayGuide(v.method, r.cashless_due, v.due) : v.method || v.inserted || v.payment_blocker ? payHint(v.method, v.payment_blocker, v.inserted, v.due, r.cashless_due, side === "counter", v.settle_in_ms) : cashOnlyNote(r)}
        ${v.method === "cash" && !ro && v.inserted > 0 ? `<div class="finish-row">${finishInsert(reg, v.inserted, v.due, a("insert_cash"))}</div>` : ""}
      </div>`
    : agePending
      ? ageStep(reg, v, side, a)
      : "";

  // お渡し前の FF と仮登録のたばこが残るあいだ、会計ボタンは確認の画面を開く。両方あれば FF のお渡し照合が先、済むとたばこの本登録へ
  const ffWaiting = v.lines.some((l) => l.kind === "ff" && l.state === "waiting");
  const ffFirst = !paying && (ffWaiting || v.lines.some(isShelf)) && a("check_handover").allowed;
  // 販売期限切れの品を回収するまで会計は押せないので、会計ボタンはグレーアウト（core の checkout が理由つきで拒む）
  const expiredAny = v.lines.some((l) => l.expired);
  // 一部を払ったあと（電子マネーの残高を使い切って残りを現金で払うときなど）は、合計を残りのお支払い額にする
  const top = regTop(
    v.total - r.prepaid,
    itemCount(v.lines),
    (ro || paying
        ? ""
        : ffFirst && !expiredAny
          ? `<button type="button" class="primary" data-${ffWaiting ? "ffverify" : "shelfverify"}="${reg}:${side}">お会計</button>`
          : btn("お会計", { type: "checkout", register: reg, side }, a("checkout"), "primary")),
    r.points,
    ro || cancelAsk.has(reg) ? "" : cancelBtn(r, side, a("void_transaction")),
    "",
    paying && v.method === "cash" && v.inserted > 0 ? tenderSum(v.total - r.prepaid, v.inserted) : "",
    !ro,
    cancelLabel(r),
  );
  const back = ro
    ? ""
    : pointsUsing
      ? backCorner({ type: "select_payment", register: reg, side, method: "points" }, a("select_payment"))
      : paying
      ? backFoot(reg, side, a("back_to_registering"))
      : agePending
        ? backCorner({ type: "early_age_check", register: reg, side: "counter", start: false }, a("early_age_check"))
        : "";
  const screen = (body: string) => `${top}${confirm(body + (cancelAsk.has(reg) ? "" : back))}`;
  if (cancelAsk.has(reg)) return screen(cancelScreen(r, side, v));
  const zero = ro ? "" : zeroScreen(reg, side, v.lines, a("remove_line"));
  if (zero) return `${top}${confirm(zero)}`;
  const pickup = v.lines.find((l) => l.pickup)?.pickup;
  if (!paying && pickup && !pickup.matched)
    return screen(
      side === "counter"
        ? pickupStep(reg, pickup, a("complete_service"))
        : pickup.missing
          ? pairNote("申し訳ございません", "お預かりの荷物が見つかりませんでした")
          : pairNote("荷物をお持ちします", "少々お待ちください"),
    );
  const parcel = pendingParcel(v.lines);
  if (!parcel) parcelError.delete(reg);
  if (!paying && parcel)
    return screen(
      side === "counter"
        ? parcelStep(reg, parcel, a("complete_service"), multiPiece(v.lines, parcel))
        : parcelNote(reg, parcel),
    );
  if (!paying && v.parcel_ask) return screen(side === "counter" ? parcelAsk(reg, v.lines, a("parcel_next")) : pairNote("同じお届け先にお送りする荷物はございますか？"));
  const slips = v.bills.length;
  if (paying && slips && v.bill_unchecked)
    return screen(side === "counter" ? billVerifyScreen(reg, side, v.bills, a("check_bill")) : billNote(slips, "スタッフが払込票を確認しています"));
  if (paying && slips && v.stamp_pending)
    return screen(side === "counter" ? stampVerifyScreen(reg, side, v.bills, a("affix_stamp"), false) : billNote(slips, "スタッフが領収証に収入印紙を貼り付けています"));
  if (paying && slips) return screen(side === "floor" ? billPayCard(slips) : billNote(slips, "お客様に受付点数、合計金額をお伝えください"));
  if (agePending) return screen(side === "counter" ? pay : ageNote(reg, v));
  // 回収イベント・照合の済んだ案内は、それぞれのボタン（回収しました・次へ）だけで閉じる（バックで登録画面に戻っても同じ案内が残るだけなので出さない）
  const held = firstOf([confiscatedCard(reg, side, v), passedCard(reg, side, v), side === "counter" ? ffCollectCard(reg, v) : ffReturnCard(v)]);
  if (held) return `${top}${confirm(held)}`;
  const card = firstOf([
    v.coupon_unmatched ? unmatchedCard(reg, side, v.coupons, a("remove_coupon"), ro) : "",
    returnedCard(reg, side, v.returned, side === "counter"),
  ]);
  if (card) return screen(card);
  if (pointPending) return screen(side === "counter" ? pointCheck(reg, side, a("confirm_point_card")) : floorPointAsk(scanGuide.get(`${reg}:counter`) === "point"));
  scanGuide.delete(`${reg}:${side}`);
  if (payStage) return screen(pay);
  const cancelling = !ro ? couponCancelTarget(reg, side, v.coupons) : null;
  if (cancelling) return `${top}${confirm(couponCancelScreen(reg, side, v.lines.find((l) => l.id === cancelling[0].line_id)?.name ?? "", cancelling, a("remove_coupon")))}`;
  if (!ro && !paying && a("remove_line").allowed && expiredOpen(reg, side, v.lines))
    return screen(expiredScreen(reg, side, v.lines, a("remove_line"), true));
  if (ro && !paying && v.lines.some((l) => l.expired)) return screen(expiredScreen(reg, side, v.lines, null, false));
  if (!ro && !paying && ffVerifyOpen(reg, side, v.lines))
    return screen(ffVerifyScreen(reg, side, v.lines, false));
  closeFfVerify(reg, side);
  if (!ro && !paying && shelfVerifyOpen(reg, side, v.lines)) return screen(shelfVerifyScreen(reg, side, v.lines));
  shelfVerifying.delete(`${reg}:${side}`);
  if (!ro && !paying && stampVerifying.has(`${reg}:${side}`) && stampPending(v.bills))
    return screen(stampVerifyScreen(reg, side, v.bills, a("affix_stamp"), true));
  stampVerifying.delete(`${reg}:${side}`);
  return `${top}
    ${idleTop(r, side)}
    <div class="staff-head">
      <span>スタッフ：<b>${esc(v.staff)}</b>${v.role === "owner" ? "（オーナー）" : ""}</span>
      ${taxNote(v)}
    </div>
    <table class="lines cols3">${LINE_COLS}<thead><tr><th>品目</th><th>${qtyHead(v.lines)}</th><th class="num">小計</th></tr></thead>
      <tbody>${rows || `<tr><td colspan="3" class="muted empty">明細はありません<br>どのバーコードからでも読めます</td></tr>`}</tbody></table>
    ${linesFoot(r, side)}
`;
}

/** 廃棄登録・FF鮮度管理の明細画面（買い物の明細画面の流用、user 2026-12-01）。商品の登録・数量の「−」「＋」・テンキー・削除・
 *  帯の「取消し」（取引を取り消す＝明細を空にする／商品を取り消す）は販売時と同じ。「廃棄」「作成」で廃棄・作り置きの登録が成立し、
 *  明細が空になって同じ画面に留まる。フラグ（年確・販売期限切れなど販売の決まり）は出さない。明細が空のあいだは左下の「バック」で店舗メニューに戻る */
function stockScreen(r: RegisterView, snap?: Snapshot): string {
  const v = r.counter;
  const reg = r.id;
  const side: Side = "counter";
  const a = (n: Action) => find(v.actions, n);
  const label = STOCK_LABEL[r.purpose] ?? "";
  const top = regTop(
    v.total,
    itemCount(v.lines),
    // 帯の右のボタンは、廃棄登録では「廃棄」、FF鮮度管理では「作成」（user 2026-12-01、販売の「お会計」と取り違えない）
    btn(r.purpose === "waste" ? "廃棄" : "作成", { type: "checkout", register: reg, side }, a("checkout"), "primary"),
    undefined,
    cancelAsk.has(reg) ? "" : cancelBtn(r, side, a("void_transaction")),
    "",
    "",
    true,
    cancelLabel(r),
    true,
  );
  if (cancelAsk.has(reg)) return `${top}${confirm(cancelScreen(r, side, v))}`;
  const zero = zeroScreen(reg, side, v.lines, a("remove_line"));
  if (zero) return `${top}${confirm(zero)}`;
  const rows = newestFirst(v.lines.map((l): Row => [l.touched, counterLine(reg, l, v, side)]));
  const empty =
    r.purpose === "ff_make"
      ? batchTable(reg, snap?.ff_batches ?? [], snap?.now ?? 0)
      : `<p class="muted empty">廃棄する商品をスキャンするか、下のボタンで登録してください</p>`;
  const back = v.lines.length ? "" : `<div class="lines-foot"><span class="foot-l">${backBtn({ type: "open_menu", register: reg, screen: "top" })}</span><span class="foot-c"></span><span class="foot-r"></span></div>`;
  // 項目の名前は三段目の最上部の中央（無操作の残り時間の席。店舗メニューは無操作の対象外、user 2026-12-02）
  return `${top}
    <div class="idle-top"><b class="stock-title">${esc(label)}</b></div>
    <div class="staff-head">
      <span>スタッフ：<b>${esc(v.staff)}</b></span>
      ${taxNote(v)}
    </div>
    ${
      v.lines.length
        ? `<table class="lines cols3">${LINE_COLS}<thead><tr><th>品目</th><th>数量</th><th class="num">小計</th></tr></thead><tbody>${rows}</tbody></table>`
        : empty
    }
    ${back}
`;
}

function pointCheck(reg: number, side: Side, st: Gate): string {
  const reading = scanGuide.get(`${reg}:${side}`) === "point";
  return `<div class="point-screen">
      <div class="big">ポイントを付与しますか？</div>
      <div class="point-choices">
        <button type="button" class="primary ${reading ? "on" : ""}" data-guide="${reg}:${side}:point">付与する</button>
              </div>
      ${reading ? `<p class="guide">ポイントサービスのバーコードを読み取ってください</p>` : ""}
    </div>${skipCorner({ type: "confirm_point_card", register: reg, side }, st)}`;
}

const POINT_SERVICES: [string, string][] = [
  ["💳", "ポイントカード"],
  ["📱", "ポイントアプリ"],
];

/** スタッフ操作モードのポイントの確認中の売り場側。スタッフが「付与する」を選ぶまではカードの有無を尋ね、
 *  選んだ後に「ポイントをお付けします」とカードの絵を出す（スキップした取引では一度も出さない、B-6） */
function floorPointAsk(reading: boolean): string {
  if (!reading) return `<div class="point-screen">${msg("ポイントカード・アプリはお持ちですか")}</div>`;
  return `<div class="point-screen">
      <div class="big">ポイントをお付けします</div>
      <div class="point-services">${POINT_SERVICES.map(([icon, name]) => `<span class="point-service"><span class="icon">${icon}</span>${name}</span>`).join("")}</div>
    </div>`;
}

function finishInsert(reg: number, inserted: number, due: number, st: Gate): string {
  const ready: Gate = !st.allowed
    ? st
    : !inserted
      ? { ...st, allowed: false, reason: "お金を入れてください" }
      : due > 0
        ? { ...st, allowed: false, reason: `あと ${yen(due)} 入れてください` }
        : st;
  return `<span class="counter-only">${btn("投入おわり", { type: "finish_insert", register: reg }, ready, "primary")}</span>`;
}

/** 合計の下のポイント表示。付与対象の商品がなく、カードも読んでいなければ出さない */
function pointInfo(p: PointsView | undefined): string {
  if (!p || (!p.eligible && p.balance === null)) return "";
  if (p.balance === null) return `<span class="point">ポイント：未読取</span>`;
  const earn = p.eligible ? `（今回 +${pt(p.earn)}）` : "";
  return `<span class="point read">ポイント ${pt(p.balance)}${earn}</span>`;
}

const pt = (n: number): string => `${n.toLocaleString("ja-JP")}P`;


/** 受け付けなかった理由のうち、いまの画面がすでに示しているもの。同じ情報を二か所に出さないので重ねて出さない
 *  （端末の操作なら異常音だけ）。支払方法の選択・ポイントの使い方・フラグや確認画面で止まっている理由など */
const ON_SCREEN: RegExp[] = [
  /^ポイントの使い方を選んでください$/,
  /^.+が選ばれています（.+は使えません）$/,
  /^キャッシュレスの支払方法が選ばれていません$/,
  /^現金以外のお支払いが選ばれています$/,
  /^(あと .+ 入れてください|お金を入れてください)$/,
  /^電子マネーの残高が足りません\nどうするか選んでください$/,
  /^販売期限切れの商品があります\n/,
  /^スタッフが公共料金の内容を確認していません$/,
  /^収入印紙の貼り付けが確認できていません$/,
  /^(現金はスタッフがお預かりいたします\n)?スタッフをお呼びしました$/,
  /^スタッフが年齢確認をするか選んでいません$/,
  /^スタッフが身分証の生年月日を入力していません$/,
  /^ポイントカードの確認が済んでいません$/,
  /^適用先のないクーポンがあります\n/,
  /^お渡し照合（FF のお渡し数・仮登録のたばこ）が済んでいません$/,
  /^サービス商品の受付が済んでいません$/,
  /^スタッフがサービス商品の受付をするまでお待ちください$/,
  /^同じお届け先の荷物があるか選んでください$/,
  /^スタッフが向かっています\nそのままお待ちください$/,
  /^チャージか残高確認を選んでください$/,
  /^先にチャージする紙幣を入金ボックスに入れてください$/,
  /^(案内を確認してから、)?電子マネーをかざしてください$/,
];

/** 受け付けなかった理由をいまの画面が示しているか */
export const shownOnScreen = (reason: string): boolean => ON_SCREEN.some((re) => re.test(reason));

/** 受け付けなかった理由を出している時間。現れて、読めるあいだ留まり、消える */
export const REJECT_SHOW_MS = 1800;

/** 受け付けなかった理由の中身：一行目は大テキスト、改行の続き（なければ末尾のかっこ書き）は小テキストで添える */
export function rejectFlash(reason: string): string {
  const nl = reason.indexOf("\n");
  const m = nl < 0 ? /^(.+?) ?[（(](.+)[）)]$/.exec(reason) : null;
  const big = nl >= 0 ? reason.slice(0, nl) : m ? m[1]! : reason;
  const sub = nl >= 0 ? reason.slice(nl + 1) : m ? m[2]! : "";
  return `<p class="big">${esc(big)}</p>${sub ? `<p class="sub">${sub.split("\n").map(esc).join("<br>")}</p>` : ""}`;
}

/** 現金の投入が始まったら、帯の合計の下（ポイントの行の位置）に「お預かり」「お釣り」（足りなければ赤の「不足」）を出す（B-4）。
 *  合計の行は投入前と同じ形のまま（合計は残りのお支払い額）。両画面に同じ形・同じ数字で出す */
export function tenderSum(total: number, inserted: number): string {
  const diff = inserted - total;
  const cell = (label: string, amount: number, cls = "") => `<span class="tender-cell${cls}">${label} <b>${amount.toLocaleString("ja-JP")}</b>円</span>`;
  return `${cell("お預かり", inserted)}${diff >= 0 ? cell("お釣り", diff) : cell("不足", -diff, " short")}`;
}

/** 取消し・お会計が消える段階でも、同じ幅の見えない席を残す（合計の位置を全段階で動かさない、user 2026-11-18） */
const bandSlot = (label: string) => `<button type="button" class="band-slot" aria-hidden="true" tabindex="-1" disabled>${label}</button>`;

/** slots＝この面が取消し・お会計を持つ（操作できる側）。持つ面では、ボタンが消えても席を残す */
export function regTop(total: number, count: number, action: string, points?: PointsView, voidHtml = "", infoHtml = "", tender = "", slots = false, voidLabel = "取消し", always = false): string {
  // ポイントカードだけ読んだときも、取消しと読んだポイントを出す。always＝明細が空でも帯を置く（廃棄登録・FF鮮度管理）
  if (count === 0 && (points?.balance ?? null) === null && !always) return "";
  if (slots && !voidHtml) voidHtml = bandSlot(voidLabel);
  if (slots && !action) action = bandSlot("お会計");
  const point = tender || pointInfo(points);
  const info = point ? `<small class="info">${point}</small>` : "";
  const below = infoHtml ? `<small class="info below">${infoHtml}</small>` : "";
  return `<div class="reg-top"><span class="void">${voidHtml}</span><span class="mid"><span class="sum">合計 <span class="count"><b>${count}</b>点</span> <b class="total">${total.toLocaleString("ja-JP")}</b><span class="yen">円</span></span>${info}${below}</span><span class="action">${action}</span></div>`;
}

export function itemCount(lines: { qty: number }[]): number {
  return lines.reduce((n, l) => n + l.qty, 0);
}

/** 廃棄登録・FF鮮度管理の明細画面を出しているか（店舗メニューの中で、買い物の明細画面を流用する、user 2026-12-01） */
export const stockEntry = (r: RegisterView): boolean => r.menu !== null && r.purpose !== "sale";

const STOCK_LABEL: Record<string, string> = { waste: "廃棄登録", ff_make: "FF鮮度管理" };

/** 販売期限のある FF の作り置きがすべて期限切れ（デモがもう成立しないので初期化を促す、user 2026-12-04）。
 *  作り置きが一つもない（廃棄で片付けた）ときは促さない */
export const allFfExpired = (batches: FfBatchView[]): boolean => batches.length > 0 && batches.every((b) => b.expired);

/** FF鮮度管理の作り置きの一覧（明細が空のあいだ明細の場所に出す）：品目｜作り置き数｜販売期限（時刻だけ、残り時間は出さない user 2026-12-03）。
 *  寿命の短い回ほど上（販売期限の近い順、user 2026-12-01）。残りの数は出さない（FF の在庫数は画面に出さない）。
 *  販売期限の切れた回は行を淡いオレンジにして「販売期限」のフラグを品目の右隣に出す（年確・お渡し前のフラグと同じ位置、user 2026-12-03）。
 *  売り切れの回は品目の右隣に「売り切れ」と添える。押すと廃棄登録の画面に移り、その FF の期限切れの残りが
 *  明細に入った状態になる（そのまま「廃棄」で片付く、user 2026-12-01） */
function batchTable(reg: number, batches: FfBatchView[], now: number): string {
  if (!batches.length) return `<p class="muted empty">作り置きはありません<br>作り置きした FF を下のボタンで登録し、作成を押してください</p>`;
  const clock = (at: number) => {
    const d = new Date(Date.now() + at - now);
    return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  };
  const rows = [...batches]
    .sort((a, b) => a.sell_by - b.sell_by)
    .map((b) => {
      const flag: Command = { type: "waste_expired_ff", register: reg, code: b.code };
      const state = b.expired
        ? `<button type="button" class="flag" data-cmd="${esc(JSON.stringify(flag))}" title="押して廃棄登録へ">販売期限</button>`
        : b.sold_out ? `<span class="muted">売り切れ</span>` : "";
      return `<tr class="${b.expired ? "flagged" : ""}"><td>${esc(b.name)} ${state}</td><td class="num">${b.made}</td><td class="num">${clock(b.sell_by)}</td></tr>`;
    })
    .join("");
  return `<table class="lines cols3 batch-table">${LINE_COLS}<thead><tr><th>品目</th><th>数量</th><th class="num">販売期限</th></tr></thead><tbody>${rows}</tbody></table>`;
}

export function sharedScreen(r: RegisterView, snap: Snapshot, side: Side): string {
  // レジ休止も、店舗メニュー中の売り場側と同じサイネージ付きの「休止中」（user 2026-11-26）。レジカウンター側だけ添え字を再開の手順にする
  if (r.paused) return pausedScreen(side === "counter" ? "スタッフバーコードを読むと再開します" : undefined);
  if (r.emergency) return emergencyScreen(r, side);
  if (r.emergency_log && side === "counter") return emergencyEnded(snap, r.emergency_log);
  if (!r.menu && r.outlet_detail.some(([d]) => d === 2000)) return returned2000(side);
  if (r.mode === "self_operated" && side === "counter" && !r.menu && r.counter.calls.length) return callScreen(r);
  if (r.mode === "self_operated" && side === "floor" && r.bell_dead && r.counter.calls.length) return bellDeadScreen();
  if (!r.menu && (r.emoney || r.emoney_short !== null || r.emoney_partial !== null)) return confirm(emoneyScreen(r, side));
  return r.mode === "staff_operated" ? staffOperatedScreen(r, side, snap) : selfOperatedScreen(r, side);
}

function emoneyScreen(r: RegisterView, side: Side): string {
  const reg = r.id;
  const ro = r.mode === "staff_operated" && side === "floor";
  const actions = r.mode === "self_operated" ? r.floor.actions : r.counter.actions;
  const close = (label: string) =>
    ro ? "" : `<div class="back-foot">${btn(label, { type: "close_emoney", register: reg, side }, find(actions, "emoney"), "md ghost back-btn")}</div>`;
  if (r.emoney_partial !== null) {
    const rest = Math.max(0, r.counter.due - r.emoney_partial);
    const st = find(actions, "resolve_emoney_short");
    const go = (label: string, c: ShortChoice, cls: string) => btn(label, { type: "resolve_emoney_short", register: reg, side, choice: c }, st, cls);
    const other = ro ? "" : `<div class="back-foot">${go("他の決済を使う", "cancel", "md ghost back-btn wide")}</div>`;
    const note = `電子マネーの残高 <b>${yen(r.emoney_partial)}</b> を引き出し、残り <b>${yen(rest)}</b> を現金でお支払いいただきます`;
    if (!r.emoney_partial_ok)
      return `<div class="point-screen emoney-screen">
          ${msg("お支払い方法の確認", note)}
          ${ro ? "" : `<div class="point-choices">${go("確認しました", "cash_confirmed", "primary")}</div>`}
        </div>${other}`;
    return `<div class="point-screen emoney-screen">
        ${msg(`電子マネーを${device("決済端末")}にかざしてください`, note)}
      </div>${other}`;
  }
  if (r.emoney_short !== null) {
    const st = find(actions, "resolve_emoney_short");
    const choice = (label: string, c: ShortChoice, cls = "") => btn(label, { type: "resolve_emoney_short", register: reg, side, choice: c }, st, cls);
    const short = Math.max(0, r.counter.due - r.emoney_short);
    const staffOp = r.mode === "staff_operated";
    if (!staffOp) {
      // セルフ操作モード：残高不足の時点ではスタッフを呼ばない（他の決済を使うならスタッフの無駄足になる）。
      // 「チャージまたは現金併用」（左・消極）でスタッフを呼び、「他の決済を使う」（右・積極）で支払方法の選択へ。
      const called = r.counter.calls.some((c) => c.kind === "emoney");
      // スタッフを呼んだあとは「他の決済を使う」も出さない（押されるとスタッフの無駄足になる）
      const buttons = called
        ? ""
        : `<div class="point-choices pair">${choice("チャージまたは現金併用", "staff", "ghost")}${choice("他の決済を使う", "cancel", "primary")}</div>`;
      return `<div class="point-screen emoney-screen emoney-short">
        ${msg("電子マネーの残高が足りません", `不足額 <b>${yen(short)}</b>${called ? "<br>スタッフが向かっています" : ""}`)}
        ${ro ? "" : buttons}
      </div>`;
    }
    const buttons = `<div class="point-choices pair">${choice("不足額を現金で払う", "cash", "primary")}${choice("電子マネーをチャージする", "charge", "primary")}</div>`;
    return `<div class="point-screen emoney-screen emoney-short">
        ${msg("電子マネーの残高が足りません", `不足額 <b>${yen(short)}</b>`)}
        ${ro ? "" : buttons}
      </div>${ro ? "" : `<div class="back-foot">${choice("他の決済を使う", "cancel", "md ghost back-btn wide")}</div>`}`;
  }
  const e = r.emoney!;
  if (e.kind === "menu") {
    const go = (label: string, kind: EmoneyKind) => btn(label, { type: "start_emoney", register: reg, side, kind }, find(actions, "emoney"));
    return `<div class="point-screen emoney-screen">
        ${msg("電子マネー", "選択してください")}
        ${ro ? "" : `<div class="point-choices">${go("チャージ", "charge")}${go("残高確認", "inquiry")}</div>`}
      </div>${close("バック")}`;
  }
  if (e.kind === "inquiry")
    return e.balance === null
      ? `<div class="point-screen emoney-screen"><div class="big">電子マネーを${device("決済端末")}にかざしてください</div></div>${close("バック")}`
      : `<div class="point-screen emoney-screen">${msg(`電子マネーの残高<span class="emoney-balance">${yen(e.balance)}</span>`)}</div>${close("閉じる")}`;
  return `<div class="point-screen emoney-screen">
      ${msg("チャージする紙幣を入れてください", e.inserted ? `入れおわったら、電子マネーを${device("決済端末")}にかざしてください` : `${device("入金ボックス")}に入れます<br>1,000円札から使えます（残高は 20,000円まで）`)}
    </div>${close("バック")}`;
}

/** 一部を払ったあとの残り。現金が選ばれている（電子マネーの残高不足で「不足額を現金で払う」を選んだときなど）か、
 *  残りが現金でしか払えないときは「現金で」、まだ選べるときは支払方法を選んでもらう。レジカウンター側で選んだ支払方法と売り場側の案内を揃える */
function prepaidNote(r: RegisterView, due: number, method: PaymentMethod | null): string {
  const rest = r.cashless_due && method !== "cash" ? "のお支払い方法をお選びください" : "を現金でお支払いいただきます";
  // ポイントは「ポイントで 80P」と、ポイント数で出す（1ポイント＝1円）
  const [by, amount] = r.prepaid_method === "ポイント利用" ? ["ポイント", pt(r.prepaid)] : [esc(r.prepaid_method ?? ""), yen(r.prepaid)];
  return `<p>${by}で ${amount} お支払い済み<br>残り <b>${yen(due)}</b> ${rest}</p>`;
}

function cashBackNote(side: Side, amount: number): string {
  return side === "counter" ? `<p>現金 <b>${yen(amount)}</b> を出金ボックスからお返しください</p>` : `<p>現金 <b>${yen(amount)}</b> をお返しします</p>`;
}

/** ポイントの使い方：使える分を全部・お支払いの端数（100円未満）・ポイント数を指定。
 *  head が null の側（スタッフ操作モードの売り場側）は操作せず、案内だけを出す */
function pointsUse(r: RegisterView, side: Side, st: Gate, head: string | null): string {
  const p = r.points;
  const reg = r.id;
  if (head === null) return `<div class="point-screen pair-note">${msg("ポイントのご利用方法をお申しつけください")}</div>`;
  const use = (how: "all" | "fraction"): Command => ({ type: "use_points", register: reg, side, how });
  const amount = padValue.get(padValueKey(reg, "ppt")) ?? "";
  // 端数がない、またはご利用可能なポイントが端数に満たないときは「端数〇円をポイントで払う」を出さない。
  // ご利用可能なポイントが 1P だけなら、指定しても「保有ポイントをすべて使う」と同じなので指定欄を出さない
  const fraction = p.fraction > 0 && p.fraction <= p.usable ? btn(`端数${yen(p.fraction)}をポイントで払う`, use("fraction"), st, "primary") : "";
  const specify =
    p.usable > 1
      ? `<div class="parcel-fields points-amount"><label>ポイント数を指定${padField(reg, side, "ppt", amount, "", "使うポイント数", undefined, "", st)}<span>P</span></label></div>`
      : "";
  return `<div class="point-screen points-use">
      ${msg(head)}
      <div class="point-choices pair">${btn("保有ポイントをすべて使う", use("all"), st, "primary")}${fraction}</div>
      ${specify}
    </div>`;
}

function cashOnlyNote(r: RegisterView): string {
  if (!r.cash_only || r.prepaid) return "";
  return r.cashless_due
    ? `<p>うち <b>${yen(r.cash_only)}</b> は現金のみ取り扱いいたします</p>`
    : `<p>${CASH_ONLY_NOTE}</p>`;
}

const pad = (n: number) => String(n).padStart(2, "0");

const WEEKDAY = ["日", "月", "火", "水", "木", "金", "土"];

export function dateText(d: Date): string {
  return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日 ${WEEKDAY[d.getDay()]}曜日`;
}

export function timeText(d: Date): string {
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** ヘッダー右の日時。年月日・曜日は別の span にし、モバイルモードでは CSS で隠して時刻だけにする（表示エリアの制約による便宜的措置） */
/** 呼び鈴の絵（色は CSS の currentColor：押せるときは青、押せないときはグレー） */
const BELL_SVG = `<svg class="bell-svg" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path fill="currentColor" d="M12 2.5a1.5 1.5 0 0 0-1.5 1.5v.6A6.5 6.5 0 0 0 5.5 11v4.2L3.8 17.4a.9.9 0 0 0 .7 1.5h15a.9.9 0 0 0 .7-1.5l-1.7-2.2V11a6.5 6.5 0 0 0-5-6.4V4A1.5 1.5 0 0 0 12 2.5Zm-2.6 17.6a2.6 2.6 0 0 0 5.2 0Z"/></svg>`;

/** 呼び鈴。レジカウンター側は応援を呼ぶ（SOS）、売り場側はスタッフを呼ぶ。スタッフ操作モードの売り場側には出さない */
function bellBtn(r: RegisterView, side: Side): string {
  const call = find(r.floor.actions, "call_staff");
  const sos = side === "counter";
  const tip = sos ? "仲間のスタッフを呼ぶ（押している間鳴ります）" : "スタッフを呼ぶ（押している間鳴ります）";
  const cmd = sos ? { type: "call_staff", register: r.id, topic: "sos" } : { type: "call_staff", register: r.id };
  // 呼び鈴が不通ならグレーアウト。セルフ操作モードの売り場側だけは押せるままにし、押すと店員へ直接声をかける案内を出す
  const dead = r.bell_dead && (sos || r.mode === "staff_operated");
  const ok = call.allowed && !dead;
  const title = dead ? "呼び出し端末が動作していません" : call.allowed ? tip : (call.reason ?? "");
  // 呼び出し中も青のまま：鳴らし続け・繰り返しでエマージェンシーモードに入るので、押す意味がある
  const bell =
    !sos && r.mode === "staff_operated"
      ? ""
      : `<button type="button" class="bell-btn" data-hold="${esc(JSON.stringify(cmd))}" aria-label="${tip}" title="${esc(title)}"${ok ? "" : " disabled"}>${BELL_SVG}</button>`;
  return bell;
}

/** スタッフ操作モードのレジカウンター側の操作（user 2026-11-20：スワイプをやめ、とりあえずボタンを置く）。
 *  ヘッダー中央＝店舗メニュー（開けるとき＝取引がないときだけ。取引中はヘッダー中央に呼び鈴が来る。閉じるのはメニューのバック）。
 *  待ち受けの左下＝保留した取引に戻る（割り込む前だけ）、右下＝無操作の残り時間。
 *  登録画面の明細の左下＝保留（保留できない取引で押すと理由を出す） */
const staffBtn = (label: string, cmd: Command) => `<button type="button" class="staff-btn neg" data-cmd="${esc(JSON.stringify(cmd))}">${label}</button>`;
const staffCounter = (r: RegisterView, side: Side): boolean => side === "counter" && r.mode === "staff_operated" && !r.paused && !r.emergency && !r.menu;
function welcomeFoot(r: RegisterView, side: Side): string {
  const back = staffCounter(r, side) && r.held && !inTransaction(r) ? staffBtn("保留に戻る", { type: "resume_held", register: r.id }) : "";
  // 無操作の残り時間は明細と同じく三段目の最上部の中央（user 2026-11-24）
  const idle = side === "counter" ? idleSlot(r) : "";
  return (back ? `<div class="welcome-foot"><span>${back}</span><span></span></div>` : "") + (idle ? `<div class="welcome-idle">${idle}</div>` : "");
}
const holdBtn = (r: RegisterView, side: Side): string =>
  staffCounter(r, side) && !r.held && r.counter.lines.length > 0 ? staffBtn("保留", { type: "hold_transaction", register: r.id }) : "";

/// 仕様 12.2：明細の最下行は左端＝保留・中央＝Page（明細が入りきらないときだけ）。保留はページを送っても出し続ける
function linesFoot(r: RegisterView, side: Side): string {
  const hold = holdBtn(r, side);
  if (!hold) return "";
  return `<div class="lines-foot"><span class="foot-l">${hold}</span><span class="foot-c"></span><span class="foot-r"></span></div>`;
}

/// 仕様 12.2：無操作の残り時間は明細の一番上（スタッフ・内税の行の上）の中央（user 2026-11-23）。
/// 待ち時間をお客様に見せないため売り場側には出さず、同じ高さを空けて両画面の明細の行をそろえる
function idleTop(r: RegisterView, side: Side): string {
  if (r.idle_revert_in === null) return "";
  const idle = side === "counter" ? idleSlot(r) : `<span class="idle-left">&nbsp;</span>`;
  return `<div class="idle-top"${side === "counter" ? "" : ` aria-hidden="true"`}>${idle}</div>`;
}

export function screenHead(r: RegisterView, now: Date, side: Side): string {
  const menu = staffCounter(r, side) && storeMenuUsable(r) ? staffBtn("店舗メニュー", { type: "open_menu", register: r.id, screen: "top" }) : "";
  const bell = menu + bellBtn(r, side);
  const mode = r.emergency ? `<span class="mode-title emergency">非常事態モード</span>` : r.paused ? "" : r.menu ? `<span class="mode-title store-menu">店舗処理モード</span>` : modeTitle(r.mode === "staff_operated");
  // 日時は時刻だけ（user 2026-11-21：シミュレーターはデスクトップ・モバイルとも省略する。実機では年月日・曜日も出すのが望ましい）
  return `<span class="head-l">${mode}</span><span class="head-c">${bell}</span><span class="head-r"><time class="clock" title="${esc(dateText(now))}">${timeText(now)}</time></span>`;
}

/** 無操作で取引を中止する（またはスタッフがログアウトする）までの残り時間の文。「04:58でタイムアウト」「04:58でログアウト」
 *  （user 2026-11-23：「04:58の無操作で取引を中止」は長く、明細の最下行の Page が左に寄った） */
export function idleText(r: RegisterView): string {
  const ms = r.idle_revert_in;
  if (ms === null) return "";
  const left = `${String(Math.floor(ms / 60000)).padStart(2, "0")}:${String(Math.floor((ms % 60000) / 1000)).padStart(2, "0")}`;
  return `${left}で${r.idle_voids ? "タイムアウト" : "ログアウト"}`;
}

/** 残り時間の入れ物。文は毎秒変わるので、画面を描き直さず main.ts が中身だけ書き換える（明細の表を毎秒作り直さない） */
function idleSlot(r: RegisterView): string {
  if (r.idle_revert_in === null) return "";
  const title = r.idle_voids
    ? r.mode === "self_operated"
      ? "5分間操作がないと、取引を中止します"
      : "5分間操作がないと、取引を中止してセルフ操作モードに戻ります"
    : "5分間操作がないと、スタッフをログアウトしてセルフ操作モードに戻ります";
  return `<span class="idle-left" data-idle="${r.id}" title="${title}"></span>`;
}

export const FF_TABS = [
  ["fried", "フライヤー"],
  ["drink", "ドリンク"],
  ["cold", "コールド"],
  ["bun", "中華まん"],
  ["oden", "おでん"],
] as const;
export const FF_PER_PAGE = 4;
/** 作り置きのある FF のタブ（FF鮮度管理の対象。ドリンク・コールドは作り置きがない） */
export const FRESH_TABS: readonly string[] = ["fried", "bun", "oden"];
export type FfUi = { tab: string; page: number };

/** スタッフ操作モードの売り場側の最下段（セルフ操作モードの FF・金券・たばこ・その他の段と同じ位置・高さ）に流すサイネージ。
 *  販促の告知と公共性の情報（犯罪防止の啓蒙・週間天気予報）を順番に表示する（シミュレーターの見本）。最下段を両モードで揃え、モード切り替え時の画面の変化を抑える。
 *  現物では広告を画像で流す想定なので、どのモードでも言語切り替えの対象外（data-i18n-skip） */
export const SIGNAGE: readonly (readonly [string, string])[] = [
  // 値引きを約束する広告は出さない（シミュレーターに値引きの仕組みがなく、会計と食い違うため）。販促は告知の枠だけを見本にする
  ["販促キャンペーン告知", "揚げ物・中華まんなど、店舗のキャンペーンをお知らせする枠です"],
  ["犯罪防止啓蒙広告", "公共性の情報を配信する枠です"],
  ["販促キャンペーン告知", "新商品・季節の商品をお知らせする枠です"],
  ["週間天気予報", "公共性の情報を配信する枠です"],
];
export const SIGNAGE_MS = 8000;

/** セルフ操作モードの最下段の添え書き（user 2026-11-20）。売り場側に開示した FF タブがあるときは、
 *  「〇〇がセルフレジで買えるようになりました」とサイネージと同じ間隔（SIGNAGE_MS）で切り替える。
 *  入りきらない文は main.ts の fitNotes が電光掲示板のように流す（文字は縮めない） */
export function callNote(openLabels: readonly string[], now = Date.now()): string {
  const notes = ["カウンター内の商品はスタッフが対応いたします（一部商品除く）"];
  if (openLabels.length) notes.push(`${openLabels.join("・")}がセルフレジで買えるようになりました`);
  const note = notes[Math.floor(now / SIGNAGE_MS) % notes.length];
  return `<p class="call-note${notes.length > 1 ? " rotating" : ""}"><span>${esc(note)}</span></p>`;
}

export function signage(now = Date.now()): string {
  const [big, small] = SIGNAGE[Math.floor(now / SIGNAGE_MS) % SIGNAGE.length];
  return `<div class="signage" aria-label="お知らせ" data-i18n-skip>${msg(esc(big), esc(small))}</div>`;
}

/** 第一待ち受け画面：レジ前に人がいない間の待ち受け。ヘッダーと待ち受けの帯はそのまま、三段目に稼働モードを特大の文字で示し、最下段はサイネージ。
 *  現物ではレジ画面のカメラがレジ前の人を認識すると解除され（第二待ち受け＝従来の待ち受けへ）、シミュレーターではレジ画面にカーソルが重なると解除される */
export function firstWelcome(r: RegisterView, side: Side): string {
  const staffOp = r.mode === "staff_operated";
  const band = staffOp
    ? welcomeBand(r, side, find(r.counter.actions, "emoney"), side === "floor")
    : welcomeBand(r, side, find(r.floor.actions, "emoney"), false);
  // 英語の添え字を小テキストで添える（user 2026-11-19）。日本語と英語を並べて出すので、休止中と同じく言語切り替えでは訳さない
  const [ja, en] = staffOp ? ["有人レジ", "Staffed Checkout"] : ["セルフレジ", "Self Checkout"];
  return `${band}<div class="first-welcome" data-i18n-skip><b class="mode-big">${ja}</b><small class="mode-sub">${en}</small></div>`;
}

/** 休止中の画面（店舗メニューを開いている間の売り場側と、レジ休止の両画面、user 2026-11-26 で一つに）：第一待ち受けと同じ形で「休止中」を特大の文字で示す。
 *  帯には部品を置かず英語の「Please use another register」、「休止中」の下に添え字「空いているレジをお使いください」。言語切り替えの影響を受けない（data-i18n-skip）。最下段はサイネージ。レジ前に人が立っても解除されず、スタッフが店舗メニューを閉じたときに解除される */
export function pausedScreen(sub = "空いているレジをお使いください"): string {
  return `<div class="reg-top welcome-band paused-band" data-i18n-skip><div class="band-row">${msg("Please use another register")}</div></div><div class="first-welcome" data-i18n-skip><b class="mode-big">休止中</b><small class="mode-sub">${esc(sub)}</small></div>`;
}

/** 待ち受け（第二待ち受け）を表示しているか。第一待ち受けに切り替えてよいのはこのときだけ */
export const isWelcome = (main: string): boolean => main.includes("welcome-band") && !main.includes("paused-band");


/** セルフ操作モードの最下段：お客様の呼び出しに応答があるまで。売り場側は「スタッフを呼び出しています」（添え字なし）、
 *  レジカウンター側は呼び出しからの経過秒数（取り消しボタンは置かない、user 2026-11-14） */
function callingRow(r: RegisterView, side: Side, now: number): string {
  if (side === "floor") return `<div class="call-row calling call-wait">${msg("スタッフを呼び出しています")}</div>`;
  const at = r.counter.calls.filter((c) => r.waiting_calls.includes(c.kind)).map((c) => c.created_at);
  return `<div class="call-row calling call-wait">${msg(at.length ? `${secs(now, Math.min(...at))}経過` : "")}</div>`;
}

export function itemsPanel(r: RegisterView, snap: Snapshot, ui: FfUi, side: Side, now = Date.now(), first = false): string {
  const reg = r.id;
  if (r.paused || (r.menu && side === "floor")) return signage(now);
  // 非常事態モード中の売り場側の最下段：英語で「警戒してください」「通報をお願いします」（ヘッダーと同じ赤で点滅）
  if (r.emergency && side === "floor") return `<div class="call-row calling" data-i18n-skip>${msg("Stay alert", "Please call emergency services")}</div>`;
  if (r.emergency) return emergencyContactsRow();
  // セルフ操作モードで応答のない呼び出しがあるあいだは、種類を問わず（年確・公共料金・宅配便・電子マネー・釣銭忘れなど）
  // 最下段を呼び出し中の案内にする（user 2026-11-14：あらゆる呼び出しで挙動を揃える）。電子マネーの手続き中なども同じ
  // 四段目・五段目のボタン・タブを選んで立てた呼び出し（FF・金券・たばこ）と、作り置きの FF のお渡し前の呼び出しは、応答待ちでも
  // ナビゲーションを残す（お客様は続けて商品を登録できる、user 2026-11-26）。呼び出しの最中はヘッダーの点滅でわかる
  const navWaiting = r.waiting_calls.every((k) => NAV_CALLS.includes(k));
  if (r.mode === "self_operated" && !r.paused && !r.menu && r.waiting_calls.length && !navWaiting) return callingRow(r, side, snap.now);
  // スタッフ操作モードの「取り消す商品をスキャンしてください」の場面では、最下段に FF タブを出す。
  // FF はスキャンできないので、取り消したい FF のボタンを押すと取り消しが成立する（user 2026-11-21）
  const asked = cancelAsk.get(reg);
  const stock = stockEntry(r);
  // FF鮮度管理は作り置きのある FF のタブだけ（ドリンク・コールドは鮮度管理の対象外、四段目も置かない）
  const ffTabs = r.purpose === "ff_make" ? FF_TABS.filter(([k]) => FRESH_TABS.includes(k)) : FF_TABS;
  if (r.mode === "staff_operated" && side === "counter" && asked?.stage === "item" && !r.paused && (!r.menu || stock)) {
    const goods = r.purpose === "ff_make" ? undefined : goodsAt(snap, ui.tab);
    if (goods) return `${goodsTabRow(reg, goods.button, ui.tab)}${goodsPage(reg, snap, goods.button, goods.tab, ui.page, "counter", find(r.counter.actions, "remove_line"), r.counter.lines, true)}`;
    const tab = ffTabs.some(([k]) => k === ui.tab) ? ui.tab : ffTabs[0][0];
    return `${ffTabRow(reg, ffTabs, tab)}${ffPage(reg, side, snap, tab, ui.page, find(r.counter.actions, "remove_line"), r.counter.lines, true)}`;
  }
  // 廃棄登録は販売時と同じ四段目・五段目（FF・金券・たばこ・その他）、FF鮮度管理は FF のタブだけ。FF は在庫の段階にかかわらず押せる
  if (stock && side === "counter" && !r.paused && !cancelAsk.has(reg)) {
    const goods = r.purpose === "ff_make" ? undefined : goodsAt(snap, ui.tab);
    if (goods?.button.key === "tobacco") return `<p class="call-note nav-body">商品のバーコードをスキャンしてください</p>`;
    if (goods) return `${goodsTabRow(reg, goods.button, ui.tab)}${goodsPage(reg, snap, goods.button, goods.tab, ui.page, "counter", find(r.counter.actions, "scan"), r.counter.lines)}`;
    const tab = ffTabs.some(([k]) => k === ui.tab) ? ui.tab : ffTabs[0][0];
    return `${ffTabRow(reg, ffTabs, tab)}${ffPage(reg, side, snap, tab, ui.page, find(r.counter.actions, "register_ff"), r.counter.lines, false, true)}`;
  }
  if (r.paused || r.menu || r.emoney || r.emoney_short !== null || r.emoney_partial !== null || cancelAsk.has(reg)) return "";
  if (first) return signage(now);
  if (r.mode === "self_operated") {
    // 売り場側にもレジカウンター側と同じ四段目・五段目のナビゲーション（user 2026-11-26）。どのボタン・タブもお客様が選べ、単品を登録できる。
    // 設定の「呼出し」で「する」のボタン・タブは、選んだ時点でそのボタンの用件の呼び出しを立てる（たばこと同じ）。レジカウンター側は同じものを表示だけ
    const a = (n: Action) => find(r.floor.actions, n);
    const at = selfNavAt(snap, ui.tab);
    if (!at) return `<div class="self-nav nav-note">${callNote([], now)}</div>`;
    const { button, tab } = at;
    const call = navCall(reg, button.key);
    const gate = a(call.type === "ff_button" ? "ff_button" : "call_staff");
    const callAttr = (t: NavTabView) => (t.call && t !== tab && gate.allowed ? ` data-navcall="${esc(JSON.stringify(call))}"` : "");
    const tabBtn = (t: NavTabView) =>
      `<button type="button" role="tab" class="tab ff-tab ${t === tab ? "on" : ""}" data-fftab="${reg}:${t.key}"${callAttr(t)} aria-selected="${t === tab}">${esc(t.label)}</button>`;
    // 「たばこ」には銘柄のタブを置かず、五段目はすぐ棚番号と個数の入力（user 2026-11-26）
    // 試作（ロッカー、user 2026-12-07）：棚番号の仮登録の代わりに、ロッカーのたばこの枠を選ぶ（呼び出しなし）
    if (button.key === "tobacco") return lockerRow(reg, snap, a("hold_shelf"), (l) => l.age != null);
    const row = `<div class="tabs ff-tabs self-nav" role="tablist" aria-label="${esc(button.label)}">${button.tabs.map(tabBtn).join("")}</div>`;
    if (button.key === "ff") return `${row}${ffPage(reg, side, snap, tab.key, ui.page, a("register_ff"), r.floor.lines)}`;
    // 商品を置いていないタブ（「拡張用」）は、単品の代わりに添え書きを出す
    if (!tab.codes.length) return `${row}${callNote([], now)}`;
    return `${row}${goodsPage(reg, snap, button, tab, ui.page, side, a("scan"), r.floor.lines)}`;
  }
  if (r.mode === "staff_operated" && side === "floor") return signage(now);
  if (r.mode === "staff_operated" && r.counter.phase === "paying") return "";
  if (r.mode === "staff_operated" && (r.counter.returned.length || r.counter.confiscated.length || r.counter.ff_collect.length)) return "";
  if (r.mode === "staff_operated" && r.counter.lines.some((l) => l.parcel || l.pickup)) return "";
  if (r.mode === "staff_operated" && r.pickup_handover && !r.counter.lines.length) return "";
  const goods = goodsAt(snap, ui.tab);
  // スタッフはたばこの商品のバーコードを直接読み取って登録するので、レジカウンター側に棚番号と個数の仮登録は出さない（user 2026-11-26：冗長）。
  // 案内はたばこに限らない一般の文（user 2026-11-26）：この案内のあいだもどのバーコードも受け付け、読んだバーコードのとおりに登録・呼び出しになる
  if (goods?.button.key === "tobacco") return `<p class="call-note nav-body">商品のバーコードをスキャンしてください</p>`;
  if (goods) return `${goodsTabRow(reg, goods.button, ui.tab)}${goodsPage(reg, snap, goods.button, goods.tab, ui.page, "counter", find(r.counter.actions, "scan"), r.counter.lines)}`;
  const tab = FF_TABS.some(([k]) => k === ui.tab) ? ui.tab : FF_TABS[0][0];
  return `${ffTabRow(reg, FF_TABS, tab)}${ffPage(reg, side, snap, tab, ui.page, find(r.counter.actions, "register_ff"), r.counter.lines)}`;
}

/** 四段目・五段目のナビゲーション（user 2026-11-25・26）。ボタン・タブの並びと設定の「呼出し」はコア（snap.floor_nav）が持つ。
 *  四段目＝「FF」「金券」「たばこ」「その他」（セルフの売り場側にあった四つをレジカウンター側にも、user 2026-11-26）、押すと五段目のタブがそのボタンのタブに変わる。
 *  スタッフ操作モードのレジカウンター側はすべて使え、セルフ操作モードの売り場側は「呼出し」を「しない」にしたボタン・タブだけ使え、
 *  ほかを押すとそのボタンの用件の呼び出し（ボタンの名前のとおり）。
 *  その他の最初のタブは売り場で管理するバーコードのない商品（「生花」＝榊・仏花、user 2026-11-28）、残りのタブは「拡張用」で商品を置かない。
 *  「たばこ」はタブを持たない（銘柄のタブは廃止、user 2026-11-26）。タブのないボタンはボタンのキーを一つのタブとして選ぶ */
/// 仕様 8：四段目・五段目のナビゲーション

/** 金券の単品ボタンの表記 [一行目, 添え字]。タブの名前で何の商品かは自明なので「切手」「はがき」の添え字は付けない（user 2026-11-26）。
 *  はがきは通常・インクジェットとも 85 円なので、額面を一行目に、種類を添え字に（「インクジェット」を一行目にすると狭くて読めないほど縮む） */
const GOODS_LABEL: Record<string, readonly [string, string]> = {
  "4900000000189": ["85円", ""],
  "4900000000141": ["110円", ""],
  "4900000000165": ["85円", "通常"],
  "4900000000219": ["85円", "インクジェット"],
  "4900000000172": ["200円", ""],
  "4900000000196": ["300円", "東京都"],
  "4900000000226": ["榊", "200円"],
  "4900000000233": ["仏花", "400円"],
};

/** ボタンのタブ。タブのないボタン（たばこ）は、ボタンそのものを一つのタブとして扱う（タブの段は出さない） */
function navTabs(b: NavButtonView): NavTabView[] {
  return b.tabs.length ? b.tabs : [{ key: b.key, label: b.label, call: b.call, codes: [] }];
}

/** レジカウンター側の五段目のタブの段。タブのないボタンは段を出さない */
function goodsTabRow(reg: number, button: NavButtonView, cur: string): string {
  return button.tabs.length ? ffTabRow(reg, button.tabs.map((t) => [t.key, t.label] as const), cur) : "";
}

/** FF 以外のボタンのタブ（金券・たばこ・その他）なら、そのボタンとタブ */
function goodsAt(snap: Snapshot, key: string): { button: NavButtonView; tab: NavTabView } | null {
  for (const button of snap.floor_nav) {
    if (button.key === "ff") continue;
    const tab = navTabs(button).find((t) => t.key === key);
    if (tab) return { button, tab };
  }
  return null;
}

/** 売り場側（セルフ操作モード）で開いているボタンとタブ。選んだタブが呼び出しなら、そのボタンの最初の呼び出しでないタブ。
 *  ボタンが呼び出しなら、最初の呼び出しでないボタン。そのボタンがなければ null（タブは出さない） */
/** セルフ操作モードで開いているボタン・タブ。選んだタブがあればそれ、なければ呼び出しでないボタンの呼び出しでないタブ（お客様が選ぶ前に
 *  呼び出しにならないものを先に見せる）、それもなければ最初のボタンの最初のタブ */
function selfNavAt(snap: Snapshot, key: string): { button: NavButtonView; tab: NavTabView } | null {
  const chosen = snap.floor_nav.find((b) => navTabs(b).some((t) => t.key === key));
  const button = chosen ?? snap.floor_nav.find((b) => !b.call && navTabs(b).some((t) => !t.call)) ?? snap.floor_nav[0];
  if (!button) return null;
  const tabs = navTabs(button);
  return { button, tab: tabs.find((t) => t.key === key) ?? tabs.find((t) => !t.call) ?? tabs[0] };
}

/** 選んだ時点で立てた呼び出しのうち、応答待ちでもナビゲーションを残すもの */
const NAV_CALLS: readonly string[] = ["fast_food", "voucher", "tobacco"];

/** 呼び出しのボタン・タブ（設定の「呼出し」で「する」）を売り場側で押したときの呼び出し */
function navCall(reg: number, button: string): Command {
  if (button === "ff") return { type: "ff_button", register: reg };
  return { type: "call_staff", register: reg, topic: button === "voucher" ? "voucher" : button === "tobacco" ? "tobacco" : "other" };
}

/** 四段目。スタッフ操作モードのレジカウンター側は四つから一つを選ぶ切り替え（既定は「FF」、もう一度押しても戻らない）。
 *  セルフ操作モードは呼び出しでないボタンが切り替え、呼び出しのボタンは押している間の呼び出し（両画面同じ、レジカウンター側は表示だけ） */
export function navFoot(r: RegisterView, snap: Snapshot, tab: string): string {
  const reg = r.id;
  const self = r.mode === "self_operated";
  const cur = self ? selfNavAt(snap, tab)?.button : (goodsAt(snap, tab)?.button ?? snap.floor_nav.find((b) => b.key === "ff"));
  const one = (b: NavButtonView) => {
    const on = b === cur;
    // セルフでは呼び出しのボタンも切り替えで、選んだ時点でそのボタンの用件の呼び出しを立てる（user 2026-11-26）。
    // 呼び出しでない「たばこ」も、押した時点でたばこの呼び出しを立てる（棚のたばこはスタッフが取ってお渡しする）
    const call = navCall(reg, b.key);
    const gate = find(r.floor.actions, call.type === "ff_button" ? "ff_button" : "call_staff");
    // 試作（ロッカー）：たばこはロッカーから取り出すので、押しても呼び出しを立てない
    const also = self && b.call && !on && gate.allowed ? ` data-navcall="${esc(JSON.stringify(call))}"` : "";
    const tabs = navTabs(b);
    const first = self ? (tabs.find((t) => !t.call) ?? tabs[0]) : tabs[0];
    return `<button type="button" class="${on ? "on" : "ghost"}" data-fftab="${reg}:${on ? tab : first.key}"${also} aria-pressed="${on}">${esc(b.label)}</button>`;
  };
  return `<div class="ff-open-foot goods-foot">${snap.floor_nav.map(one).join("")}</div>`;
}

/** 金券の単品ボタン。FF の単品ボタンと同じ形・同じページ送りで、押すとその商品のバーコードを読んだのと同じ登録（取消しの場面では取り消し） */
function goodsPage(reg: number, snap: Snapshot, _button: NavButtonView, tab: NavTabView, wantPage: number, side: Side, can: Gate, lines: readonly { name: string; qty: number }[], cancel = false): string {
  const items = tab.codes.flatMap((code) => {
    const p = snap.catalog.find((c) => c.code === code);
    const [main, sub] = GOODS_LABEL[code] ?? [p?.name ?? code, ""];
    return p ? [{ p, label: sub ? `${main}\n${sub}` : main }] : [];
  });
  const ordered = (name: string) => lines.reduce((n, l) => n + (l.name === name ? l.qty : 0), 0);
  const pages = Math.max(1, Math.ceil(items.length / FF_PER_PAGE));
  const page = Math.min(wantPage, pages - 1);
  const grid = items
    .slice(page * FF_PER_PAGE, (page + 1) * FF_PER_PAGE)
    .map(({ p, label: l0 }) => {
      let label = l0;
      const slot = side === "floor" && !cancel ? snap.locker.find((l) => l.code === p.code) : undefined;
      const cmd: Command = cancel
        ? { type: "cancel_item", register: reg, side, code: p.code }
        : slot
          ? { type: "locker_select", register: reg, side, slot: slot.no }
          : { type: "scan", register: reg, side, code: p.code };
      if (slot) label = `${label.split("\n")[0]}\nロッカー${slot.no}`;
      return withBadge(btn(label, cmd, can, "ff-item plenty"), ffBadge(ordered(p.name)));
    })
    .join("");
  const arrow = (dir: -1 | 1) =>
    `<button type="button" class="ff-arrow ${dir < 0 ? "prev" : "next"}" data-ffpage="${reg}:${dir}" aria-label="${dir < 0 ? "前のページ" : "次のページ"}">${dir < 0 ? "&lt;" : "&gt;"}</button>`;
  return `<div class="ff-page">${page > 0 ? arrow(-1) : ""}<div class="ff-grid goods-grid" style="--cols: ${Math.max(1, Math.min(FF_PER_PAGE, items.length - page * FF_PER_PAGE))}">${grid}</div>${page < pages - 1 ? arrow(1) : ""}</div>`;
}

/** 試作：売り場側の五段目に並べるロッカーの枠（たばこ）。押すとその枠を選ぶ（年確がなければ扉が開く） */
function lockerRow(reg: number, snap: Snapshot, st: Gate, pick: (l: Snapshot["locker"][number]) => boolean): string {
  const slots = snap.locker.filter(pick);
  const grid = slots
    .map((l) => btn(`${l.name.replace(/^たばこ(?=.)/, "")}\nロッカー${l.no}`, { type: "locker_select", register: reg, side: "floor", slot: l.no }, l.stock ? st : { allowed: false, reason: "売り切れ" }, "ff-item plenty"))
    .join("");
  return `<div class="shelf-row nav-body locker-row"><p class="shelf-guide">ロッカーの番号を選んでください</p><div class="ff-page"><div class="ff-grid goods-grid" style="--cols: ${Math.max(1, slots.length)}">${grid}</div></div></div>`;
}

/** 試作：電子錠のロッカー（店内の自販機）。Bell の端末と同じ並びに置く機器。開いている枠だけ「取り出す」「閉める」を押せる */
export function lockerPanel(s: Snapshot): string {
  const cells = s.locker
    .map((l) => {
      const open = l.open_for != null;
      const state = open ? `レジ${l.open_for}が開けています` : l.asked_by != null ? `レジ${l.asked_by}が年確中` : l.stock ? "" : "売り切れ";
      const ops = open
        ? `<span class="locker-ops"><button type="button" class="sm" data-cmd="${esc(JSON.stringify({ type: "locker_take", slot: l.no }))}"${l.stock ? "" : " disabled"}>取り出す</button><button type="button" class="sm ghost" data-cmd="${esc(JSON.stringify({ type: "locker_close", slot: l.no }))}">閉める</button></span>`
        : "";
      return `<div class="locker-slot ${open ? "open" : ""} ${l.stock ? "" : "off"}"><span class="locker-no">${l.no}</span><span class="locker-name">${esc(l.name)}</span><span class="locker-stock">残り${l.stock}</span>${state ? `<span class="locker-state">${state}</span>` : ""}${ops}</div>`;
    })
    .join("");
  return `<div class="bell-unit locker-unit"><span class="bell-icon">🔐</span><span class="bell-id">ロッカー（試作）</span><div class="locker-grid">${cells}</div></div>`;
}

/** 試作：可搬性端末に出す、身分証のないお客様の承認（スタッフが顔を見て判断する） */
export function lockerApprovals(s: Snapshot): string {
  return s.registers
    .filter((r) => r.locker.remote && r.locker.ask != null)
    .map(
      (r) => `<div class="locker-approve"><span>レジ${r.id} ロッカー${r.locker.ask} ${esc(r.locker.name ?? "")}<br>身分証なし・顔を見て判断</span>
        <span class="locker-ops"><button type="button" class="sm" data-cmd="${esc(JSON.stringify({ type: "locker_approve", register: r.id, ok: true }))}">承認</button><button type="button" class="sm ghost" data-cmd="${esc(JSON.stringify({ type: "locker_approve", register: r.id, ok: false }))}">お断り</button></span></div>`,
    )
    .join("");
}

function ffTabRow(reg: number, tabs: readonly (readonly [string, string])[], cur: string): string {
  const row = tabs
    .map(([k, label]) => `<button type="button" role="tab" class="tab ff-tab ${k === cur ? "on" : ""}" data-fftab="${reg}:${k}" aria-selected="${k === cur}">${label}</button>`)
    .join("");
  return `<div class="tabs ff-tabs" role="tablist" aria-label="FF">${row}</div>`;
}

const withBadge = (button: string, badge: string) => (badge ? button.replace(/<\/button>$/, `${badge}</button>`) : button);

/** 登録数量のバッジ：オーダーの入った FF ボタンの右上に丸数字（user 2026-11-21）。取消しで押す FF を探しやすくする */
const ffBadge = (n: number) => (n > 0 ? `<span class="ff-badge" aria-label="${n}点登録済み">${n}</span>` : "");

/** cancel＝商品取消しの場面：押すと登録せず、その FF を1点取り消す（欠品の品も取り消せる） */
/** stock＝廃棄登録・FF鮮度管理：欠品の品も押して登録する（長押しの予約注文ではない）。押せるのでグレーにしない */
function ffPage(reg: number, side: Side, snap: Snapshot, tab: string, wantPage: number, can: Gate, lines: readonly { name: string; kind: string; qty: number }[] = [], cancel = false, stock = false): string {
  const items = snap.ff_stock.filter((f) => f.tab === tab);
  // 売り場側の明細には商品コードがないので、FF の名前で数える（FF の名前は重ならない）
  const ordered = (name: string) => lines.reduce((n, l) => n + (l.kind === "ff" && l.name === name ? l.qty : 0), 0);
  const pages = Math.max(1, Math.ceil(items.length / FF_PER_PAGE));
  const page = Math.min(wantPage, pages - 1);
  const grid = items
    .slice(page * FF_PER_PAGE, (page + 1) * FF_PER_PAGE)
    .map((f) => {
      const badge = ffBadge(ordered(f.name));
      if (cancel) return withBadge(btn(ffLabel(f.code, f.name), { type: "cancel_item", register: reg, side, code: f.code }, can, `ff-item ${f.level === "out" ? "low" : f.level}`), badge);
      const cmd: Command = { type: "register_ff", register: reg, side, code: f.code, qty: 1 };
      if (stock) return withBadge(btn(ffLabel(f.code, f.name), cmd, can, `ff-item ${f.level === "out" ? "low" : f.level}`), badge);
      if (f.level !== "out" || !can.allowed) return withBadge(btn(ffLabel(f.code, f.name), cmd, can, `ff-item ${f.level}`), badge);
      return `<button type="button" class="ff-item out" aria-disabled="true" data-ffforce="${esc(JSON.stringify({ ...cmd, force: true }))}" title="欠品：長押しで予約注文として登録します">${twoLine(ffLabel(f.code, f.name))}${badge}</button>`;
    })
    .join("");
  // ページ送りは、隠れたページがある側の縁に押せる「<」（前）・「>」（次）（user 2026-11-17）。単品の群とは列を分け、
  // 群の両脇の空きの縁に置く（ボタンの上に重ねない：重ねた «» は押そうとして下のボタンを誤って押した、PR #328）。
  // 隠れたページのない側は何も置かない
  const arrow = (dir: -1 | 1) =>
    `<button type="button" class="ff-arrow ${dir < 0 ? "prev" : "next"}" data-ffpage="${reg}:${dir}" aria-label="${dir < 0 ? "前のページ" : "次のページ"}">${dir < 0 ? "&lt;" : "&gt;"}</button>`;
  return `<div class="ff-page">${page > 0 ? arrow(-1) : ""}<div class="ff-grid">${grid}</div>${page < pages - 1 ? arrow(1) : ""}</div>`;
}

const MENU_LABEL: Record<MenuScreen, string> = {
  top: "メニュー",
  refund: "返品返金",
  emergency: "緊急出金",
  deposit: "取引外入金",
  expense: "経費支出",
  changer: "自動釣銭機（両替）",
  journal: "ジャーナル確認",
  waste: "廃棄登録",
  ff_fresh: "FF鮮度管理",
  exchange_plan: "釣銭管理",
};

const MENU_ITEMS: MenuScreen[] = ["refund", "emergency", "deposit", "expense", "changer", "exchange_plan", "journal", "waste", "ff_fresh"];

export function storeMenuUsable(r: RegisterView): boolean {
  // 保留した取引があるあいだも取引中（user 2026-11-21：保留中にヘッダー中央で店舗メニューと呼び鈴が並んだ）
  return r.mode === "staff_operated" && r.counter.state === "ready" && !r.paused && (r.menu !== null || (!inTransaction(r) && !r.held));
}

/** 取引中（明細・クーポンがある、または電子マネーの手続き中）は店舗メニューを開けない */
function inTransaction(r: RegisterView): boolean {
  return r.counter.lines.length > 0 || r.counter.coupons.length > 0 || r.counter.phase === "paying" || r.emoney !== null;
}

export function storeMenu(r: RegisterView, snap?: Snapshot): string {
  const v = r.counter;
  const reg = r.id;
  const m = r.menu!;
  const go = (screen: MenuScreen | null, extra: { exchange_to?: number } = {}): Command => ({ type: "open_menu", register: reg, screen, ...extra });
  const head = (title: string) => `<b class="big">${esc(title)}</b>`;
  // 見出し・説明・入力欄は一つのまとまりとして中央に、バックは左下に置く（レイアウトの法則）
  const screen = (body: string) => `<div class="menu-screen"><div class="menu-body">${body}</div>${backFootRow(go("top"))}</div>`;
  switch (m.screen) {
    case "top":
      return `<div class="menu-screen"><div class="menu-head"><span></span><b class="big">店舗メニュー</b><span class="muted">担当：スタッフ${esc(v.staff ?? "")}</span></div>
        <div class="menu-list" data-law>${MENU_ITEMS
          .map((k) => btn(MENU_LABEL[k], go(k), undefined, "menu-item"))
          .join("")}</div>
        <div class="menu-list" data-law>
          ${btn("ログアウト", { type: "end_staff_mode", register: reg }, find(v.actions, "end_staff_mode"), "menu-item")}
          ${btn("レジ休止", { type: "pause", register: reg }, find(v.actions, "pause"), "menu-item")}
        </div>
        ${backFootRow(go(null))}</div>`;
    case "journal":
      return screen(`${head(MENU_LABEL[m.screen])}
        <p class="muted">準備中です（今後つくりこみます）</p>`);
    // 廃棄登録・FF鮮度管理は買い物の明細画面を流用する（staffOperatedScreen、user 2026-12-01）
    case "waste":
    case "ff_fresh":
      return "";
    case "refund":
    case "emergency":
    case "expense": {
      const cout = find(v.actions, "cash_out");
      const amt = padValue.get(padValueKey(reg, "mamt")) ?? "";
      const pw = padValue.get(padValueKey(reg, "mpw")) ?? "";
      const ready = cout.allowed && Number(amt) > 0 && pw !== "";
      return screen(`${head(MENU_LABEL[m.screen])}
        <p class="muted">お金を抜く操作です<br>操作のたびに店舗パスワードが要ります<br>お金は下の「出金」ボックスに出ます<br>記録は担当者名つきで残ります</p>
        <div class="menu-form">
          ${padField(reg, "counter", "mamt", amt, "金額（円）", "出金する金額")}
          ${padField(reg, "counter", "mpw", pw, "店舗パスワード", "店舗パスワード")}
          <button class="primary" data-form="cashout" data-reg="${reg}" data-kind="${m.screen}" ${ready ? "" : `disabled title="${esc(cout.allowed ? "金額と店舗パスワードを入れてください" : (cout.reason ?? ""))}"`}>出金</button>
        </div>`);
    }
    case "deposit":
      return screen(`${head(MENU_LABEL.deposit)}
        <p class="muted">入金する金額を下の<b>「入金」ボックス</b>に入れて Enter を押してください</p>
        <p class="muted">記録は担当者名つきで残ります</p>`);
    case "changer": {
      const have = (d: number) => v.drawer.find(([x]) => x === d)?.[1] ?? 0;
      const segs = [1000, 500, 100, 50, 10]
        .map((d) => btn(`${d.toLocaleString()}円`, go("changer", { exchange_to: d }), undefined, `seg small ${m.exchange_to === d ? "on" : ""}`))
        .join("");
      return screen(`${head(MENU_LABEL.changer)}
        <p class="muted">受け取る金種</p>
        <div class="row wrap center">${segs}</div>
        <p class="muted">両替する金額を<b>「入金」ボックス</b>に入れて Enter を押してください<br>同じ額を ${m.exchange_to.toLocaleString()}円 で<b>「出金」ボックス</b>に出します</p>
        <p class="muted">釣銭機の ${m.exchange_to.toLocaleString()}円：残り ${have(m.exchange_to)} 枚　在高 ${yen(v.drawer_total)}</p>`);
    }
    case "exchange_plan":
      return screen(exchangePlanScreen(r, snap));
  }
}

/** 金庫から用意できる金種（core exchange_plan::SAFE_DENOMS）：お札は札、硬貨は棒金 */
const SAFE_DENOMS = [5000, 1000, 500, 100, 50, 10, 5, 1];

const drawerOf = (r: RegisterView, d: number): number => r.counter.drawer.find(([x]) => x === d)?.[1] ?? 0;

/** レシートを出力した旨の案内を出す時間 */
const RECEIPT_NOTE_MS = 10_000;

/** 仕様 13.1：釣銭管理。全レジ×金種の在高の一覧（目安の範囲内は緑、範囲外は赤の文字）、用意できない金種の指定、釣銭調整（両替の手順をレシートに出力） */
function exchangePlanScreen(r: RegisterView, snap?: Snapshot): string {
  const reg = r.id;
  // 釣銭調整を押したら、非常事態モードの解除と同じように、レシートを出力した旨の案内を 10 秒出す
  const last = snap?.exchange_plan;
  if (snap && last && last.register === reg && snap.now - last.at < RECEIPT_NOTE_MS) {
    return msg("釣銭調整の手順をレシートに出力しました", last.plan.visits.length ? undefined : "どのレジの在高も目安の範囲にあります");
  }
  const regs = snap?.registers ?? [r];
  const bands = snap?.cash_bands ?? [];
  const printed = snap?.exchange_plan ?? null;
  const off = printed?.plan.unavailable ?? [];
  const cin = find(r.counter.actions, "cash_in");
  const cell = (x: RegisterView, b: Band): string => {
    const n = drawerOf(x, b.denomination);
    const lv = n < b.low ? "low" : n > b.high ? "high" : "";
    return `<td class="${lv ? "out" : "ok"}">${n}</td>`;
  };
  const table = `<table class="cash-table"><thead><tr><th>金種</th>${regs.map((x) => `<th>レジ${x.id}</th>`).join("")}<th class="muted">目安</th></tr></thead><tbody>${bands
    .map((b) => `<tr><th>${b.denomination.toLocaleString()}円</th>${regs.map((x) => cell(x, b)).join("")}<td class="muted">${b.low}〜${b.high}</td></tr>`)
    .join("")}</tbody></table>`;
  const toggle = (d: number): Command => ({
    type: "print_exchange_plan",
    register: reg,
    unavailable: off.includes(d) ? off.filter((x) => x !== d) : [...off, d],
  });
  const rods = SAFE_DENOMS.map((d) => btn(`${d.toLocaleString()}円`, toggle(d), cin, `seg small ${off.includes(d) ? "on" : ""}`)).join("");
  return `<b class="big">${MENU_LABEL.exchange_plan}</b>
    ${table}
    <p class="muted">金庫に用意できない金種を選ぶと、段取りを出し直します</p>
    <div class="row wrap center rod-row" data-law>${rods}</div>
    <div class="menu-form plan-actions" data-law>${btn("釣銭調整", { type: "print_exchange_plan", register: reg, unavailable: off }, cin, "primary")}</div>`;
}

const yenOf = (d: number): string => `${d.toLocaleString()}円`;

const RC_RULE = "────────────────";

/** 仕様 15.10：レシートの頭（見出し・番号・時刻・レジ） */
function receiptHead(snap: Snapshot, title: string, reg: number, at: number, no?: number): string[] {
  return [title, `${no !== undefined ? `No.${no}　` : ""}${simClock(snap, at)}　レジ${reg}`, RC_RULE];
}

/** 仕様 13.1：釣銭調整のレシート（金庫からの用意 → レジを回る順の入れる・出す → 金庫へ戻す） */
export function exchangeReceiptText(snap: Snapshot, p: PrintedPlan): string {
  const plan = p.plan;
  const peer = (l: PlanLine, dir: "from" | "to"): string =>
    l.rod ? "棒金から" : l.register !== null ? (dir === "from" ? `レジ${l.register}から` : `レジ${l.register}へ`) : dir === "from" ? "金庫から" : "金庫へ";
  const out: string[] = [...receiptHead(snap, "釣銭調整", p.register, p.at, p.no), `担当：スタッフ${p.staff}`];
  let step = 0;
  const head = (t: string): void => {
    out.push("", `${++step}. ${t}`);
  };
  const acts = (label: string, ls: PlanLine[], dir: "from" | "to"): void =>
    ls.forEach((l, i) => out.push(`  ${i === 0 ? label : "　　　"} ${yenOf(l.denomination)}×${l.count}（${peer(l, dir)}）`));
  if (plan.rods.length || plan.bills.length) {
    head("金庫から用意");
    plan.rods.forEach(([d, n]) => out.push(`  ${yenOf(d)} 棒金 ${n}本（${n * 50}枚）`));
    plan.bills.forEach(([d, n]) => out.push(`  ${yenOf(d)} ${n}枚${plan.to_safe.some(([x]) => x === d) ? "（あとで金庫へ戻る）" : ""}`));
  }
  for (const v of plan.visits) {
    head(`レジ${v.register}`);
    acts("入れる", v.put_in, "from");
    acts("出す　", v.take_out, "to");
  }
  if (plan.to_safe.length) {
    head("金庫へ戻す");
    plan.to_safe.forEach(([d, n]) => out.push(`  ${yenOf(d)} ${n}枚`));
  }
  const lent = (d: number): number => plan.bills.find(([x]) => x === d)?.[1] ?? 0;
  const loose = plan.to_safe.filter(([d]) => d < 1000).map(([d, n]): [number, number] => [d, n - lent(d)]).filter(([, n]) => n > 0);
  out.push(RC_RULE);
  out.push(plan.visits.length ? (loose.length ? `端数：${loose.map(([d, n]) => `${yenOf(d)}×${n}`).join("、")}` : "端数：なし") : "どのレジの在高も目安の範囲にあります");
  if (plan.unavailable.length) out.push(`用意できない：${plan.unavailable.map((d) => `${yenOf(d)}${d >= 1000 ? "札" : "棒金"}`).join("、")}`);
  if (plan.unresolved.length) out.push(`目安に戻らない：${plan.unresolved.map(([reg, d]) => `レジ${reg} ${yenOf(d)}`).join("、")}`);
  if (plan.pickup.length) out.push(`一万円札が多い：${plan.pickup.map((reg) => `レジ${reg}`).join("、")}（途中集金で）`);
  return out.join("\n");
}

/** 仕様 15.10：お買い物のレシート */
export function saleReceiptText(snap: Snapshot, reg: number, rc: Receipt): string {
  const out = receiptHead(snap, "領収書", reg, rc.at, rc.no);
  out.push(`お買上点数　${rc.items}点`, `合計　${yen(rc.total)}`, `${rc.method}　${yen(rc.paid)}`);
  if (rc.change_total) out.push(`お釣り　${yen(rc.change_total)}`);
  if (rc.point_balance !== null) {
    if (rc.points_used) out.push(`ポイント利用　${pt(rc.points_used)}`);
    out.push(`ポイント付与　${pt(rc.points)}`, `ポイント残高　${pt(rc.point_balance)}`);
  }
  return out.join("\n");
}

/** 仕様 11.4：非常事態モードの発動で出すレシート（緊急連絡先と店舗住所） */
export function emergencyStartReceiptText(snap: Snapshot, reg: number): string {
  const out = receiptHead(snap, "非常事態モード", reg, snap.now);
  out.push("警察：110　消防救急：119", ...STORE_CONTACTS.map(([who, tel]) => `${who}${tel}`), `店舗住所：${STORE_ADDRESS}`);
  return out.join("\n");
}

/** 仕様 11.4：非常事態モードの解除で出すレシート（発動時刻と解除時刻） */
export function emergencyEndReceiptText(snap: Snapshot, reg: number, log: { started_at: number; ended_at: number }): string {
  const out = receiptHead(snap, "非常事態モード解除", reg, log.ended_at);
  out.push(`発動：${simClock(snap, log.started_at)}`, `解除：${simClock(snap, log.ended_at)}`);
  return out.join("\n");
}

export function selfOperatedScreen(r: RegisterView, side: Side = r.active_side ?? "floor"): string {
  const c: FloorView = r.floor;
  const reg = r.id;
  const a = (n: Action) => find(c.actions, n);
  if (r.bill_handover && !c.lines.length) return confirm(billHandover(reg, side, r.bill_handover, a("hand_over_bills"), r.last_receipt?.change_total ?? 0));
  if (r.parcel_handover && !c.lines.length) return confirm(parcelHandover(reg, side, r.parcel_handover, a("hand_over_bills")));
  if (r.ticket_handover.length && !c.lines.length) return confirm(ticketHandover(reg, side, r.ticket_handover, r.tickets_issued, r.tickets_received, r.tickets_handed, side === "counter" ? find(r.counter.actions, "hand_tickets") : find(r.floor.actions, "receive_tickets")));
  if (r.receipt_stamp && !c.lines.length) return confirm(receiptStampScreen(reg, "floor", r.receipt_stamp, r.last_receipt?.no, a("affix_receipt_stamp"), false));
  if (r.last_receipt && !c.lines.length) return (r.change_left ? changeLeft() : confirm(thanks(r.last_receipt)));

  const lineRows = c.lines.map((l): Row => {
      const tags = [expiredFlag(reg, side, l, a("remove_line").allowed), ffFlag(reg, side, l, a("check_handover"), side === "floor" || !a("check_handover").allowed), stampFlag(reg, side, c.bills.find((b) => b.line_id === l.id), a("affix_stamp"), true), serviceFlag(l), ageFlag(l), limitFlag(l)].filter(Boolean);
      const fixedHere = isBill(l) || l.pickup || l.parcel || (l.kind === "ff" && l.state === "received");
      const n = l.tickets || l.qty;
      const qty =
        c.phase === "registering" && !fixedHere && !(l.expired && side === "floor")
          ? qtyCell(reg, side, { id: l.id, qty: n }, a("remove_line"), { type: "remove_line", register: reg, side, line_id: l.id }, l.kind === "service", l.fresh, lineMax(l, c.lines))
          : `${n}`;
      const coupon = couponFlags(reg, side, c.coupons, l.id, l.qty, a("remove_coupon"), false);
      return [l.touched, `<tr class="${flash(reg, l.id)}${tags.length ? " flagged" : ""}"><td>${esc(lineName(l))} ${[...tags, ...coupon].join(" ")}</td><td class="num">${qty}</td><td class="num">${l.kind === "service" && !l.done && !l.amount ? "—" : amountCell(l.amount, c.coupons, l.id)}</td></tr>`];
    });
  const rows = newestFirst([...couponRows(reg, side, c.coupons, a("remove_coupon")), ...lineRows]);

  const top = regTop(
    c.total - r.prepaid,
    itemCount(c.lines),
    (c.phase === "registering"
      ? btn("お会計", { type: "checkout", register: reg, side }, a("checkout"), "primary")
      : ""),
    r.points,
    cancelAsk.has(reg) ? "" : cancelBtn(r, side, a("void_transaction")),
    "",
    "",
    true,
    cancelLabel(r),
  );

  if (!c.lines.length && !c.coupons.length && !c.point_card) cancelAsk.delete(reg);
  const locker = c.phase === "registering" && !cancelAsk.has(reg) ? lockerScreen(r, side) : "";
  if (locker) return `${top}${confirm(locker)}`;
  if (!c.lines.length && !c.coupons.length && !c.point_card && !c.returned.length && !zeroDone.has(`${reg}:${side}`)) return `${welcomeBand(r, side, a("emoney"), false)}${welcome(r, side, a("emoney"))}`;
  const back = c.phase === "paying" ? backFoot(reg, side, a("back_to_registering")) : "";
  const screen = (body: string) => `${top}${confirm(body + (cancelAsk.has(reg) ? "" : back))}`;
  if (cancelAsk.has(reg)) return screen(cancelScreen(r, side, c));
  const zero = zeroScreen(reg, side, c.lines, a("remove_line"));
  if (zero) return `${top}${confirm(zero)}`;
  const slips = c.bills.length;
  if (c.phase === "paying" && slips) return screen(c.bill_unchecked ? billNote(slips, "払込票の内容を確認いたします") : c.stamp_pending ? billNote(slips, "スタッフが領収証に収入印紙を貼り付けます") : billPayCard(slips, true));
  if (c.phase === "paying" && c.age_wait) return screen(ageWait(c.age_wait));
  if (c.phase === "paying" && r.cash_only) return screen(cashOnlyWait([...new Set(c.lines.filter((l) => l.cash_only).map((l) => l.name))]));
  // セルフ操作モードで「現金」を選ぶと店員呼び出し、売り場側は支払方法の選択から案内画面に切り替わる
  if (c.phase === "paying" && c.method === "cash" && side === "floor") return screen(cashCallWait());
  if (c.lines.some((l) => l.parcel && l.kind === "service" && !l.done)) return screen(parcelWait());
  const cancelling = couponCancelTarget(reg, side, c.coupons);
  if (cancelling) return `${top}${confirm(couponCancelScreen(reg, side, c.lines.find((l) => l.id === cancelling[0].line_id)?.name ?? "", cancelling, a("remove_coupon")))}`;
  if (c.phase === "registering" && a("remove_line").allowed && expiredOpen(reg, side, c.lines))
    return screen(expiredScreen(reg, side, c.lines, side === "counter" ? a("remove_line") : null, side === "counter"));
  const card = firstOf([
    c.coupon_unmatched ? unmatchedCard(reg, side, c.coupons, a("remove_coupon")) : "",
    returnedCard(reg, side, c.returned, true),
  ]);
  if (card) return screen(card);
  if (c.phase === "paying" && c.point_pending) return screen(pointCheck(reg, side, a("confirm_point_card")));
  scanGuide.delete(`${reg}:${side}`);
  if (c.phase === "paying" && c.method === "points" && r.points.balance !== null && !r.prepaid)
    return `${top}${confirm(pointsUse(r, side, a("select_payment"), "ポイントの使い方を選んでください") + (cancelAsk.has(reg) ? "" : backCorner({ type: "select_payment", register: reg, side, method: "points" }, a("select_payment"))))}`;
  if (c.phase === "paying")
    return screen(`<div class="paybox pay-stage">
        <div class="big">お支払い方法を選択してください</div>
        ${methodRow(reg, side, c.method, c.inserted, a("select_payment"), "center", r.unavailable, true)}${r.prepaid && !c.inserted && !c.payment_blocker && (!c.method || c.method === "cash") ? prepaidNote(r, c.due, c.method) : !c.method && !c.inserted && !c.payment_blocker && r.cash_only ? cashOnlyNote(r) : payHint(c.method, c.payment_blocker, c.inserted, c.due, r.cashless_due, false, c.settle_in_ms, true, side === "counter")}
      </div>${cashCorner(reg, side, c.method, a("select_payment"))}`);
  if (ffVerifyOpen(reg, side, c.lines))
    return screen(ffVerifyScreen(reg, side, c.lines, true));
  closeFfVerify(reg, side);
  return `${top}
    <div class="staff-head">${taxNote(c)}</div>
    <table class="lines cols3">${LINE_COLS}<thead><tr><th>品目</th><th>${qtyHead(c.lines)}</th><th class="num">小計</th></tr></thead><tbody>${rows}</tbody></table>`;
}

const BELL_ICON = { fixed: "🔔", handheld: "📱", store_computer: "🖥️" } as const;

/** storeExtra：ストアコンピューターの端末の中に足す部品（設定の歯車＝ストアコンピューターから使う機能、user 2026-11-24） */
export function bellPanel(s: Snapshot, storeExtra = "", handheldExtra = ""): string {
  return s.bells
    .map((m) => {
      // 呼び鈴機能が OFF、または不通の端末は鳴らない＝操作不可の部品と同じグレーアウト
      return `<div class="bell-unit ${m.buzzing ? "buzz" : ""} ${m.bell_on && !m.offline ? "" : "off"}">
        <span class="bell-icon">${BELL_ICON[m.kind]}</span><span class="bell-id">${esc(m.id)}</span>${!m.bell_on ? `<span class="bell-state">呼び鈴OFF</span>` : m.offline ? `<span class="bell-state">不通</span>` : m.buzzing ? `<span class="bell-state">鳴動中</span>` : ""}${m.kind === "store_computer" ? storeExtra : ""}${m.kind === "handheld" ? handheldExtra : ""}
      </div>`;
    })
    .join("");
}

export function bellSettings(s: Snapshot): string {
  const rows = s.bells
    .map((m, i) =>
      m.kind === "fixed"
        ? `<label class="bell-setting"><span>${BELL_ICON[m.kind]} ${esc(m.id)}</span><input type="checkbox" checked disabled aria-label="${esc(m.id)}の呼び鈴機能" /><span class="muted">常に ON</span></label>`
        : `<label class="bell-setting"><span>${BELL_ICON[m.kind]} ${esc(m.id)}</span><input type="checkbox" data-bell-on="${i}"${m.bell_on ? " checked" : ""} aria-label="${esc(m.id)}の呼び鈴機能" /><span>${m.bell_on ? "ON" : "OFF"}</span></label>`,
    )
    .join("");
  const off = s.bells.every((m) => m.offline);
  const test = `<label class="bell-setting"><span>呼び鈴を不通にする</span><input type="checkbox" data-bells-offline${off ? " checked" : ""} aria-label="呼び鈴を不通にする" /><span>${off ? "不通" : "通常"}</span></label>`;
  return `${rows}
    <h3 class="bell-sub">非常事態モードの確認</h3><p class="muted">セルフ操作モードで、スタッフを呼び出したまま1分応答がないと（実機は5分）、両画面に通報をお願いする案内を出します<br>レジカウンター側の「解除」で通常運転に戻ります（ログインは不要）<br>呼び鈴を不通にして、スタッフに届かない状況で試せます</p>${test}`;
}

const AGE_CHOICES = [15, 18, 20];
const LIMIT_CHOICES = [1, 2, 3, 4, 5];

function limitSelect(p: Snapshot["catalog"][number]): string {
  const ns = LIMIT_CHOICES.slice();
  if (p.limit && !ns.includes(p.limit)) ns.push(p.limit);
  ns.sort((x, y) => x - y);
  const opts = [`<option value="" ${p.limit ? "" : "selected"}>制限なし</option>`]
    .concat(ns.map((n) => `<option value="${n}" ${p.limit === n ? "selected" : ""}>${n}点まで</option>`))
    .join("");
  return `<select data-limit="${esc(p.code)}" aria-label="${esc(p.name)}の販売個数の上限">${opts}</select>`;
}

/** 設定のテンキー（user 2026-11-20）：レジ画面と同じテンキーを、数を打つ欄（オーナーの番号・パスワード・税率・登録番号）にだけ付ける。
 *  区分名のような文字の欄・プルダウンには付けない */
export type RulesPadTarget = "oid" | "opw" | "rate" | "newrate" | "inv";
export type RulesPadEntry = { target: RulesPadTarget; id?: string; digits: string; error?: string };
export const RULES_PAD: Record<RulesPadTarget, { title: string; unit: string; max: number; decimals?: number; code?: boolean; prefix?: string; mask?: boolean }> = {
  oid: { title: "オーナーの従業員番号", unit: "", max: 8, code: true },
  opw: { title: "オーナーのパスワード", unit: "", max: 8, code: true, mask: true },
  rate: { title: "税率", unit: "%", max: 5, decimals: 2 },
  newrate: { title: "追加する税区分の税率", unit: "%", max: 5, decimals: 2 },
  inv: { title: "インボイスの登録番号（T＋13桁）", unit: "", max: 13, code: true, prefix: "T" },
};
/** 開いているテンキー（ひとつだけ）と、テンキーで打った値（決定で送らず、画面のボタンで送る欄の分） */
export const rulesPad: { entry: RulesPadEntry | null } = { entry: null };
export const rulesValue = new Map<string, string>();
export const rulesShow = (target: RulesPadTarget, digits: string): string => {
  const d = RULES_PAD[target];
  return d.mask ? "●".repeat(digits.length) : digits && d.prefix ? `${d.prefix}${digits}` : digits;
};

export function rulesPadField(target: RulesPadTarget, value: string, placeholder: string, aria: string, id?: string, cls = ""): string {
  const e = rulesPad.entry;
  const on = e?.target === target && e.id === id;
  const shown = rulesShow(target, value);
  const d = RULES_PAD[target];
  const fit = rulesShow(target, "0".repeat(d.max));
  return `<button type="button" class="pad-field ${cls}${on ? " typing" : ""}" data-fit="${esc(fit)}" data-rpadopen="${target}:${esc(id ?? "")}" aria-label="${esc(aria)}（押すとテンキーで入力）">${
    shown ? esc(shown) : `<span class="placeholder">${esc(placeholder)}</span>`
  }</button>`;
}

export function rulesPadPopup(s: Snapshot): string {
  const e = rulesPad.entry;
  if (!e) return "";
  const d = RULES_PAD[e.target];
  const k = (key: string, label = key, cls = "pad-key") => `<button type="button" class="${cls}" data-rpad="${key}">${label}</button>`;
  // 登録番号は何も打たずに決定すると未登録に戻す。税率は 0% も打てる
  const ok = e.digits !== "" ? !e.digits.endsWith(".") : e.target === "inv";
  const name = e.target === "rate" ? s.tax.classes.find((c) => c.id === e.id)?.name : undefined;
  const title = name ? `${name}の税率` : d.title;
  const note = e.target === "inv" && e.digits === "" ? `<div class="qty-pop-note muted">何も打たずに決定すると未登録に戻します</div>` : "";
  const last = `${PAD_GAP}${k("0")}${d.decimals ? k(".", ".") : PAD_GAP}${k("cancel", "バック", "pad-key pad-fn ghost back-btn")}${k("back", "←", "pad-key pad-fn neg")}<button type="button" class="pad-key pad-fn primary" data-rpad="ok"${ok ? "" : " disabled"}>決定</button>`;
  const shown = rulesShow(e.target, e.digits);
  return `<div class="qty-pop" data-rpad-backdrop="1">
      <div class="qty-pop-box" role="dialog" aria-label="${esc(title)}">
        <div class="qty-pop-name">${esc(title)}</div>
        <div class="qty-pop-value">${shown ? `${esc(shown)}${d.unit ? `<small> ${d.unit}</small>` : ""}` : `<span class="muted">${d.unit || "　"}</span>`}</div>
        ${note}${e.error ? `<div class="pad-error" role="alert">${esc(e.error)}</div>` : ""}
        <div class="qty-pop-keys">${["7", "8", "9", "4", "5", "6", "1", "2", "3"].map((x) => k(x)).join("")}${last}</div>
      </div>
    </div>`;
}

/** オーナー認証：従業員番号とパスワードをテンキーで打ち、「認証」で送る（欄が二つなので、テンキーの決定は欄を埋めるだけ） */
export function ownerAuthForm(): string {
  return `<p class="muted">設定を変えられるのはオーナーだけです<br>オーナーの従業員番号とパスワードを入れてください<br>閉じると認証は解除されます</p>
    <div class="field-row">
      <span class="field-label">従業員番号${rulesPadField("oid", rulesValue.get("oid") ?? "000", "例 000", "オーナーの従業員番号")}</span>
      <span class="field-label">パスワード${rulesPadField("opw", rulesValue.get("opw") ?? "", "", "オーナーのパスワード")}</span>
      <button type="button" data-owner-submit>認証</button>
    </div>`;
}

export type RulesTab = "age" | "limit" | "tax" | "floor" | "bell";

const RULES_TABS: { id: RulesTab; label: string; note: string }[] = [
  {
    id: "tax",
    label: "税率",
    note: "税率は税区分ごとに持ちます<br>法改正で税率が変わったら区分の税率を変え、新しい税率ができたら区分を追加してください<br>価格は税込で、1回のお会計で税率ごとに合計してから1回だけ端数処理します<br>変更はこれから登録する商品から適用されます",
  },
  {
    id: "age",
    label: "年齢制限",
    note: "年確は会計ボタンを押した時点で、カゴの中で最も厳しい年齢で1回だけ行います<br>酒・たばこは法令どおり20歳以上で固定され、変更できません",
  },
  { id: "limit", label: "個数制限", note: "1回のお会計で売れる販売個数の上限です<br>超える分はスキャンしても登録されません" },
  {
    id: "floor",
    label: "呼出し",
    note: "セルフ操作モードの売り場側で、選んだ時点でスタッフを呼び出すボタン・タブを決めます（既定はドリンクとたばこだけ「しない」、ほかは呼び出し）<br>呼び出しの設定にかかわらず、お客様はどのタブの商品も登録できます<br>コーヒーなど作り置きのない FF はお客様がご自分でお取りになり、揚げ物など作り置きの FF はスタッフがお渡しします",
  },
  // Bell の鳴動は独立した「Bell の設定」から設定のタブに移した（user 2026-11-24）
  {
    id: "bell",
    label: "Bellの鳴動",
    note: "可搬性端末とストアコンピューターは、呼び鈴機能を OFF にできます<br>OFF の端末は鳴らず、不通かどうかの判定にも含めません<br>据え付け端末は常に ON です",
  },
];


function floorCallRows(s: Snapshot): string {
  const sel = (key: string, label: string, call: boolean) =>
    `<select data-floor-call="${key}" aria-label="${esc(label)}を押すと呼び出すか"><option value="1" ${call ? "selected" : ""}>する</option><option value="0" ${call ? "" : "selected"}>しない</option></select>`;
  return s.floor_nav
    .map(
      (b) =>
        `<tr class="nav-button-row"><td><b>${esc(b.label)}</b></td><td></td><td>${sel(b.key, b.label, b.call)}</td></tr>` +
        b.tabs.map((t) => `<tr><td></td><td>${esc(t.label)}</td><td>${sel(t.key, `${b.label}の${t.label}`, t.call)}</td></tr>`).join(""),
    )
    .join("");
}

function shelfRows(s: Snapshot, cols: number, row: (p: Snapshot["catalog"][number]) => string): string {
  return SHELVES.map((g) => {
    const items = s.catalog.filter(g.match).sort((a, b) => itemRank(a.code) - itemRank(b.code));
    if (!items.length) return "";
    return `<tr class="grp"><th colspan="${cols}">${esc(g.label)}</th></tr>${items.map(row).join("")}`;
  }).join("");
}

function ageRows(s: Snapshot): string {
  return shelfRows(s, 4, (p) => {
    if (p.legal_age)
      return `<tr><td>${esc(p.name)}</td><td><span class="tag">法令 ${p.legal_age}歳</span></td>
          <td><span class="muted">変更できません</span></td>
          <td class="num"><b>${p.legal_age}歳以上</b></td></tr>`;
    const ages = AGE_CHOICES.slice();
    if (p.store_age && !ages.includes(p.store_age)) ages.push(p.store_age);
    ages.sort((x, y) => x - y);
    const opts = [`<option value="" ${p.store_age ? "" : "selected"}>なし</option>`]
      .concat(ages.map((a) => `<option value="${a}" ${p.store_age === a ? "selected" : ""}>${a}歳以上</option>`))
      .join("");
    return `<tr><td>${esc(p.name)}</td>
          <td><span class="muted">—</span></td>
          <td><select data-age="${esc(p.code)}" aria-label="${esc(p.name)}の店舗ルール">${opts}</select></td>
          <td class="num">${p.age ? `<b>${p.age}歳以上</b>` : `<span class="muted">年確なし</span>`}</td></tr>`;
  });
}

const TAX_KINDS: { id: TaxKind; label: string }[] = [
  { id: "standard", label: "標準税率" },
  { id: "reduced", label: "軽減税率" },
  { id: "zero", label: "ゼロ税率" },
  { id: "exempt", label: "非課税・不課税" },
];
const ROUNDINGS: { id: Rounding; label: string }[] = [
  { id: "floor", label: "切り捨て" },
  { id: "half_up", label: "四捨五入" },
  { id: "ceil", label: "切り上げ" },
];
const fixedZero = (k: TaxKind) => k === "zero" || k === "exempt";

function taxPanel(s: Snapshot): string {
  const t = s.tax;
  const classes = t.classes
    .map(
      (c) => `<tr><td>${esc(c.name)}</td><td>${esc(c.kind_label)}</td>
        <td class="num">${
          fixedZero(c.kind)
            ? `<span class="muted">0%（固定）</span>`
            : `<span class="field-label">${rulesPadField("rate", String(c.rate_bp / 100), "", `${c.name}の税率（%）`, c.id)}%</span>`
        }</td></tr>`,
    )
    .join("");
  const classOpts = (cur: string) => t.classes.map((c) => `<option value="${esc(c.id)}" ${c.id === cur ? "selected" : ""}>${esc(c.name)}（${esc(c.rate)}）</option>`).join("");
  const products = shelfRows(
    s,
    2,
    (p) => `<tr><td>${esc(p.name)}</td><td><select data-tax-class="${esc(p.code)}" aria-label="${esc(p.name)}の税区分">${classOpts(p.tax_class)}</select></td></tr>`,
  );
  return `<h4>税区分</h4>
    <table class="lines rules"><thead><tr><th>区分</th><th>種類</th><th class="num">税率</th></tr></thead><tbody>${classes}</tbody></table>
    <div class="field-row tax-add">
      <label class="field-label">区分名<input data-key="new-tax-name" data-new-tax="name" data-fit="〇〇〇〇〇〇" placeholder="例 新税率" aria-label="追加する税区分の名前" /></label>
      <select data-key="new-tax-kind" data-new-tax="kind" aria-label="追加する税区分の種類">${TAX_KINDS.map((k) => `<option value="${k.id}">${k.label}</option>`).join("")}</select>
      <span class="field-label">税率${rulesPadField("newrate", rulesValue.get("newrate") ?? "", "例 10", "追加する税区分の税率（%）")}%</span>
      <button class="small" data-add-tax>区分を追加</button>
    </div>
    <h4>インボイス</h4>
    <div class="field-row">
      <span class="field-label">登録番号${rulesPadField("inv", rulesValue.get("inv") ?? t.invoice_no.replace(/^T/, ""), "例 T1234567890123", "適格請求書発行事業者の登録番号（T＋13桁）")}</span>
      <label>端数処理 <select data-key="invoice-rounding" data-invoice="rounding" aria-label="消費税の端数処理">${ROUNDINGS.map((r) => `<option value="${r.id}" ${r.id === t.rounding ? "selected" : ""}>${r.label}</option>`).join("")}</select></label>
      <button class="small" data-save-invoice>保存</button>
    </div>
    <h4>商品ごとの税区分</h4>
    <table class="lines rules"><thead><tr><th>商品</th><th>税区分</th></tr></thead><tbody>${products}</tbody></table>`;
}

export function ownerPanel(s: Snapshot, tab: RulesTab): string {
  const cur = RULES_TABS.find((x) => x.id === tab) ?? RULES_TABS[0];
  const body =
    cur.id === "age"
      ? `<table class="lines rules"><thead><tr><th>商品</th><th>法令</th><th>店舗の年確</th><th class="num">会計時の年確</th></tr></thead><tbody>${ageRows(s)}</tbody></table>`
      : cur.id === "limit"
        ? `<table class="lines rules"><thead><tr><th>商品</th><th>販売個数</th></tr></thead><tbody>${shelfRows(s, 2, (p) => `<tr><td>${esc(p.name)}</td><td>${limitSelect(p)}</td></tr>`)}</tbody></table>`
        : cur.id === "floor"
          ? `<table class="lines rules"><thead><tr><th>四段目のボタン</th><th>五段目のタブ</th><th>呼出し</th></tr></thead><tbody>${floorCallRows(s)}</tbody></table>`
          : cur.id === "bell"
            ? `<div class="bell-settings">${bellSettings(s)}</div>`
            : taxPanel(s);
  const hist = s.age_rules.history.length
    ? s.age_rules.history.map((h) => `<li>${esc(h.by)}：${esc(h.change)}</li>`).join("")
    : `<li class="muted">変更はまだありません</li>`;
  const tabs = RULES_TABS.map(
    (x) => `<button type="button" role="tab" class="tab ${x.id === cur.id ? "on" : ""}" data-rules-tab="${x.id}" aria-selected="${x.id === cur.id}">${x.label}</button>`,
  ).join("");
  return `<div class="tabs rules-tabs" role="tablist" aria-label="設定する項目">${tabs}</div>
    <p class="muted">${cur.note}</p>
    ${body}
    <h4>変更履歴</h4><ul>${hist}</ul>`;
}

type Shelf = { label: string; match: (p: Snapshot["catalog"][number]) => boolean };

const byCodes = (...codes: string[]) => (p: { code: string }) => codes.includes(p.code);
const SHELVES: Shelf[] = [
  { label: "日配食品", match: byCodes("4900000000028", "4900000000011", "4900000000080") },
  { label: "加工食品", match: byCodes("4900000000035", "4900000000103", "4900000000073") },
  { label: "非食品", match: byCodes("4910000000014", "4910000000038", "4900000000127", "4900000000158", "4900000000134", "4910000000076", "4910000000069", "4910000000090", "4900000000226", "4900000000233") },
  // バーコードのない金券（user 2026-11-28）。並びは四段目の金券のタブと同じ 切手・印紙・はがき・ゴミ処理券
  { label: "金券", match: (p) => p.category === "stamp" },
  { label: "サービス", match: (p) => p.category === "service" },
  { label: "オプション", match: (p) => p.category === "bag" },
];

const PARCEL_CODES = ["2100000000014", "2100000000045", "2100000000081"];

const PICKUP_CODE = "2100000000038";

const BILL_CODES = ["2100000000021", "2100000000043"];
const TAX_CODES = ["2100000000067"];
const TICKET_CODES = ["2100000000074"];

/** Item の商品ボタンのホバー：その商品が何のデモンストレーションのために置いてあるか。
 *  登録のしかたは Item の見出しのホバーにまとめてあるので、ここには書かない */
const PURPOSE: Record<string, string> = {
  "4900000000028": "割引券（50円引き）の対象商品、クーポンの読み取りと値引きを試す",
  "4900000000011": "軽減税率8%の日配食品、基本の登録と、＋で数量を増やせないことを確かめる",
  "4900000000035": "引換券（1個無料）の対象商品、クーポンの読み取りと引き換えを試す",
  "4900000000103": "法令による年齢確認（20歳）、標準税率10%なので、食品と一緒に買うと税率ごとの内税表示も確かめられる",
  "4900000000080": "販売期限が切れた日配食品、期限切れの商品を登録したときの警告と取り替えを試す",
  "4900000000073": "規則のない軽減税率8%の加工食品、数量の変更や設定の個数制限を試す",
  "4910000000014": "店頭で買う新聞は軽減税率の対象外（標準税率10%）、税区分の違いを確かめる",
  "4910000000038": "標準税率10%の非食品、設定で店舗独自の年齢確認を付けるなどの設定を試す",
  "4900000000127": "法令による年齢確認（20歳）、スタッフがログインしているレジでのみ扱える",
  "4900000000158": "コンビニでは高額な品、まとめ買いで税抜5万円を超え、レシートの収入印紙の確認を再現する",
  "4910000000076": "年齢確認（18歳）、20歳の年齢確認を済ませたあとに登録すると、18歳の確認をやり直すことを確かめる",
  "4910000000069": "コンビニでは高額な品、たばこカートンと合わせて、またはセルフ操作モードでも25個で税抜5万円になり、収入印紙の確認を再現する",
  "4910000000090": "トレーディングカード、コンビニの販売制限商品の代表格（金券の扱い）、スタッフがログインしているレジでのみ扱え、1回のお会計3パックまで、4パック目はスキャンしても登録されず、＋も消えることを確かめる",
  "4900000000134": "法令ではなく店舗の判断で年齢確認（20歳）を行う例",
  "4900000000141": "現金でしか買えない商品、スタッフがログインしているレジでのみ扱える",
  "4900000000189": "レジカウンター内で管理するバーコードのない金券、四段目の金券のタブと同じ登録、現金のみ",
  "4900000000172": "レジカウンター内で管理するバーコードのない金券、需要の少ない額面は扱わないので200円だけ、現金のみ",
  "4900000000165": "レジカウンター内で管理するバーコードのない金券、四段目の金券のタブと同じ登録、現金のみ",
  "4900000000219": "通常はがきと同じ85円の別の種類、四段目の金券のタブと同じ登録、現金のみ",
  "4900000000196": "自治体の金券（東京都）、四段目の金券のタブと同じ登録、現金のみ",
  "4900000000226": "売り場で管理するバーコードのない商品、セルフ操作モードでもお客様が四段目の「その他」から呼び出しなしで登録できる",
  "4900000000233": "売り場で管理するバーコードのない商品、セルフ操作モードでもお客様が四段目の「その他」から呼び出しなしで登録できる",
  "2000000000015": "有料のレジ袋、待ち受けの「レジ袋」案内と対になる登録",
  "2000000000039": "お弁当などに添える付属品、オプションの登録を試す",
  "2100000000014": "宅配便の受付（サイズ・お届け先の郵便番号・送料）、ほかの商品と一緒にお会計できない",
  "2100000000045": "送料をお届け先が払う宅配便の受付、代金0円で受け付けだけを行う",
  "2100000000081": "同じお届け先に複数の荷物を送る受付、2個目からは届け先を引き継ぎ、サイズを決めるだけで送料が決まる",
  "2100000000038": "荷物の受け取り、受取番号の表示、保管場所の荷物の照合、サインからお渡しまで",
  "2100000000021": "5万円以上の払込票、現金のみで、収入印紙の貼り付け確認が済むまでお会計に進めない",
  "2100000000043": "公共料金の受付、スタッフが払込先と金額を確かめ、現金で受け取る",
  "2100000000067": "電気料金と同じ5万円でも、税金の領収証には収入印紙が要らないことを確かめる",
  "2100000000074": "申込券でチケットを買う、現金のみで一件ずつ会計、支払い後に発券し、スタッフのお渡し枚数とお客様の受け取り枚数をそれぞれ発券枚数と照合する",
};

function item(code: string, name: string, sub: string, cls = "", hint = PURPOSE[code] ?? ""): string {
  if (cls.split(" ").includes("off"))
    return `<button type="button" class="item ${cls}" aria-disabled="true" title="${esc(hint)}" aria-label="${esc(name)}（${esc(hint)}）">
    <span class="item-name">${esc(name)}</span>${sub ? `<span class="item-sub">${sub}</span>` : ""}</button>`;
  const tip = hint ? ` data-hint="${esc(hint)}"` : "";
  return `<button type="button" class="item ${cls}" data-code="${esc(code)}"${tip} aria-label="${esc(name)}${hint ? `、${esc(hint)}` : ""}">
    <span class="item-name">${esc(name)}</span>${sub ? `<span class="item-sub">${sub}</span>` : ""}</button>`;
}

/** Item の金券の表記 [名前, 添え字]。並びは四段目の金券のタブと同じ（切手・印紙・はがき・ゴミ処理券、user 2026-11-28）。
 *  はがきは同じ 85 円なので額面を名前に、種類を添え字に（「インクジェット 85円」はボタンに入らない） */
const ITEM_LABEL: Record<string, readonly [string, string]> = {
  "4900000000189": ["切手", "85円"],
  "4900000000141": ["切手", "110円"],
  "4900000000172": ["印紙", "200円"],
  "4900000000165": ["はがき 85円", "通常"],
  "4900000000219": ["はがき 85円", "インクジェット"],
  "4900000000196": ["ゴミ処理券", "東京都 300円"],
};
const ITEM_ORDER = Object.keys(ITEM_LABEL);
const itemRank = (code: string) => {
  const i = ITEM_ORDER.indexOf(code);
  return i < 0 ? -1 : i;
};

/** スタッフがログインしているレジ（スタッフ操作モード）でだけ扱えるカテゴリ（たばこ・切手・金券）。
 *  どのレジにもスタッフがいないあいだは選ぶ画面の Item でグレーアウトする */
const STAFF_ONLY_SHELF = ["tobacco", "stamp", "voucher"];
const STAFF_ONLY_OFF = "スタッフがログインしているレジでのみ扱えます";

export function shelfPanel(s: Snapshot, extra = ""): string {
  const staffOperated = s.registers.some((r) => r.mode === "staff_operated");
  const asked = s.registers.some((r) => r.tobacco_asked);
  return SHELVES.map((g) => {
    const items = s.catalog.filter(g.match).sort((a, b) => itemRank(a.code) - itemRank(b.code));
    if (!items.length) return "";
    return `<div class="shelf"><h3>${esc(g.label)}</h3><div class="items uniform">${items
      .map((p) =>
        BILL_CODES.includes(p.code)
          ? item(p.code, "公共料金", `${esc(p.name.replace(/料金$/, ""))} ${yen(p.price)}`)
          : TAX_CODES.includes(p.code)
            ? item(p.code, "税金", `${esc(p.name)} ${yen(p.price)}`)
          : TICKET_CODES.includes(p.code)
            ? item(p.code, p.name, `${p.tickets}枚 ${yen(p.price)}`)
          :
            PARCEL_CODES.includes(p.code)
            ? item(p.code, p.name.split(" ")[0], esc(p.name.split(" ")[1] ?? ""))
            : STAFF_ONLY_SHELF.includes(p.category) && !staffOperated
              ? item(p.code, ITEM_LABEL[p.code]?.[0] ?? p.name, ITEM_LABEL[p.code] ? ITEM_LABEL[p.code][1] : `${yen(p.price)}${p.age ? ` ・<b>年確${p.age}</b>` : ""}${p.limit ? ` ・<b>限定${p.limit}</b>` : ""}`, "off", p.code === "4910000000090" ? `トレーディングカード、${STAFF_ONLY_OFF}` : STAFF_ONLY_OFF)
              : item(
                p.code,
                ITEM_LABEL[p.code]?.[0] ?? p.name,
                ITEM_LABEL[p.code] ? ITEM_LABEL[p.code][1] : `${p.code === PICKUP_CODE ? "受取用バーコード" : p.price ? yen(p.price) : "金額は受付時"}${p.age ? ` ・<b>年確${p.age}</b>` : ""}${p.limit ? ` ・<b>限定${p.limit}</b>` : ""}${datesSub(p)}`,
                p.category === "tobacco" && asked ? "call-blink" : "",
              ),
      )
      .join("")}</div></div>`;
  }).join("") + extra + slipShelf(s);
}

/** 日配食品・加工食品の販売期限（販売期限切れは警告色）。ボタンの大きさは変えず、名前・値段の下に三行目として足す。
 *  賞味期限はボタンには載せず、期限切れの取り替え画面で販売期限と並べる */
function datesSub(p: { fresh: boolean; dates: Dates | null }): string {
  if (!p.dates) return "";
  const sell = `販売 ${expiryLabel(p.dates.sell_by_min, p.fresh)}`;
  return `</span><span class="item-sub item-date">${p.dates.sell_by_min < 0 ? `<b>${sell}</b>` : sell}`;
}

function slipShelf(s: Snapshot): string {
  const slips = s.registers.flatMap((r) =>
    r.counter.lines
      .filter((l) => l.parcel?.slip && l.kind === "service" && l.done)
      .map((l) => item(`PS${l.parcel!.slip.replace(/-/g, "")}`, `伝票 レジ${r.id}`, esc(l.parcel!.slip), "", "レジカウンター側に読むと、この荷物の受付を取り消します")),
  );
  return slips.length ? `<div class="shelf"><h3>荷物の伝票（取り消し用）</h3><div class="items uniform">${slips.join("")}</div></div>` : "";
}

/** Wallet のボタンのホバー：そのお金・カードが何のデモンストレーションのために置いてあるか。
 *  使い方（どこに落とすか）は Wallet の見出しのホバーにまとめてあるので、ここには書かない */
const WALLET_PURPOSE: Record<string, string> = {
  "id:19900101": "試作：成人の身分証、ロッカーのたばこの年齢確認で売り場側のスキャナに読ませる",
  "id:20100401": "試作：未成年の身分証、ロッカーのたばこの扉が開かないことを確かめる",
  "cash:10000": "高額紙幣、少額の買い物で大きなお釣りが出る場面を確かめる",
  "cash:5000": "五千円札、お釣りに紙幣が混じる場面を確かめる",
  "cash:2000": "取り扱わない二千円札、入金ボックスに入れてもすぐ出金ボックスに吐き出されることを確かめる",
  "cash:1000": "千円札、電子マネーのチャージは紙幣だけを受け付けることも確かめる",
  "cash:500": "硬貨、少しずつ入れて不足額が減っていく案内を確かめる",
  "cash:100": "硬貨、少しずつ入れて不足額が減っていく案内を確かめる",
  "cash:50": "硬貨、ちょうどの金額で払いお釣りが出ない場面を確かめる",
  "cash:10": "硬貨、ちょうどの金額で払いお釣りが出ない場面を確かめる",
  "cash:5": "硬貨、レジ袋など1円単位の端数をちょうど払う場面を確かめる",
  "cash:1": "硬貨、レジ袋など1円単位の端数をちょうど払う場面を確かめる",
  PC12345678: "ポイントカード（はじめの残高 1,250P）、付与対象の商品 200円につき1P付き、ポイント利用で対象の商品の分を払い切れることを確かめる",
  PC87654321: "スマートフォンのポイントアプリ（はじめの残高 1P）、使えるのが 1P だけのときは「保有ポイントをすべて使う」だけになり、残りを別の支払方法で払うことを確かめる",
  CP0001: "ソフトドリンク1個無料の引換券、対象商品がないときの扱いも確かめる",
  CP0002: "サンドイッチ50円引きの割引券、明細に値引きが付くことを確かめる",
  "pay:qr": "バーコード決済、選んだ支払方法と違うものは受け付けないことを確かめる",
  "pay:credit": "クレジットカード、選んだ支払方法と違うものは受け付けないことを確かめる",
  "pay:emoney": "電子マネー、残高不足のときの案内や現金との併用、チャージ・残高照会を確かめる",
};

function walletItem(key: string, name: string, sub: string, cls: string): string {
  const hint = WALLET_PURPOSE[key] ?? "";
  return `<button type="button" class="item ${cls}" data-wallet="${esc(key)}" data-hint="${esc(hint)}" aria-label="${esc(name)}、${esc(hint)}">
    <span class="item-name">${esc(name)}</span>${sub ? `<span class="item-sub">${sub}</span>` : ""}</button>`;
}

export function walletPanel(emoneyBalance: number): string {
  const bills = [10000, 5000, 2000, 1000].map((d) => walletItem(`cash:${d}`, `${d.toLocaleString()}円`, "", "bill"));
  const coins = [500, 100, 50, 10, 5, 1].map((d) => walletItem(`cash:${d}`, `${d}円`, "", "coin"));
  // 並び（user 2026-11-20）：紙幣／硬貨／決済（電子マネー・バーコード決済・クレジットカード）／クーポン／ポイント、種類ごとに改行する
  const pays = [
    walletItem("pay:emoney", "電子マネー", `残高 ${yen(emoneyBalance)}`, "pay"),
    walletItem("pay:qr", "バーコード決済", "", "pay"),
    walletItem("pay:credit", "クレジットカード", "", "pay"),
  ];
  const coupons = [
    item("CP0001", "引換券", "ソフトドリンク", "coupon", WALLET_PURPOSE.CP0001),
    item("CP0002", "割引券", "サンドイッチ 50円引き", "coupon", WALLET_PURPOSE.CP0002),
  ];
  const points = [
    item("PC12345678", "ポイントカード", "", "card", WALLET_PURPOSE.PC12345678),
    item("PC87654321", "ポイントアプリ", "", "card", WALLET_PURPOSE.PC87654321),
  ];
  // 試作（ロッカー）：お客様が売り場側のスキャナで読ませる身分証（生年月日だけを読む）
  const ids = [walletItem("id:19900101", "運転免許証", "1990年1月1日生", "card"), walletItem("id:20100401", "マイナンバーカード", "2010年4月1日生", "card")];
  const row = (xs: string[], cls = "") => `<div class="items${cls}">${xs.join("")}</div>`;
  return `<div class="shelf">${row(bills)}${row(coins)}${[pays, coupons, points, ids].map((xs) => row(xs, " wallet-cards")).join("")}</div>`;
}

export function sideOf(cmd: Command): "counter" | "floor" | "store" {
  if ("side" in cmd && cmd.side) return cmd.side;
  if (["ff_button", "insert_cash", "tap_emoney", "call_staff"].includes(cmd.type)) return "floor";
  if ("register" in cmd) return "counter";
  return "store";
}
