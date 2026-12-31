// 起動時のスプラッシュ画面（user 2026-11-22）。Ajisai のスプラッシュ（initSplashScreen）を流用し、
// ロゴ・名前のあとにシミュレーターの使い方を出す。ヘッダーのアイコンに気づかないとデモが成り立たないので、
// 初めて開いたときは必ず目に入る形にした。クリック・タップ・キー入力で閉じ、待たせない。
// 案内はマウスかタッチかを見分けて、その端末の操作だけを書く（user 2026-11-22）。
// 一枚目は使い方、二枚目は店の最小構成と床面誘導シールの設置と運用（user 2026-12-31）。クリックで一枚ずつ進む。
// 一つのタブで一度だけ（作業中の再読み込みでは出さない）。ヘッダーの「使用方法」を押すといつでも出し直せる。
// wasm の読み込みを待たない（DOM だけで動く）
import logoUrl from "./logo.jpg";
import { MOBILE } from "./law";
import { mixedFigure, queuePatterns, storeFigure } from "./splash-figures";
import { esc } from "./view";

const SESSION_KEY = "janus-splash-seen";
const STEPS_REVEAL_DELAY_MS = 600;

/** タッチ操作の端末か（指が主な入力）。案内の言い回しをその端末の操作だけに絞る（user 2026-11-22） */
export function isTouchDevice(): boolean {
  return typeof matchMedia === "function" && matchMedia("(pointer: coarse)").matches;
}

/** モバイルの配置（幅 760px 以下）か。レジカウンター側と売り場側を横スワイプで切り替える配置 */
export function isMobileLayout(): boolean {
  return typeof matchMedia === "function" && matchMedia(MOBILE).matches;
}

/** スプラッシュに出す使い方（user 2026-11-22 の二手順、シミュレーターまわりの文言なので英訳しない、文末の「。」は付けない）。
    マウスの端末には右クリック、タッチの端末には長押しだけを書く。
    モバイルの配置では三つ目に面の切り替えを足す（user 2026-11-22：二つの画面が同時に見えないので）。
    右クリック（長押し）する先と操作、横スワイプには下線を引く（user 2026-11-23〜24：長押しと横スワイプという最も基本の操作に着目させる）。
    一つの手順は [文, 下線か] の並び */
export type HowToStep = readonly (readonly [string, boolean])[];
export function howToSteps(touch: boolean, mobile = false): readonly HowToStep[] {
  const press = touch ? "長押し" : "右クリック";
  return [
    [[`レジ画面、スキャナを${press}`, true], ["で商品登録またはポイント読み取り", false]],
    [["決済手段に応じ、", false], [`入金、スキャナ、決済端末のいずれかを${press}`, true]],
    ...(mobile ? [[["横スワイプ", true], ["で二つの画面を行き来出来ます", false]] as HowToStep] : []),
  ];
}

/** 非常事態モードのデモの注意（user 2026-12-05：緊迫感のある音・画面になり驚く人がいるかもしれないので先に知らせる）。
    回数・時間はコアの EMERGENCY_PRESSES・EMERGENCY_WINDOW_MS と同じ。シミュレーターまわりの文言なので英訳しない */
export const EMERGENCY_CAUTION = [
  "呼び鈴を3分以内に30回以上押すか、3分押し続けると、非常事態モードのデモが始まります",
  "緊迫感のある音と画面に切り替わるのでご注意ください",
] as const;

function markSeen(): void {
  try {
    sessionStorage.setItem(SESSION_KEY, "1");
  } catch {
    // 保存できなくても次の読み込みでもう一度出るだけ
  }
}

function seen(): boolean {
  try {
    return sessionStorage.getItem(SESSION_KEY) === "1";
  } catch {
    return false;
  }
}

/** 一枚目：使い方 */
function howToPage(touch: boolean): string {
  return `
    <div class="splash-content">
      <img class="splash-logo" src="${logoUrl}" width="96" height="96" alt="" />
      <div class="splash-heading">
        <p class="splash-title">Janus POS</p>
        <span class="build-badge">${esc(String(import.meta.env.VITE_BUILD))}</span>
      </div>
      <p class="splash-lead">コンビニ向け POS レジのシミュレーター</p>
      <section class="splash-howto" aria-label="使い方">
        <h2 class="splash-howto-head">使い方</h2>
        <ol class="splash-steps">
          ${howToSteps(touch, isMobileLayout()).map(
            (s, i) => `<li class="splash-step"><span class="splash-step-no" aria-hidden="true">${i + 1}</span><span class="splash-step-text"><strong>${s.map(([t, u]) => (u ? `<u>${esc(t)}</u>` : esc(t))).join("")}</strong></span></li>`,
          ).join("")}
        </ol>
      </section>
      <p class="splash-caution"><strong>${esc(EMERGENCY_CAUTION[0])}</strong><span>${esc(EMERGENCY_CAUTION[1])}</span></p>
      <p class="splash-hint">${touch ? "タップ" : "クリック"}で最小構成の説明へ進みます</p>
    </div>`;
}

