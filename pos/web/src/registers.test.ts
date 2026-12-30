import { describe, expect, it } from "vitest";
import { initSync, PosSimulator } from "./wasm/generated/janus_pos.js";
import { callScreen, datedText, firstWelcome, itemsPanel, navFoot, padEntry, padPopup, queueStickers, refundReceiptText, saleReceiptText, screenHead, sharedScreen } from "./view";
import { trText } from "./i18n";
import type { Command, Snapshot } from "./types";

// 有人レジとセルフレジの画面の分担（仕様 4）。コアを実際に動かして描く
const fs = "node:fs";
const { readFileSync } = (await import(/* @vite-ignore */ fs)) as { readFileSync: (u: URL) => Uint8Array };
initSync({ module: readFileSync(new URL("./wasm/generated/janus_pos_bg.wasm", import.meta.url)) });

const BREAD = "4900000000011";
const store = () => {
  const sim = new PosSimulator(1, 1, 1, 1);
  const act = (...cmds: Command[]) => {
    for (const c of cmds) {
      const res = JSON.parse(sim.dispatch(JSON.stringify(c))) as { ok: boolean; error?: string };
      if (!res.ok) throw new Error(`${JSON.stringify(c)} → ${res.error}`);
    }
  };
  const snap = () => JSON.parse(sim.snapshot()) as Snapshot;
  const main = (reg: number, side: "counter" | "floor") => {
    const s = snap();
    return sharedScreen(s.registers[reg - 1], s, side);
  };
  return { act, snap, main };
};
const selfPay: Command[] = [
  { type: "scan", register: 2, side: "floor", code: BREAD },
  { type: "checkout", register: 2, side: "floor" },
  { type: "confirm_point_card", register: 2, side: "floor" },
];

