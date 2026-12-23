import { describe, expect, it } from "vitest";
import { initSync, PosSimulator } from "./wasm/generated/janus_pos.js";
import { callScreen, firstWelcome, itemsPanel, navFoot, paySlipText, screenHead, sharedScreen, walletPanel } from "./view";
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

  it("セルフレジのお支払いに現金はなく、右下で「有人レジで支払う」を選べる", () => {
    const { act, main, snap } = store();
    act(...selfPay);
    const pay = main(2, "floor");
    expect(pay).not.toContain(">現金<");
    expect(pay).toContain("有人レジで支払う");
    act({ type: "issue_slip", register: 2, side: "floor" });
    expect(main(2, "floor")).toContain("レシートを有人レジにお持ちください");
    const s = snap();
    const text = paySlipText(s, s.slips[0]);
    expect(text).toContain("お支払い用レシート（未払い）");
    expect(text).toContain("お支払い額　160円");
    expect(text).toContain(s.slips[0].no);
    expect(walletPanel(1000, s.slips)).toContain(`data-code="${s.slips[0].no}"`);
    act({ type: "scan", register: 1, side: "counter", code: "ST001" }, { type: "scan", register: 1, side: "counter", code: s.slips[0].no });
    expect(walletPanel(1000, snap().slips)).not.toContain("未払いレシート");
  });

  it("セルフレジの呼び出しは「対応しました」で止める", () => {
    const { act, snap } = store();
    act({ type: "call_staff", register: 2 }, { type: "release_call", register: 2 });
    expect(callScreen(snap().registers[1])).toContain("対応しました");
  });

  it("お客様に見せる新しい文言には英訳がある", () => {
    for (const t of [
      "スタッフが承ります\n呼び鈴を押してお待ちください",
      "カウンター内の商品は有人レジでお取り扱いいたします",
      "レシートを有人レジにお持ちください",
      "電気料金は有人レジで承ります\n現金のみ取り扱いいたします",
      "アルコールは有人レジで承ります\n年齢確認が必要な商品です",
      "FF のお渡し照合が済んでいません",
    ])
      expect(trText(t), t).not.toMatch(/[ぁ-んァ-ヶ]/);
  });
});