/** 二枚目：店の最小構成と床面誘導シールの設置と運用（user 2026-12-31）。シミュレーターまわりの文言なので英訳しない */
export function storePage(touch: boolean): string {
  return `
    <div class="splash-content splash-store">
      <section>
        <h2 class="splash-howto-head">Janus-POSの最小構成</h2>
        <div class="splash-figure">${storeFigure()}</div>
        <p class="splash-note">レジの呼び鈴ボタンの操作に応じて呼び鈴が鳴動します</p>
        <p class="splash-note"><span class="splash-phrase">セルフレジは防犯上の観点から</span><span class="splash-phrase">店舗入り口から遠ざけて設置します</span></p>
      </section>
      <section>
        <h2 class="splash-howto-head">床面誘導シールの設置と運用</h2>
        <div class="splash-ng">
          <div class="splash-ng-figure">${mixedFigure()}</div>
          <div class="splash-ng-text">
            <h3><span class="splash-ng-mark" aria-hidden="true">×</span>列を混ぜる運用は禁止</h3>
            <p>三番目のお客様は、二番目のお客様がどちらのレジを待っているのかわからず、順番を飛ばせません</p>
            <p>有人レジに続くシールとセルフレジに続くシールを共有したり、シールを未設置にするとセルフレジの活用度が低下します</p>
            <p class="splash-legend">有＝有人レジを使いたいお客様<br />セ＝セルフレジでもよいお客様</p>
          </div>
        </div>
        <div class="splash-patterns">
          ${queuePatterns().map((p) => `<figure><h3>${esc(p.title)}</h3>${p.figure}<figcaption>${esc(p.note)}</figcaption></figure>`).join("")}
        </div>
      </section>
      <p class="splash-hint">${touch ? "タップ" : "クリック"}でデモンストレーションを開始します</p>
    </div>`;
}

function build(): HTMLElement {
  const el = document.createElement("div");
  el.className = "splash-screen";
  el.setAttribute("role", "dialog");
  el.setAttribute("aria-modal", "true");
  el.setAttribute("aria-label", "Janus POS の使い方");
  el.tabIndex = -1;
  el.innerHTML = howToPage(isTouchDevice());
  return el;
}

/** スプラッシュを出す。初回は自動で、二度目以降はヘッダーの「使用方法」から */
export function openSplash(): void {
  if (document.querySelector(".splash-screen")) return;
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const splash = build();
  document.body.append(splash);
  splash.focus();
  window.setTimeout(() => splash.classList.add("splash-detail-visible"), STEPS_REVEAL_DELAY_MS);

  let dismissed = false;
  const dismiss = (): void => {
    if (dismissed) return;
    dismissed = true;
    markSeen();
    splash.classList.add("splash-dismissing");
    splash.addEventListener("transitionend", (event) => {
      // 使い方の行の出現アニメーションも泡立って届くので、スプラッシュ自身の終わりだけで消す
      if (event.target !== splash) return;
      splash.remove();
    });
    // 動きを減らす設定などで transitionend が来ないとき
    window.setTimeout(() => splash.remove(), 400);
    opener?.focus({ preventScroll: true });
  };
  let second = false;
  const advance = (): void => {
    if (second) return dismiss();
    second = true;
    splash.innerHTML = storePage(isTouchDevice());
    splash.setAttribute("aria-label", "Janus-POSの最小構成と床面誘導シールの設置と運用");
    splash.scrollTop = 0;
  };
  splash.addEventListener("click", advance);
  splash.addEventListener("keydown", (e) => {
    e.preventDefault();
    // 押しっぱなしの連続入力で二枚目を飛ばさない
    if (!e.repeat) advance();
  });
}

/** 起動時に一度だけ。同じタブで出したことがあれば出さない */
export function initSplash(): void {
  if (seen()) return;
  openSplash();
}