describe("有人レジとセルフレジ", () => {
  it("それぞれの名前を、ヘッダーと待ち受けに出す", () => {
    const { snap } = store();
    const [attended, self] = snap().registers;
    expect(screenHead(attended, new Date(0), "counter")).toContain("有人レジ");
    expect(screenHead(self, new Date(0), "floor")).toContain("セルフレジ");
    expect(firstWelcome(attended, "floor")).toContain("有人レジ");
    expect(firstWelcome(self, "floor")).toContain("セルフレジ");
  });

  it("スタッフのいない有人レジは、カウンター側にログイン、売り場側に呼び鈴を案内する", () => {
    const { act, main } = store();
    expect(main(1, "counter")).toContain("スタッフバーコードを読み取ってください");
    expect(main(1, "floor")).toContain("呼び鈴を押してスタッフをお呼びください");
    expect(main(1, "floor")).toContain("bell-btn");
    act({ type: "scan", register: 1, side: "counter", code: "ST001" });
    expect(main(1, "floor")).not.toContain("bell-btn");
  });

  it("セルフレジの最下段は、お客様がご自分でお取りになる商品だけを並べ、有人レジを案内する", () => {
    const { snap } = store();
    const s = snap();
    const panel = itemsPanel(s.registers[1], s, { tab: "fried", page: 0 }, "floor");
    for (const t of ["ドリンク", "生花"]) expect(panel).toContain(`>${t}<`);
    for (const t of ["フライヤー", "たばこ", "切手"]) expect(panel).not.toContain(`>${t}<`);
    expect(navFoot(s.registers[1], s, "fried")).toContain("カウンター内の商品は有人レジでお取り扱いいたします");
  });

  it("セルフレジのお支払いはキャッシュレスだけで、現金のボタンは出さない", () => {
    const { act, main, snap } = store();
    expect(firstWelcome(snap().registers[1], "floor")).toContain("キャッシュレス専用");
    act(...selfPay);
    const pay = main(2, "floor");
    for (const t of ["電子マネー", "バーコード決済", "クレジットカード"]) expect(pay).toContain(t);
    expect(pay).not.toContain("現金");
  });

  it("セルフレジの呼び出しは「対応しました」で止める", () => {
    const { act, snap } = store();
    act({ type: "call_staff", register: 2 }, { type: "release_call", register: 2 });
    expect(callScreen(snap().registers[1])).toContain("対応しました");
  });

  it("セルフレジにログインすると、店舗メニューだけが開く。商品の登録はなく、役割の交代は項目の一つ", () => {
    const { act, main, snap } = store();
    act({ type: "scan", register: 2, side: "counter", code: "ST001" });
    const top = main(2, "counter");
    for (const t of ["返品返金", "ジャーナル確認", "釣銭管理", "レジ休止", "役割の交代"]) expect(top).toContain(`>${t}<`);
    for (const t of ["廃棄登録", "FF鮮度管理", "ログアウト"]) expect(top).not.toContain(`>${t}<`);
    expect(top).not.toContain("役割を交代しますか");
    expect(main(2, "floor")).toContain("休止中");
    expect(snap().registers.map((r) => r.kind)).toEqual(["attended", "self_service"]);
    act({ type: "open_menu", register: 2, screen: "swap" });
    expect(main(2, "counter")).toContain("レジ1と交代する");
    act({ type: "open_menu", register: 2, screen: null });
    expect(main(2, "floor")).not.toContain("休止中");
    act({ type: "scan", register: 1, side: "counter", code: "ST001" }, { type: "open_menu", register: 1, screen: "top" });
    expect(main(1, "counter")).not.toContain("役割の交代");
  });

  it("返品返金は、レシートの取引日時と伝票番号で取引を呼び出し、支払方法ごとの返し方を示す", () => {
    const { act, main, snap } = store();
    act(...selfPay, { type: "select_payment", register: 2, side: "floor", method: "credit" }, { type: "tap_emoney", register: 2, method: "credit" });
    const rc = snap().registers[1].last_receipt!;
    const receipt = saleReceiptText(2, rc);
    for (const t of [datedText(rc.dated), `伝票番号　${rc.slip}`, "Janus"]) expect(receipt).toContain(t);
    act({ type: "scan", register: 2, side: "counter", code: "ST001" }, { type: "open_menu", register: 2, screen: "refund" });
    expect(main(2, "counter")).toContain("取引日時と伝票番号を入力してください");
    act({ type: "find_sale", register: 2, dated: rc.dated, slip: rc.slip });
    expect(main(2, "counter")).toContain("クレジットカードのお支払い：取引を取り消し");
    expect(main(2, "counter")).not.toContain("すべて選ぶ");
    act({ type: "refund", register: 2, password: "7777" });
    for (const side of ["counter", "floor"] as const) expect(main(2, side)).toContain("お支払いに使ったクレジットカードを");
    act({ type: "tap_emoney", register: 2, method: "credit" });
    const refund = refundReceiptText(snap().refund_receipt!);
    expect(refund).toContain(`元のお取引　${datedText(rc.dated)}　${rc.slip}`);
    expect(datedText("20261224")).toBe("2026/12/24");
    expect(datedText("202612240709")).toBe("2026/12/24 07:09");
  });

  it("伝票番号のキーは、数字の段の下に Qwerty 配列の三段を並べる", () => {
    padEntry.set("2:counter", { target: "rsl", digits: "" });
    const pad = padPopup(store().snap().registers[1], "counter");
    padEntry.clear();
    const rows = pad.split('class="key-row').slice(1).map((row) => [...row.matchAll(/data-pad="2:counter:([0-9A-Z])"/g)].map((m) => m[1]).join(""));
    expect(rows).toEqual(["1234567890", "QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM", ""]);
  });

  it("お客様に見せる新しい文言には英訳がある", () => {
    for (const t of [
      "スタッフが承ります\n呼び鈴を押してお待ちください",
      "カウンター内の商品は有人レジでお取り扱いいたします",
      "現金・お酒・たばこ・公共料金・宅配便は有人レジで承ります",
      "電気料金は有人レジで承ります\n現金のみ取り扱いいたします",
      "アルコールは有人レジで承ります\n年齢確認が必要な商品です",
      "FF のお渡し照合が済んでいません",
      "お買い物の途中です\nスタッフのログインは、お会計が済んでから行ってください",
      "店舗メニューを操作中です\n空いているレジをお使いください",
    ])
      expect(trText(t), t).not.toMatch(/[ぁ-んァ-ヶ]/);
  });
});

describe("並び順シール（仕様 付録 B）", () => {
  const lanes = (html: string) => html.split('data-queue="').slice(1);
  it("有人レジとセルフレジに、先頭の丸が一つの列を一本ずつ分けて置く", () => {
    const { snap } = store();
    const html = queueStickers(snap().registers);
    expect(lanes(html)).toHaveLength(2);
    for (const lane of lanes(html)) expect(lane.match(/queue-head/g)).toHaveLength(1);
    expect(lanes(html)[0]).toContain("レジ1 有人レジ");
    expect(lanes(html)[1]).toContain("レジ2 セルフレジ");
  });

  it("シールそのものには役割を書かない", () => {
    const { snap } = store();
    for (const lane of lanes(queueStickers(snap().registers))) {
      expect(lane.slice(lane.indexOf("queue-line"))).not.toMatch(/有人|セルフ/);
    }
  });
});
