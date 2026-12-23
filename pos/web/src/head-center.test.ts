import { describe, expect, it } from "vitest";
import { initSync, PosSimulator } from "./wasm/generated/janus_pos.js";
import { isWelcome, screenHead, sharedScreen, staffed, storeMenuUsable } from "./view";
import type { Command, Snapshot } from "./types";

// ヘッダー中央は店舗メニューと呼び鈴のどちらか一つだけ（仕様 13、user 2026-12-08）。
// コアを実際に動かし、取引のいろいろな場面でヘッダーを描いて確かめる
// 型定義（@types/node）を足さずに Node の fs を使う
const fs = "node:fs";
const { readFileSync } = (await import(/* @vite-ignore */ fs)) as { readFileSync: (u: URL) => Uint8Array };
initSync({ module: readFileSync(new URL("./wasm/generated/janus_pos_bg.wasm", import.meta.url)) });

const BREAD = "4900000000011";
const MENU = ">店舗メニュー<";
const BELL = "bell-btn";

type Seen = { step: string; side: "counter" | "floor"; menu: boolean; bell: boolean; idle: boolean; usable: boolean; staff: boolean };

function drive(steps: [string, Command[]][], index = 0): Seen[] {
  const sim = new PosSimulator(1, 1, 1, 1);
  const seen: Seen[] = [];
  for (const [step, cmds] of steps) {
    for (const c of cmds) {
      const res = JSON.parse(sim.dispatch(JSON.stringify(c))) as { ok: boolean; error?: string };
      if (!res.ok) throw new Error(`${step}: ${JSON.stringify(c)} → ${res.error}`);
    }
    const snap = JSON.parse(sim.snapshot()) as Snapshot;
    const r = snap.registers[index];
    const idle = isWelcome(sharedScreen(r, snap, "counter"));
    for (const side of ["counter", "floor"] as const) {
      const head = screenHead(r, new Date(0), side, idle);
      seen.push({ step, side, menu: head.includes(MENU), bell: head.includes(BELL), idle, usable: storeMenuUsable(r), staff: staffed(r) && r.menu === null && !r.paused && !r.emergency });
    }
  }
  return seen;
}

const login: Command[] = [
  { type: "scan", register: 1, side: "counter", code: "ST001" },
  { type: "claim", register: 1, side: "counter" },
];
const scan = (code: string, n = 1): Command[] => Array.from({ length: n }, () => ({ type: "scan", register: 1, side: "counter", code }) as Command);
const pay: Command[] = [
  { type: "checkout", register: 1, side: "counter" },
  { type: "confirm_point_card", register: 1, side: "counter" },
];

const SCENARIOS: Record<string, [string, Command[]][]> = {
  "電子マネーと現金の併用": [
    ["ログイン", login],
    ["登録", scan(BREAD, 7)],
    ["お会計", pay],
    ["電子マネーを選ぶ", [{ type: "select_payment", register: 1, side: "counter", method: "emoney" }]],
    ["残高不足", [{ type: "tap_emoney", register: 1, method: "emoney" }]],
    ["不足額を現金で", [{ type: "resolve_emoney_short", register: 1, side: "counter", choice: "cash" }]],
    ["確認しました", [{ type: "resolve_emoney_short", register: 1, side: "counter", choice: "cash_confirmed" }]],
    ["残高を引き出す", [{ type: "tap_emoney", register: 1, method: "emoney" }]],
    ["現金を入れる", [{ type: "insert", register: 1, amount: 1000 }]],
    ["投入おわり（お礼・お釣り）", [{ type: "finish_insert", register: 1 }]],
  ],
  "現金だけのお支払い": [
    ["ログイン", login],
    ["登録", scan(BREAD)],
    ["お会計", pay],
    ["現金を選ぶ", [{ type: "select_payment", register: 1, side: "counter", method: "cash" }]],
    ["現金を入れる", [{ type: "insert", register: 1, amount: 1000 }]],
    ["投入おわり（お礼・お釣り）", [{ type: "finish_insert", register: 1 }]],
  ],
  "商品より先のポイントカード・クーポン": [
    ["ログイン", login],
    ["ポイントカード", scan("PC0001")],
    ["クーポン", scan("CP0001")],
  ],
  "保留と割り込み": [
    ["ログイン", login],
    ["登録", scan(BREAD)],
    ["保留（第二待ち受け）", [{ type: "hold_transaction", register: 1 }]],
    ["割り込みの登録", scan(BREAD)],
  ],
  "電子マネーのチャージだけ": [
    ["ログイン", login],
    ["チャージを始める", [{ type: "start_emoney", register: 1, side: "counter", kind: "charge" }]],
  ],
  "店舗メニュー": [
    ["ログイン", login],
    ["開く", [{ type: "open_menu", register: 1, side: "counter", screen: "top" } as Command]],
    ["バックで閉じる", [{ type: "open_menu", register: 1, side: "counter", screen: null } as Command]],
  ],
  "スタッフのいない有人レジ": [
    ["待ち受け", []],
    ["呼び鈴で呼ぶ", [{ type: "call_staff", register: 1 }]],
    ["スタッフがログイン", login],
    ["ログアウト", [{ type: "logout", register: 1 }]],
  ],
  "セルフレジ": [
    ["待ち受け", []],
    ["登録", [{ type: "scan", register: 2, side: "floor", code: BREAD }]],
    ["呼び鈴で呼ぶ", [{ type: "call_staff", register: 2 }]],
    ["呼び出しに対応", [{ type: "answer_call", register: 2 }]],
  ],
};

describe("ヘッダー中央は店舗メニューか呼び鈴のどちらか一つ", () => {
  for (const [name, steps] of Object.entries(SCENARIOS)) {
    it(name, () => {
      for (const s of drive(steps, name === "セルフレジ" ? 1 : 0)) {
        const at = `${name}／${s.step}／${s.side}`;
        expect(s.menu && s.bell, `${at}：二つが並んだ`).toBe(false);
        // 店舗メニューはスタッフのいる有人レジのレジカウンター側が待ち受けで、開けるときだけ
        expect(s.menu, at).toBe(s.side === "counter" && s.staff && s.idle && s.usable);
        // 店舗メニューを出さないレジカウンター側には呼び鈴がある
        if (s.side === "counter" && !s.menu) expect(s.bell, at).toBe(true);
      }
    });
  }
});
