//! 試作：電子錠のロッカー（店内の自販機、user 2026-12-07）。
//!
//! セルフレジの横に置く扉つきの棚。店員の背後にあって売り場側では手に取れなかった商品（たばこ・金券）を入れておき、
//! お客様が売り場側の画面で番号を選ぶと、その枠の扉が開く。年齢制限のある商品は、お客様が身分証を
//! スキャナで読ませて年齢が確かめられてから開く（身分証のない方だけ、スタッフが可搬性端末で顔を見て承認する）。
//! 取り出した商品はお客様がスキャナで読んで登録するので、銘柄の取り違えはお客様が読んだとおりになる。
//!
//! 扉の開閉と取り出した商品は取引（Txn）が持つ。取引が終われば（決済・中止）扉は閉まり、枠の在庫だけが残る。

use serde::Serialize;

use crate::catalog;

/// ロッカーの一枠。番号はお客様が選ぶ番号（扉に書いてある）
#[derive(Clone, Debug)]
pub struct Slot {
    pub no: u8,
    pub code: &'static str,
    pub stock: u32,
}

/// 試作の並び：たばこ（1 個・カートン）と、金券のタブの商品すべて
pub const INITIAL: &[(u8, &str, u32)] = &[
    (1, "4900000000127", 20), // たばこ
    (2, "4900000000158", 3),  // たばこカートン
    (3, "4900000000189", 20), // 切手 85円
    (4, "4900000000141", 20), // 切手 110円
    (5, "4900000000165", 20), // はがき 通常
    (6, "4900000000219", 20), // はがき インクジェット
    (7, "4900000000172", 10), // 収入印紙 200円
    (8, "4900000000196", 10), // ゴミ処理券
];

pub fn initial() -> Vec<Slot> {
    INITIAL
        .iter()
        .map(|&(no, code, stock)| Slot { no, code, stock })
        .collect()
}

/// ロッカーの枠に入っている商品か（売り場側の金券の単品ボタンは、ロッカーにある商品ならその枠を開ける）
pub fn slot_of(slots: &[Slot], code: &str) -> Option<u8> {
    slots.iter().find(|s| s.code == code).map(|s| s.no)
}

/// 取引ごとのロッカーの状態
#[derive(Clone, Debug, Default)]
pub struct TxnLocker {
    /// 身分証の読み取りを待っている枠（年齢制限のある商品を選んだ）
    pub ask: Option<u8>,
    /// 身分証のないお客様：スタッフの承認を待っている
    pub remote: bool,
    /// 扉が開いている枠
    pub open: Option<u8>,
    /// 取り出したが、まだスキャナで読んでいない商品
    pub hand: Vec<&'static str>,
}

impl TxnLocker {
    pub fn busy(&self) -> bool {
        self.ask.is_some() || self.open.is_some() || !self.hand.is_empty()
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SlotView {
    pub no: u8,
    pub code: &'static str,
    pub name: &'static str,
    pub price: u32,
    pub stock: u32,
    /// 年齢制限（身分証の読み取りで扉を開ける）
    #[cfg_attr(feature = "ts", ts(optional))]
    pub age: Option<u8>,
    /// 扉を開けたレジ
    #[cfg_attr(feature = "ts", ts(optional))]
    pub open_for: Option<u8>,
    /// 身分証の読み取り・承認を待っているレジ
    #[cfg_attr(feature = "ts", ts(optional))]
    pub asked_by: Option<u8>,
}

/// レジ側から見たロッカーの状態
#[derive(Clone, Debug, Serialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LockerView {
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ask: Option<u8>,
    pub remote: bool,
    #[cfg_attr(feature = "ts", ts(optional))]
    pub open: Option<u8>,
    /// 取り出してまだ読んでいない商品のコード
    pub hand: Vec<&'static str>,
    /// 選んでいる枠の商品名と年齢制限
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<&'static str>,
    #[cfg_attr(feature = "ts", ts(optional))]
    pub age: Option<u8>,
}

pub fn name_of(code: &str) -> &'static str {
    catalog::find(code).map_or("", |p| p.name)
}
