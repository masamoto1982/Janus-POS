use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::age_rules::{AgeRules, RuleTarget};
use crate::auth::{self, Authenticator, Role, ACCOUNTS};
use crate::authority::{
    active_side, fixed_side, permitted, Action, Context, Mode, PaymentMethod, Phase, Side,
    StaffState, ACTIONS, ITEMS_FULL, MAX_ITEMS, TOUCH_LOCK_MS,
};
use crate::bell::{Bell, BellSignal};
use crate::calls::{Call, CallKind, Calls, ResolvedCall};
use crate::cash::{is_valid_denomination, Cash, Drawer};
use crate::catalog::{
    self, Category, Coupon, FfTab, Product, Scanned, CATALOG, FF_MENU, INITIAL_FF_STOCK,
};
use crate::exchange_plan::{self, Band, ExchangePlan};
use crate::locker;
use crate::parcel::{self, Parcel, Pickup};
use crate::rng::Rng;
use crate::tax::{self, Rounding, TaxKind, TaxSettings};

mod persist;

/// 作れるレジの台数の上限
pub const MAX_REGISTERS: u8 = 10;
/// 作れる Bell の台数の上限
pub const MAX_BELLS: u8 = 10;

const FF_RECEIVED_SELF: &str =
    "お渡し済みの FF の数量はスタッフが変更します\nスタッフをお呼びください";
/// 日配食品は数量を増やせない。同じ商品でも一点ずつ販売期限が違うので、
/// 一つを読んで数量を増やすと、期限切れの品がお客様に渡ってしまう（ポカヨケ）
pub const FRESH_ONE_BY_ONE: &str = "日配食品は数量を増やせません\n一点ずつスキャンしてください";
const CASH_ONLY: &str = "現金のみ取り扱いいたします";
const NO_CASH_MIX: &str = "クレジットカード・バーコード決済は現金と併用できません";
const TICKETS_FIRST: &str = "チケットのお渡しが済むまで、次の取引は始められません";
const TICKET_ALONE: &str = "会計を分けてください\nチケットは一件ずつのお取り扱いです";
const BILL_ALONE: &str = "会計を分けてください\nお支払い同士なら幾つでも一緒に会計できます";
const PARCEL_CODE: &str = "2100000000014";
const PARCEL_ALONE: &str = "会計を分けてください\nお荷物同士なら、何個でも一緒に会計できます";
const HOLD_STAFF_ONLY: &str = "保留はスタッフ操作モードだけで使えます";
const HOLD_ONE: &str = "保留できる取引は一件だけです";
const HOLD_NOTHING: &str = "保留する取引がありません";
const HOLD_REGISTERING: &str = "商品登録の画面で保留してください";
const HOLD_BILL: &str = "お支払いのある取引は保留できません";
const HOLD_PARCEL: &str = "宅配便のある取引は保留できません";
const HOLD_TICKET: &str = "チケットのある取引は保留できません";
const PICKUP_STAFF: &str = "荷物の照合と引き渡しは、スタッフがログインしてから行います";
/// お渡し照合（FF のお渡し数・仮登録のたばこ）がすべて済んだときの知らせ（照合 OK の音を鳴らす合図にもなる）
pub const HANDOVER_DONE: &str = "すべてのお渡しを確認しました";
/// 仮登録のたばこの税区分を借りる商品（たばこ）
const TOBACCO_CODE: &str = "4900000000127";
const PICKUP_ALONE: &str = "会計を分けてください\n荷物のお受け取りは一件ずつのお取り扱いです";
const CANCEL_NOT_ITEM: &str = "商品のバーコードではありません\n取り消せるのは登録した商品だけです";
const CANCEL_NOT_REGISTERED: &str =
    "は登録されていません\n登録するときは、もう一度スキャンしてください";
const CANCEL_FF_NOT_REGISTERED: &str =
    "は登録されていません\n登録するときは、もう一度押してください";
/// 商品取消しはスタッフ操作モードだけ（user 2026-11-21：取消しキー＋スキャンはお客様には学習の負担が大きい）
const CANCEL_STAFF_ONLY: &str = "商品の取り消しはスタッフ操作モードだけです";
const PICKUP_NO_REMOVE: &str = "荷物のお受け取りをやめるときは取引を取り消してください";
const PARCEL_SLIP_TO_REMOVE: &str =
    "宅配便を取り消すときは、取り消す荷物の伝票のバーコードを読み取ってください";
const BILL_NO_REMOVE: &str =
    "公共料金の払込票は取り消せません\nお支払いをやめるときは取引を取り消してください";
const NO_POINTS: &str =
    "ポイントを使える商品がありません（宅配便・代金引換・公共料金・チケット・切手・たばこにはポイントを使えません）";
const EXPIRED_STAFF_ONLY: &str = "販売期限切れの商品は、スタッフが回収します";
const NO_POINT_BALANCE: &str = "ポイントの残高がありません";
const NO_FRACTION: &str = "お支払い額に端数がありません";
const FRACTION_OVER: &str = "端数がご利用可能なポイントを超えています";
const NO_POINT_CARD: &str = "ポイントカードが読まれていません\nポイントカードを読み取ってください";
/// ポイントは付与対象の金額（付与対象外の商品・クーポンの値引き・ポイントで払った分を除く）200円につき1ポイント
pub const YEN_PER_POINT: u32 = 200;
/// 「端数をポイントで払う」の端数＝お支払い額の 100円未満
pub const FRACTION_UNIT: u32 = 100;
/// シミュレーターのポイントカードの残高（初期値）。1ポイント＝1円。
/// カードは残高が多め、アプリは 1P だけで、ポイントで払い切れずに残りを別の支払方法で払う流れと、
/// 使えるのが 1P だけのとき（「保有ポイントをすべて使う」だけになる）も試せる
const POINT_INITIAL: [(&str, u32); 2] = [("12345678", 1_250), ("87654321", 1)];
fn initial_point_balances() -> Vec<(String, u32)> {
    POINT_INITIAL
        .iter()
        .map(|&(no, p)| (no.to_string(), p))
        .collect()
}
const EMONEY_NO_CASH: &str =
    "セルフレジでは現金を使えません\nほかの支払方法を選ぶか、スタッフをお呼びください";
const EMONEY_NO_CHARGE: &str =
    "お買い物の途中は電子マネーのチャージ・残高確認はできません\nお会計のあとにどうぞ";

/// ポイントの使い方：使える分を全部・お支払いの端数（100円未満）・ポイント数を指定
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum PointsUse {
    All,
    Fraction,
    Amount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CashOutKind {
    Refund,
    Expense,
    Emergency,
    Pickup,
    ChangerCollect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum MenuScreen {
    Top,
    Refund,
    Emergency,
    Deposit,
    Expense,
    Changer,
    Journal,
    Waste,
    FfFresh,
    /// レジ間の両替の段取り（仕様 13.1）
    ExchangePlan,
}

/// 仕様 8：明細画面で何を登録しているか。店舗メニューの「廃棄登録」「FF鮮度管理」は買い物の明細画面を流用し、
/// 商品を登録して「お会計」を押すと、お支払いの代わりに廃棄・作り置きの登録が成立する（user 2026-12-01）
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum TxnPurpose {
    /// お買い物
    #[default]
    Sale,
    /// 廃棄登録：販売時と同じ操作で商品を登録し、お会計で廃棄が成立する
    Waste,
    /// FF鮮度管理：作り置きした FF を登録し、お会計の時点から販売期限を数える
    FfMake,
}

impl TxnPurpose {
    fn of(screen: MenuScreen) -> Self {
        match screen {
            MenuScreen::Waste => TxnPurpose::Waste,
            MenuScreen::FfFresh => TxnPurpose::FfMake,
            _ => TxnPurpose::Sale,
        }
    }
}

/// 作り置きの FF の一回分（FF鮮度管理で登録した一行）。販売期限は登録した時点から数える
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FfBatch {
    pub code: &'static str,
    /// 作り置き数
    pub made: u32,
    /// 作り置き数から、売れた数・廃棄した数を差し引いた残り
    pub left: u32,
    pub made_at: u64,
    pub sell_by: u64,
}

impl FfBatch {
    fn expired(&self, now: u64) -> bool {
        self.sell_by <= now
    }
}

const WASTE_GOODS_ONLY: &str =
    "廃棄登録できるのは商品だけです\n公共料金・宅配便・チケット・クーポン・ポイントカードは登録できません";
const FRESH_FF_ONLY: &str = "FF鮮度管理は、下の FF ボタンで作り置きを登録します";
const FRESH_NOT_TARGET: &str = "は鮮度管理の対象外です（作り置きのない FF）";
const STOCK_LEAVE: &str = "登録した商品を取り消してから戻ってください";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Menu {
    pub screen: MenuScreen,
    pub exchange_to: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CashInKind {
    Deposit,
    ChangerRefill,
}

impl CashInKind {
    pub fn label(self) -> &'static str {
        match self {
            CashInKind::Deposit => "取引外入金",
            CashInKind::ChangerRefill => "釣銭補充",
        }
    }
}

impl CashOutKind {
    pub fn label(self) -> &'static str {
        match self {
            CashOutKind::Refund => "返品返金",
            CashOutKind::Expense => "経費支出",
            CashOutKind::Emergency => "緊急出金",
            CashOutKind::Pickup => "途中集金",
            CashOutKind::ChangerCollect => "釣銭機回収",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum EmoneyKind {
    Menu,
    Charge,
    Inquiry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ShortChoice {
    Cancel,
    Cash,
    CashConfirmed,
    Charge,
    /// セルフ操作モード：「チャージまたは現金併用」＝スタッフを呼ぶ
    Staff,
}

/// 電子マネーの残高の上限
pub const EMONEY_MAX: u32 = 20_000;
/// 財布の電子マネーの最初の残高
pub const EMONEY_INITIAL: u32 = 1_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
enum EmoneyTask {
    Menu,
    Inquiry { shown: bool },
    Charge { inserted: Cash },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CallTopic {
    Other,
    Voucher,
    Tobacco,
    Emoney,
    Sos,
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// バーコードを読む（商品・ポイントカード・クーポン・スタッフバーコード・荷物・伝票）。操作側に関係なく受け付ける機器の操作
    Scan {
        register: u8,
        side: Side,
        code: String,
    },
    /// FF をタブから登録する（スタッフ操作モードのレジカウンター側）。`force` は欠品の長押し＝予約注文
    RegisterFf {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        code: String,
        qty: u32,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        force: bool,
    },
    /// 最下段の「FF」ボタンでスタッフを呼ぶ（セルフ操作モード）
    FfButton { register: u8 },
    /// FF のお渡し数を入れて照合する
    CheckFf {
        register: u8,
        side: Side,
        line_id: u32,
        handed: u32,
    },
    /// たばこの仮登録：棚番号とお求めの個数を、何件でもまとめて明細に加える（品目「たばこ 棚番号」、数量＝個数）
    HoldShelf {
        register: u8,
        side: Side,
        entries: Vec<ShelfEntry>,
    },
    /// お渡し照合で、仮登録のたばこの明細に商品のたばこを読み取る（本登録）。読み取るたびに読み取り数が増え、個数に届くとその行が読み取ったたばこに置き換わり、年確のフラグが立つ
    MatchShelf {
        register: u8,
        side: Side,
        line_id: u32,
        code: String,
    },
    /// たばこの本登録の画面で、読み取り数をテンキーで直す（先に 1 個読み取った銘柄で数える）。個数に届くと本登録になる
    SetShelfRead {
        register: u8,
        side: Side,
        line_id: u32,
        read: u32,
    },
    /// 試作（ロッカー）：売り場側でロッカーの番号を選ぶ。年齢制限のある商品なら身分証の読み取りを待ち、なければ扉を開ける
    LockerSelect { register: u8, side: Side, slot: u8 },
    /// 試作（ロッカー）：身分証の読み取り・承認待ちをやめる（扉が開いていれば閉める）
    LockerBack { register: u8, side: Side },
    /// 試作（ロッカー）：お客様が身分証をスキャナで読ませる（生年月日で年齢を判定、公的な身分証）
    ReadId {
        register: u8,
        side: Side,
        birth: String,
        today: String,
    },
    /// 試作（ロッカー）：身分証のないお客様。スタッフを呼び、可搬性端末で顔を見て承認してもらう
    LockerNoId { register: u8, side: Side },
    /// 試作（ロッカー）：スタッフが可搬性端末で承認する・断る
    LockerApprove { register: u8, ok: bool },
    /// 試作（ロッカー）：開いている扉から商品を 1 個取り出す（ロッカーという機器の操作）
    LockerTake { slot: u8 },
    /// 試作（ロッカー）：扉を閉める
    LockerClose { slot: u8 },
    /// サービス商品の受付を済ませる
    CompleteService {
        register: u8,
        line_id: u32,
        amount: u32,
    },
    /// 荷物を送る：三辺の合計を決める
    ParcelLength {
        register: u8,
        line_id: u32,
        sum_cm: u32,
    },
    /// 荷物を送る：重さを入れてサイズを決める
    ParcelSize {
        register: u8,
        line_id: u32,
        sum_cm: u32,
        weight_g: u32,
    },
    /// 荷物を送る：届け先の郵便番号を入れて料金を決める
    ParcelPostal {
        register: u8,
        line_id: u32,
        postal: String,
    },
    /// 荷物を送るの入力を一段階戻る（三辺の合計から戻ると受付をやめる）
    ParcelBack { register: u8, line_id: u32 },
    /// 「同じお届け先の荷物はありますか？」に答える
    ParcelNext { register: u8, more: bool },
    /// 荷物を受取る：お渡しを済ませる
    PickupHandover { register: u8 },
    /// 荷物を受取る：保管場所に荷物があったか（`null` で探し直す）
    PickupFound {
        register: u8,
        #[cfg_attr(feature = "ts", ts(optional = nullable))]
        found: Option<bool>,
    },
    /// 明細を取り消す（販売期限切れの「回収しました」も）
    RemoveLine {
        register: u8,
        side: Side,
        line_id: u32,
    },
    /// 商品取消し：読んだ商品の明細を一点減らす（一点なら明細ごと取り消す）。登録していない商品は登録せず、そう知らせる
    CancelItem {
        register: u8,
        side: Side,
        code: String,
    },
    /// 明細の数量を変える
    SetQty {
        register: u8,
        side: Side,
        line_id: u32,
        qty: u32,
    },
    /// クーポンを取り消す
    RemoveCoupon {
        register: u8,
        side: Side,
        coupon_id: u32,
    },
    /// 取り消したクーポンの返却の案内を閉じる
    DismissReturned { register: u8 },
    /// レジの画面に触れた（Page 送り・FF のタブ・テンキーの打鍵など、ほかのコマンドを伴わない操作）。
    /// 無操作の時計を戻すだけ
    Touch {
        register: u8,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        side: Option<Side>,
    },
    /// 会計に進む
    Checkout { register: u8, side: Side },
    /// 会計から登録画面に戻る
    BackToRegistering { register: u8, side: Side },
    /// 支払方法を選ぶ（選択中をもう一度押すと外す）
    SelectPayment {
        register: u8,
        side: Side,
        method: PaymentMethod,
    },
    /// 年齢確認を「する」（生年月日の入力）か「スキップ」か選ぶ
    ChooseAgeCheck {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        id_check: bool,
    },
    /// 登録中に年確フラグから年齢確認を始める・やめる
    EarlyAgeCheck {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        start: bool,
    },
    /// 身分証の生年月日で年齢を判定する
    CheckId {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        birth: String,
        today: String,
    },
    /// 年齢に届かない商品の回収の案内を閉じる
    DismissConfiscated { register: u8 },
    /// お渡し済み FF の回収の案内を閉じる
    DismissFfCollect { register: u8 },
    /// 照合が済んだ案内（年確OK・FFのお渡しOK）を閉じて先へ進む
    DismissPassed { register: u8 },
    /// 払込票の内容の確認のチェックを付ける・外す
    CheckBill {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        line_id: u32,
        checked: bool,
    },
    /// レシートへの収入印紙の貼り付けを確認する
    AffixReceiptStamp {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
    },
    /// 払込票（領収証）への収入印紙の貼り付けを確認する
    AffixStamp {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        line_id: u32,
        affixed: bool,
    },
    /// 払込票・荷物の控えのお渡しを済ませる
    HandOverBills {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
    },
    /// スタッフがお渡ししたチケットの枚数を入力する（発券枚数と照合）
    HandTickets {
        register: u8,
        #[serde(default = "counter_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        handed: u32,
    },
    /// お客様が受け取ったチケットの枚数を入力する（発券枚数と照合）。
    /// 両方が発券枚数と一致したらお渡し完了
    ReceiveTickets {
        register: u8,
        #[serde(default = "floor_side")]
        #[cfg_attr(feature = "ts", ts(as = "Option<Side>", optional))]
        side: Side,
        received: u32,
    },
    /// 入金ボックスに金種と枚数で現金を入れる
    InsertCash {
        register: u8,
        denomination: u32,
        count: u32,
    },
    /// 現金の投入を終えて決済する（「投入おわり」）
    FinishInsert { register: u8 },
    /// 決済端末にかざす・スキャナで読む（電子マネー・クレジットカード・バーコード決済・ポイント）
    TapEmoney {
        register: u8,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        method: Option<PaymentMethod>,
    },
    /// 電子マネーのチャージ・残高確認を始める
    StartEmoney {
        register: u8,
        side: Side,
        kind: EmoneyKind,
    },
    /// 電子マネーの手続きを閉じる
    CloseEmoney { register: u8, side: Side },
    /// 電子マネーの残高不足にどうするか答える
    ResolveEmoneyShort {
        register: u8,
        side: Side,
        choice: ShortChoice,
    },
    /// 呼び出しボタンを押す（ベル・金券・その他・たばこ・電子マネー、レジカウンター側の応援）
    CallStaff {
        register: u8,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        topic: Option<CallTopic>,
    },
    /// ポイントカードなしで進む（「スキップ」）
    ConfirmPointCard { register: u8, side: Side },
    /// 「ポイント利用」を選んだあと、ポイントの使い方を決めて充てる
    UsePoints {
        register: u8,
        side: Side,
        how: PointsUse,
        /// 使うポイント数（how が amount のときだけ）
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        points: Option<u32>,
    },
    /// 呼び出しボタンから指を離す
    ReleaseCall { register: u8 },
    /// 非常事態モードを解除する（レジカウンター側の解除ボタンで。ログインは要らない）
    EndEmergency { register: u8 },
    /// 取引を中止する
    VoidTransaction { register: u8 },
    /// 商品登録中の取引を保留して、次の取引を受け付ける（スタッフ操作モードのレジカウンター側、登録画面の「保留」）
    HoldTransaction { register: u8 },
    /// 割り込みの取引を始める前に、保留した取引に戻る（第二待ち受けの「保留に戻る」）
    ResumeHeld { register: u8 },
    /// ログアウトしてセルフ操作モードに戻る
    EndStaffMode { register: u8 },
    /// レジを休止する（店舗メニューの「レジ休止」）
    Pause { register: u8 },
    /// 店舗メニュー：お金を抜く（返品返金・緊急出金・経費支出など、店舗パスワードが要る）
    CashOut {
        register: u8,
        kind: CashOutKind,
        amount: u32,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(as = "Option<String>", optional))]
        password: String,
    },
    /// 店舗メニュー：取引外入金・両替などでお金を入れる
    CashIn {
        register: u8,
        kind: CashInKind,
        amount: u32,
    },
    /// FF鮮度管理の作り置きの一覧で「販売期限」フラグを押す：廃棄登録の画面に移り、
    /// その FF の販売期限切れの残りを廃棄の明細に入れる（あとは「廃棄」を押すだけ）
    WasteExpiredFf { register: u8, code: String },
    /// 店舗メニュー：全レジの在高から両替の段取りを組み、レシートに出す（`unavailable` は金庫に用意できない金種）
    PrintExchangePlan {
        register: u8,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
        unavailable: Vec<u32>,
    },
    /// 店舗メニューを開く・項目を選ぶ・閉じる
    OpenMenu {
        register: u8,
        #[cfg_attr(feature = "ts", ts(optional = nullable))]
        screen: Option<MenuScreen>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        exchange_to: Option<u32>,
    },
    /// 入金ボックスに金額で現金を入れる（テンキー）
    Insert { register: u8, amount: u32 },
    /// 出金ボックスのお金を取り出す
    TakeOutlet { register: u8 },
    /// その側の画面が操作できるか確かめる（操作側でなければ理由を返す。状態は変えない）
    Claim { register: u8, side: Side },
    /// 設定：分類単位の年確ルールを足す（オーナー）
    AddAgeRule {
        owner_id: String,
        password: String,
        target: RuleTarget,
        min_age: u8,
    },
    /// 設定：年確ルールを外す（オーナー）
    RemoveAgeRule {
        owner_id: String,
        password: String,
        rule_id: u32,
    },
    /// 設定：商品ごとの年確の年齢を決める（オーナー）
    SetProductAge {
        owner_id: String,
        password: String,
        code: String,
        #[cfg_attr(feature = "ts", ts(optional = nullable))]
        min_age: Option<u8>,
    },
    /// 設定：商品ごとの販売個数の上限を決める（オーナー）
    SetSaleLimit {
        owner_id: String,
        password: String,
        code: String,
        #[cfg_attr(feature = "ts", ts(optional = nullable))]
        limit: Option<u32>,
    },
    /// 設定：呼出し（セルフ操作モードの売り場側で押すと呼び出しにする四段目のボタン・五段目のタブ、オーナー）
    SetFloorCall {
        owner_id: String,
        password: String,
        key: String,
        call: bool,
    },
    /// 設定を開くときのオーナー認証
    VerifyOwner { owner_id: String, password: String },
    /// 設定：税区分の税率を変える（オーナー）
    SetTaxRate {
        owner_id: String,
        password: String,
        class_id: String,
        rate_bp: u32,
    },
    /// 設定：税区分を足す（オーナー）
    AddTaxClass {
        owner_id: String,
        password: String,
        name: String,
        kind: TaxKind,
        rate_bp: u32,
    },
    /// 設定：商品の税区分を付け替える（オーナー）
    SetProductTax {
        owner_id: String,
        password: String,
        code: String,
        class_id: String,
    },
    /// 設定：インボイスの登録番号と端数処理（オーナー）
    SetInvoice {
        owner_id: String,
        password: String,
        invoice_no: String,
        rounding: Rounding,
    },
    /// シミュレーター：Bell との通信ロス率
    SetBellLoss { percent: u8 },
    /// シミュレーター：Bell を不通にする
    SetBellOffline { bell: usize, offline: bool },
    /// Bell の呼び鈴機能の ON/OFF
    SetBellOn { bell: usize, on: bool },
}

impl Command {
    pub fn register(&self) -> Option<u8> {
        use Command as C;
        match self {
            C::Scan { register, .. }
            | C::RegisterFf { register, .. }
            | C::FfButton { register, .. }
            | C::CheckFf { register, .. }
            | C::HoldShelf { register, .. }
            | C::LockerSelect { register, .. }
            | C::LockerBack { register, .. }
            | C::ReadId { register, .. }
            | C::LockerNoId { register, .. }
            | C::MatchShelf { register, .. }
            | C::SetShelfRead { register, .. }
            | C::CompleteService { register, .. }
            | C::ParcelLength { register, .. }
            | C::ParcelSize { register, .. }
            | C::ParcelPostal { register, .. }
            | C::ParcelBack { register, .. }
            | C::ParcelNext { register, .. }
            | C::PickupHandover { register }
            | C::PickupFound { register, .. }
            | C::RemoveLine { register, .. }
            | C::CancelItem { register, .. }
            | C::SetQty { register, .. }
            | C::RemoveCoupon { register, .. }
            | C::DismissReturned { register }
            | C::Touch { register, .. }
            | C::Checkout { register, .. }
            | C::BackToRegistering { register, .. }
            | C::SelectPayment { register, .. }
            | C::ChooseAgeCheck { register, .. }
            | C::EarlyAgeCheck { register, .. }
            | C::CheckId { register, .. }
            | C::DismissConfiscated { register }
            | C::DismissFfCollect { register }
            | C::DismissPassed { register }
            | C::CheckBill { register, .. }
            | C::AffixStamp { register, .. }
            | C::AffixReceiptStamp { register, .. }
            | C::HandOverBills { register, .. }
            | C::ReceiveTickets { register, .. }
            | C::HandTickets { register, .. }
            | C::InsertCash { register, .. }
            | C::FinishInsert { register }
            | C::TapEmoney { register, .. }
            | C::StartEmoney { register, .. }
            | C::CloseEmoney { register, .. }
            | C::ResolveEmoneyShort { register, .. }
            | C::CallStaff { register, .. }
            | C::ReleaseCall { register }
            | C::EndEmergency { register }
            | C::ConfirmPointCard { register, .. }
            | C::UsePoints { register, .. }
            | C::VoidTransaction { register, .. }
            | C::HoldTransaction { register }
            | C::ResumeHeld { register }
            | C::EndStaffMode { register, .. }
            | C::Pause { register }
            | C::CashOut { register, .. }
            | C::CashIn { register, .. }
            | C::PrintExchangePlan { register, .. }
            | C::OpenMenu { register, .. }
            | C::WasteExpiredFf { register, .. }
            | C::Insert { register, .. }
            | C::TakeOutlet { register, .. }
            | C::Claim { register, .. } => Some(*register),
            _ => None,
        }
    }

    fn screen(&self) -> Option<Side> {
        use Command as C;
        match self {
            C::RegisterFf { side, .. }
            | C::CheckFf { side, .. }
            | C::HoldShelf { side, .. }
            | C::LockerSelect { side, .. }
            | C::LockerBack { side, .. }
            | C::LockerNoId { side, .. }
            | C::MatchShelf { side, .. }
            | C::SetShelfRead { side, .. }
            | C::RemoveLine { side, .. }
            | C::CancelItem { side, .. }
            | C::SetQty { side, .. }
            | C::RemoveCoupon { side, .. }
            | C::Checkout { side, .. }
            | C::BackToRegistering { side, .. }
            | C::SelectPayment { side, .. }
            | C::ConfirmPointCard { side, .. }
            | C::UsePoints { side, .. }
            | C::CheckBill { side, .. }
            | C::AffixStamp { side, .. }
            | C::AffixReceiptStamp { side, .. }
            | C::HandOverBills { side, .. }
            | C::ReceiveTickets { side, .. }
            | C::HandTickets { side, .. }
            | C::StartEmoney { side, .. }
            | C::CloseEmoney { side, .. }
            | C::ResolveEmoneyShort { side, .. }
            | C::Claim { side, .. } => Some(*side),
            C::CallStaff {
                topic: Some(CallTopic::Sos),
                ..
            } => None,
            C::FfButton { .. } | C::CallStaff { .. } => Some(Side::Floor),
            C::CashOut { .. } | C::CashIn { .. } | C::PrintExchangePlan { .. } => {
                Some(Side::Counter)
            }
            C::OpenMenu { .. } | C::WasteExpiredFf { .. } => Some(Side::Counter),
            C::CompleteService { .. }
            | C::ParcelLength { .. }
            | C::ParcelSize { .. }
            | C::ParcelPostal { .. }
            | C::ParcelBack { .. }
            | C::ParcelNext { .. }
            | C::PickupHandover { .. }
            | C::PickupFound { .. }
            | C::VoidTransaction { .. }
            | C::HoldTransaction { .. }
            | C::ResumeHeld { .. } => Some(Side::Counter),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BillRow {
    pub line_id: u32,
    pub code: &'static str,
    pub name: &'static str,
    pub amount: u32,
    pub slip_no: String,
    pub checked: bool,
    /// 領収証に貼る収入印紙の額（要らない払込票は 0）
    pub stamp: u32,
    /// 収入印紙の貼り付けを確認した
    pub stamped: bool,
}

/// 決済後に発券するチケット。申込券の明細ごとの発券枚数（＝申込数）
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TicketRow {
    pub line_id: u32,
    pub code: &'static str,
    pub name: &'static str,
    pub issued: u32,
}

/// 払込票の明細に要る収入印紙の額。税金（公金）の領収証は非課税なので 0
fn line_stamp(l: &Line) -> u32 {
    if catalog::find(l.code).is_some_and(|p| p.stamp_exempt) {
        0
    } else {
        stamp_duty(l.amount())
    }
}

/// 領収証（払込票のお客様控え）に貼る収入印紙の額。受取金額 5 万円以上で要る
pub fn stamp_duty(amount: u32) -> u32 {
    match amount {
        0..=49_999 => 0,
        50_000..=1_000_000 => 200,
        1_000_001..=2_000_000 => 400,
        2_000_001..=3_000_000 => 600,
        3_000_001..=5_000_000 => 1_000,
        _ => 2_000,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub message: Option<String>,
}

fn done(msg: impl Into<String>) -> Result<Outcome, String> {
    Ok(Outcome {
        message: Some(msg.into()),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum FfState {
    Waiting,
    Received,
    /// お客様が売り場でご自分でお取りになる（セルフ操作モードの売り場側で登録した、作り置きのない FF）。
    /// スタッフのお渡しがないので「お渡し前」のフラグも照合もない
    SelfServe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LineKind {
    Item,
    Ff {
        state: FfState,
    },
    Service {
        done: bool,
        confirm_pending: bool,
    },
    /// 仮登録のたばこ：お客様が売り場側で入力した棚番号（とカートンか）。品目は「たばこ 棚番号」、値段は 0 円。
    /// FF の「お渡し前」と同じくスタッフのお渡し照合を待つ明細で、スタッフが商品のたばこを読み取ると本登録になる
    Shelf {
        shelf: u16,
        carton: bool,
        /// 本登録の画面で読み取った数。個数に届くと読んだたばこの行に置き換わる（FF のお渡し数と同じく増えていく数）
        #[serde(default)]
        read: u32,
    },
}

/// たばこの仮登録の一件：棚番号とお求めの個数（カートンか）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShelfEntry {
    pub shelf: u16,
    pub qty: u32,
    pub carton: bool,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Line {
    pub id: u32,
    pub touched: u32,
    pub code: &'static str,
    pub name: &'static str,
    pub unit_price: u32,
    pub qty: u32,
    pub ff_base: u32,
    pub tax: String,
    pub rate_bp: u32,
    pub category: Category,
    pub cash_only: bool,
    #[serde(flatten)]
    pub kind: LineKind,
    #[serde(skip)]
    pub slip_no: Option<String>,
    /// 払込票の領収証に収入印紙を貼り付けたのを確認した
    #[serde(skip)]
    pub stamped: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub parcel: Option<Parcel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pickup: Option<Pickup>,
    /// 仮登録のたばこに読み取ったたばこ（読んだ順）。個数分そろうと銘柄ごとの行に置き換わる
    #[serde(skip)]
    pub shelf_read: Vec<&'static str>,
}

fn slip_no(seed: u64) -> String {
    let d = format!("91{:014}", mix(seed) % 100_000_000_000_000);
    format!("{} {} {} {}", &d[..4], &d[4..8], &d[8..12], &d[12..])
}

fn parcel_slip(seed: u64) -> String {
    let d = format!("{:012}", mix(seed ^ 0x534C_4950) % 1_000_000_000_000);
    format!("{}-{}-{}", &d[..4], &d[4..8], &d[8..])
}

fn pickup_no(seed: u64) -> String {
    let d = format!("{:012}", mix(seed) % 1_000_000_000_000);
    format!("{}-{}-{}", &d[..4], &d[4..8], &d[8..])
}

fn mix(seed: u64) -> u64 {
    let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl Line {
    pub fn amount(&self) -> u32 {
        self.unit_price * self.qty
    }

    fn is_parcel(&self) -> bool {
        self.parcel.is_some()
    }

    /// 申込券なら、支払い後に発券するチケットの枚数（チケットでなければ 0）
    fn tickets(&self) -> u32 {
        catalog::find(self.code).map_or(0, |p| p.tickets) * self.qty
    }

    fn earns_points(&self) -> bool {
        !self.is_parcel()
            && !self.is_pickup()
            && !self.is_bill()
            && self.tickets() == 0
            && !matches!(
                self.category,
                Category::Stamp | Category::Tobacco | Category::Voucher
            )
    }

    fn is_pickup(&self) -> bool {
        self.pickup.is_some()
    }

    /// 仮登録のたばこ（まだどの商品か決まっていない）
    fn is_shelf(&self) -> bool {
        matches!(self.kind, LineKind::Shelf { .. })
    }

    /// 年齢制限：仮登録のたばこは商品が決まる（本登録）まで年確のフラグを立てない
    fn age(&self, rules: &AgeRules) -> Option<u8> {
        if self.is_shelf() {
            None
        } else {
            rules.age_for(self.code, self.category)
        }
    }

    /// 日配食品（数量を増やせない）
    fn is_fresh(&self) -> bool {
        catalog::find(self.code).is_some_and(|p| p.fresh)
    }

    /// 販売期限が切れている
    fn is_expired(&self) -> bool {
        catalog::find(self.code).is_some_and(Product::expired)
    }

    fn set_pickup_found(&mut self, found: Option<bool>) {
        let Some(pk) = self.pickup.as_mut() else {
            return;
        };
        pk.matched = found == Some(true);
        pk.missing = found == Some(false);
        pk.wrong = None;
        self.unit_price = pk.amount;
        self.kind = LineKind::Service {
            done: pk.matched,
            confirm_pending: false,
        };
    }

    fn is_bill(&self) -> bool {
        catalog::find(self.code).is_some_and(|p| p.utility_bill)
    }
}

#[derive(Clone, Debug, Default)]
struct Txn {
    /// 試作：ロッカー（選んだ枠・扉・取り出した商品）
    locker: locker::TxnLocker,
    parcel_ask: bool,
    tobacco_asked: bool,
    lines: Vec<Line>,
    next_line: u32,
    paying: bool,
    point_card: Option<String>,
    required_age: Option<u8>,
    coupons: Vec<(u32, &'static Coupon)>,
    returned: Vec<(&'static str, bool)>,
    age_method: Option<AgeMethod>,
    verified_age: Option<u8>,
    /// 確認を済ませた年確の年齢（20・18 など）と、公的な身分証（免許証・マイナンバーカードなど）で確かめたか。
    /// 同じ年齢の年確商品があとから加わってもやり直さず、まだ確認していない年齢の年確商品が加わったときだけやり直す。
    /// ただし学生証など（店舗が任意で決めた年齢制限だけの年確）で確かめた年齢は、法令の年齢制限（酒・たばこ）の商品には使わない
    age_done: Vec<(u8, bool)>,
    /// スタッフが登録の途中で年齢確認を始めた
    age_early: bool,
    confiscated: Vec<(&'static str, u32)>,
    ff_collect: Vec<(&'static str, u32)>,
    /// 照合イベント（年確・FFのお渡し）が済んだ。スタッフが「次へ」で閉じるまで、
    /// レジカウンター側にお墨付き、売り場側に完了とお礼を出す
    passed: Option<Passed>,
    method: Option<PaymentMethod>,
    point_checked: bool,
    /// 「ポイントカードなし」を選んだ。確認は一度の取引で一度きりなので、
    /// 登録画面や決済選択に引き返しても再び尋ねない（カードはいつでも読める）
    point_declined: bool,
    inserted: Cash,
    inserted_at: u64,
    floor_turn: bool,
    prepaid: u32,
    prepaid_method: Option<PaymentMethod>,
    emoney_short: bool,
    emoney_partial: bool,
    emoney_partial_ok: bool,
    /// 販売個数の上限を超えて登録しようとした商品（明細に個数制限のフラグを出す。お会計は止めない）
    limit_hit: Vec<&'static str>,
    /// 何を登録しているか（お買い物・廃棄登録・FF鮮度管理）
    purpose: TxnPurpose,
}

/// クーポンの適用先（値引き額、税率、明細の番号）
type CouponTarget = (u32, u32, u32);

impl Txn {
    /// クーポンの適用先。クーポンは一番近くの対象商品に付く：クーポンより前に登録した対象商品の明細のうち
    /// 一番新しいもの、なければクーポンより後に登録した一番古いもの（明細の数量の数までクーポンが効く）。
    /// あとから読んだ商品が付いているクーポンを奪うことはない。適用先は（値引き額、税率、明細の番号）
    fn coupon_uses(&self) -> Vec<(u32, &'static Coupon, Option<CouponTarget>)> {
        let mut used: Vec<(u32, u32)> = vec![];
        self.coupons
            .iter()
            .map(|&(id, c)| {
                let free = |l: &&Line| {
                    l.code == c.target
                        && l.kind == LineKind::Item
                        && used.iter().find(|(i, _)| *i == l.id).map_or(0, |e| e.1) < l.qty
                };
                let before = self
                    .lines
                    .iter()
                    .filter(free)
                    .filter(|l| l.id < id)
                    .max_by_key(|l| l.id);
                let line = before.or_else(|| {
                    self.lines
                        .iter()
                        .filter(free)
                        .filter(|l| l.id > id)
                        .min_by_key(|l| l.id)
                });
                let Some(l) = line else {
                    return (id, c, None);
                };
                match used.iter_mut().find(|(i, _)| *i == l.id) {
                    Some(e) => e.1 += 1,
                    None => used.push((l.id, 1)),
                }
                (id, c, Some((c.discount(l.unit_price), l.rate_bp, l.id)))
            })
            .collect()
    }

    fn discount_of(&self, rate: Option<u32>) -> u32 {
        self.coupon_uses()
            .iter()
            .filter_map(|(_, _, u)| *u)
            .filter(|(_, t, _)| rate.is_none_or(|r| r == *t))
            .map(|(yen, _, _)| yen)
            .sum()
    }

    fn total(&self) -> u32 {
        let gross: u32 = self.lines.iter().map(Line::amount).sum();
        gross.saturating_sub(self.discount_of(None))
    }

    fn due(&self) -> u32 {
        self.total().saturating_sub(self.prepaid)
    }

    fn cash_only(&self) -> u32 {
        self.lines
            .iter()
            .filter(|l| l.cash_only)
            .map(Line::amount)
            .sum()
    }

    fn cashless_due(&self) -> u32 {
        self.due().saturating_sub(self.cash_only())
    }

    /// ポイント付与・利用の対象になる金額：付与対象の商品の小計から、その商品へのクーポンの値引きを引いたもの。
    /// 付与対象外の商品（荷物・公共料金・チケット・切手・たばこ）にはポイントを付けず、ポイントを充てることもできない
    fn point_eligible(&self) -> u32 {
        let gross: u32 = self
            .lines
            .iter()
            .filter(|l| l.earns_points())
            .map(Line::amount)
            .sum();
        let discount: u32 = self
            .coupon_uses()
            .iter()
            .filter_map(|(_, _, u)| *u)
            .filter(|(_, _, line)| self.lines.iter().any(|l| l.id == *line && l.earns_points()))
            .map(|(yen, _, _)| yen)
            .sum();
        gross.saturating_sub(discount)
    }

    fn has_point_goods(&self) -> bool {
        self.lines.iter().any(Line::earns_points)
    }

    /// ポイントで払った分（ポイント）
    fn points_used(&self) -> u32 {
        if self.prepaid_method == Some(PaymentMethod::Points) {
            self.prepaid
        } else {
            0
        }
    }

    /// ポイントを充てられる金額（残高は見ない）
    fn points_due(&self) -> u32 {
        if self.prepaid > 0 {
            return 0;
        }
        self.point_eligible().min(self.due())
    }

    /// このお会計で付与するポイント。ポイントで払った分には付けない
    fn points_to_earn(&self) -> u32 {
        if self.point_card.is_none() {
            return 0;
        }
        self.point_eligible().saturating_sub(self.points_used()) / YEN_PER_POINT
    }

    fn method_refusal(&self, m: PaymentMethod) -> Option<&'static str> {
        match m {
            PaymentMethod::Cash => None,
            PaymentMethod::Points if self.points_due() == 0 => Some(NO_POINTS),
            PaymentMethod::Points => None,
            _ if self.cashless_due() == 0 => Some(CASH_ONLY),
            PaymentMethod::Qr | PaymentMethod::Credit if self.cash_only() > 0 => Some(NO_CASH_MIX),
            _ => None,
        }
    }

    fn taxes(&self, rates: &[u32], rounding: Rounding) -> Vec<TaxTotal> {
        let mut all: Vec<u32> = rates
            .iter()
            .copied()
            .chain(self.lines.iter().map(|l| l.rate_bp).filter(|r| *r > 0))
            .collect();
        all.sort_unstable();
        all.dedup();
        all.into_iter()
            .map(|rate_bp| {
                let base = self
                    .lines
                    .iter()
                    .filter(|l| l.rate_bp == rate_bp)
                    .map(Line::amount)
                    .sum::<u32>()
                    .saturating_sub(self.discount_of(Some(rate_bp)));
                TaxTotal {
                    rate_bp,
                    rate: tax::rate_label(rate_bp),
                    base,
                    tax: tax::included_tax(base, rate_bp, rounding),
                }
            })
            .collect()
    }

    fn any_ff(&self, s: FfState) -> bool {
        self.lines
            .iter()
            .any(|l| matches!(l.kind, LineKind::Ff { state } if state == s))
    }

    /// スタッフのお渡し照合を待つ明細がある（FF の「お渡し前」と仮登録のたばこ）
    fn handover_waiting(&self) -> bool {
        self.any_ff(FfState::Waiting) || self.lines.iter().any(Line::is_shelf)
    }

    fn service_pending(&self) -> bool {
        self.lines
            .iter()
            .any(|l| matches!(l.kind, LineKind::Service { done: false, .. }))
    }

    /// セルフ操作モードで現金のみの商品のためにスタッフを呼ぶときの呼び出し内容
    fn cash_only_label(&self) -> String {
        let mut names: Vec<&str> = vec![];
        for l in self.lines.iter().filter(|l| l.cash_only) {
            let n = if l.tickets() > 0 {
                "チケット"
            } else {
                l.name
            };
            if !names.contains(&n) {
                names.push(n);
            }
        }
        names.join("・")
    }

    /// 取引金額が0円（着払いの荷物だけ、クーポンで0円になったなど）。決済手段を選ぶ必要がない
    fn free(&self) -> bool {
        !self.lines.is_empty() && self.total() == 0 && self.prepaid == 0
    }

    /// 0円の取引で、会計に進んで年齢確認なども済んだ：決済手段を選ばずにそのまま取引を終えてよい
    fn free_settle_ready(&self) -> bool {
        self.paying
            && self.free()
            && !self.age_choice_pending()
            && !self.id_pending()
            && !self.coupon_unmatched()
    }

    fn bill_slips(&self) -> u32 {
        self.lines.iter().filter(|l| l.is_bill()).count() as u32
    }

    fn bill_unchecked(&self) -> bool {
        self.lines.iter().any(|l| {
            l.is_bill()
                && matches!(
                    l.kind,
                    LineKind::Service {
                        confirm_pending: true,
                        ..
                    }
                )
        })
    }

    fn needs_stamp(l: &Line) -> bool {
        l.is_bill() && line_stamp(l) > 0
    }

    fn has_stamps(&self) -> bool {
        self.lines.iter().any(Self::needs_stamp)
    }

    fn stamp_pending(&self) -> bool {
        self.lines
            .iter()
            .any(|l| Self::needs_stamp(l) && !l.stamped)
    }

    fn bill_rows(&self) -> Vec<BillRow> {
        self.lines
            .iter()
            .filter(|l| l.is_bill())
            .map(|l| BillRow {
                line_id: l.id,
                code: l.code,
                name: l.name,
                amount: l.amount(),
                slip_no: l.slip_no.clone().unwrap_or_default(),
                checked: !matches!(
                    l.kind,
                    LineKind::Service {
                        confirm_pending: true,
                        ..
                    }
                ),
                stamp: line_stamp(l),
                stamped: l.stamped,
            })
            .collect()
    }

    fn age_cleared(&self) -> bool {
        match (self.required_age, self.verified_age) {
            (None, _) => true,
            (Some(need), Some(ok)) => ok >= need,
            _ => false,
        }
    }

    fn age_choice_pending(&self) -> bool {
        (self.paying || self.age_early) && !self.age_cleared() && self.age_method.is_none()
    }

    fn id_pending(&self) -> bool {
        (self.paying || self.age_early)
            && !self.age_cleared()
            && self.age_method == Some(AgeMethod::Id)
    }

    /// 明細の年確：求める年齢と、法令の年齢制限（公的な身分証が要る）か
    fn line_needs(&self, rules: &AgeRules) -> Vec<(u8, bool)> {
        let mut needs: Vec<(u8, bool)> = self
            .lines
            .iter()
            .filter(|l| !l.is_shelf())
            .filter_map(|l| {
                rules
                    .age_for(l.code, l.category)
                    .map(|a| (a, rules.legal_age_for(l.code, l.category).is_some()))
            })
            .collect();
        needs.sort_unstable();
        needs.dedup();
        needs
    }

    /// その年齢を確認済みか。法令の年齢制限には公的な身分証での確認（またはスタッフの判断での省略）が要る
    fn age_is_done(&self, age: u8, legal: bool) -> bool {
        self.age_done
            .iter()
            .any(|&(a, official)| a == age && (official || !legal))
    }

    /// 確認を済ませた年齢に、いま明細にある年確の年齢を加える。official＝公的な身分証で確かめた（または省略した）
    fn mark_ages_done(&mut self, rules: &AgeRules, official: bool) {
        for (a, _) in self.line_needs(rules) {
            match self.age_done.iter_mut().find(|(d, _)| *d == a) {
                Some(e) => e.1 |= official,
                None => self.age_done.push((a, official)),
            }
        }
    }

    fn unmet_ages(&self, rules: &AgeRules) -> Vec<(u8, bool)> {
        self.line_needs(rules)
            .into_iter()
            .filter(|&(a, legal)| !self.age_is_done(a, legal))
            .collect()
    }

    /// 求める年齢：まだ確認していない年齢があればそのうち最も高いもの、なければ明細の最も高いもの
    fn age_to_check(&self, rules: &AgeRules) -> Option<u8> {
        self.unmet_ages(rules)
            .into_iter()
            .map(|(a, _)| a)
            .max()
            .or_else(|| self.max_age(rules))
    }

    fn max_age(&self, rules: &AgeRules) -> Option<u8> {
        self.lines
            .iter()
            .filter(|l| !l.is_shelf())
            .filter_map(|l| rules.age_for(l.code, l.category))
            .max()
    }

    fn age_unchecked(&self, rules: &AgeRules) -> bool {
        !self.unmet_ages(rules).is_empty()
    }

    /// まだ確認していない年確商品に法令の年齢制限（酒・たばこ）があるか。あれば免許証・マイナンバーカード、
    /// 店舗が任意で決めた年齢制限だけなら学生証など顔写真付きの身分証も認める（デジタル身分証は不可）。
    /// 学生証で確かめた年齢と同じ年齢の法令の商品（ライターのあとのたばこ）が加わっても、公的な身分証でやり直す
    fn age_official_id(&self, rules: &AgeRules) -> bool {
        self.unmet_ages(rules).iter().any(|&(_, legal)| legal)
    }

    fn line_age_checked(&self, age: Option<u8>, legal: bool) -> bool {
        age.is_some_and(|a| self.age_is_done(a, legal))
    }

    fn coupon_unmatched(&self) -> bool {
        self.coupon_uses().iter().any(|(_, _, u)| u.is_none())
    }

    fn item_count(&self) -> u32 {
        self.lines.iter().map(|l| l.qty).sum()
    }

    /// その商品の点数。仮登録のたばこに読み取ったまま本登録を待つ分も数える（個数制限）
    fn qty_of(&self, code: &str) -> u32 {
        let lines: u32 = self
            .lines
            .iter()
            .filter(|l| l.code == code)
            .map(|l| l.qty)
            .sum();
        let read = self
            .lines
            .iter()
            .flat_map(|l| &l.shelf_read)
            .filter(|c| **c == code)
            .count();
        lines + read as u32
    }

    fn push(&mut self, p: &'static Product, qty: u32, kind: LineKind, tax: (String, u32)) {
        self.next_line += 1;
        let touched = self.next_line;
        if let Some(l) = self.lines.iter_mut().max_by_key(|l| l.touched).filter(|l| {
            // 日配食品は一点ずつ販売期限が違うので、続けて読んでもまとめず一行ずつ（期限切れの一点を見分ける）
            l.code == p.code
                && l.kind == kind
                && !matches!(kind, LineKind::Service { .. })
                && !p.fresh
        }) {
            l.qty += qty;
            l.touched = touched;
            return;
        }
        self.lines.push(Line {
            id: touched,
            touched,
            code: p.code,
            name: p.name,
            unit_price: p.price,
            qty,
            ff_base: 0,
            tax: tax.0,
            rate_bp: tax.1,
            category: p.category,
            cash_only: p.cash_only,
            kind,
            slip_no: None,
            stamped: false,
            parcel: p.parcel_send.then(|| Parcel {
                collect: p.parcel_collect,
                multi: p.parcel_multi,
                continued: false,
                ..Parcel::default()
            }),
            pickup: None,
            shelf_read: Vec::new(),
        });
    }
}

/// 非常事態モードの解除で出すレシートの中身
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct EmergencyLog {
    pub started_at: u64,
    pub ended_at: u64,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Receipt {
    pub no: u32,
    pub at: u64,
    pub total: u32,
    pub method: &'static str,
    pub paid: u32,
    pub change: Cash,
    pub change_total: u32,
    pub items: u32,
    pub point_card: Option<String>,
    /// 付与したポイント（付与対象の金額 200円につき1ポイント）
    pub points: u32,
    /// 支払いに使ったポイント
    pub points_used: u32,
    /// 付与・利用のあとのポイント残高（カードを読んでいなければなし）
    pub point_balance: Option<u32>,
}

/// 通常のお買い物でレシート（金銭の受取書）に収入印紙が要るとき。
/// 税抜の受取金額が 5 万円以上で、クレジットカード払いでないとき
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReceiptStamp {
    pub stamp: u32,
    /// 印紙税の判定に使う税抜の金額
    pub base: u32,
}

/// 保留した取引。保留できるのは一件だけで、担当スタッフも取引と一緒に脇に置く
#[derive(Clone, Debug)]
struct OnHold {
    txn: Txn,
    owner: Option<&'static auth::StaffAccount>,
    /// 保留のあと、割り込みの取引が始まった。それが終わると保留した取引に戻る
    interrupted: bool,
}

#[derive(Clone, Copy, Debug)]
struct StaffSession {
    account: &'static auth::StaffAccount,
}

#[derive(Clone, Debug)]
struct Register {
    id: u8,
    mode: Mode,
    staff: Option<StaffSession>,
    /// 今の取引の担当スタッフ。取引中にスタッフがログインしていた時点で決まり、取引が終わるまで変わらない。
    /// 担当が決まった取引には、ほかのスタッフはログインできない（ログアウトしたあとも）。取引が終わると担当はログアウトし、
    /// レジはセルフ操作モードに戻る（取引ごとにログインし直す）
    owner: Option<&'static auth::StaffAccount>,
    /// 担当のいる取引を終えて、後始末を待っている
    closing: bool,
    txn: Txn,
    /// 保留した取引（スタッフ操作モードだけ、一件まで）
    on_hold: Option<OnHold>,
    drawer: Drawer,
    last_receipt: Option<Receipt>,
    bill_handover: Option<u32>,
    /// 宅配便の決済が済んで、お客様控えの伝票をお渡しする枚数（複数口は何個口でも1枚）
    parcel_handover: Option<u32>,
    pickup_handover: Option<String>,
    receipt_stamp: Option<ReceiptStamp>,
    /// 決済が済んだチケット。発券の順番が来たら、お渡し照合を待つ（全部合うと空になる）
    ticket_handover: Vec<TicketRow>,
    /// 発券の列（Store.ticket_queue）の先頭に来て、チケットを発券した
    tickets_issued: bool,
    /// チケットのお釣り。お渡しの確認が済むまで出金ボックスに出さずに留めておく
    held_change: Cash,
    /// お客様が入力した受け取り枚数（まだなら None）
    tickets_received: Option<u32>,
    /// スタッフが入力したお渡し枚数（まだなら None）。両方が発券枚数と一致してお渡し完了
    tickets_handed: Option<u32>,
    last_op: u64,
    outlet: Cash,
    outlet_since: Option<u64>,
    /// 無操作のカウントダウンを止めた時刻。出金ボックスにお金があるあいだと、そのレジに呼び出しがあるあいだは数えない。
    /// 止めた理由がすべてなくなったら、止まっていた時間だけ last_op を進めて続きから数える（B-5）
    idle_hold: Option<u64>,
    /// レジカウンター側の最後の操作（スタッフ操作モードで売り場側の操作を数えない規則の時計）
    last_counter_op: u64,
    menu: Option<Menu>,
    paused: bool,
    touch: Option<(Side, u64)>,
    pressing: bool,
    emoney: Option<EmoneyTask>,
    /// 呼び鈴が鳴らされた時刻（非常事態モードの判定用、直近 EMERGENCY_WINDOW_MS 分だけ持つ）
    press_log: Vec<u64>,
    /// 呼び鈴を押し始めた時刻（押している間だけ）。鳴らしっぱなしの判定用
    press_since: Option<u64>,
    /// 非常事態モード（旧 エマージェンシーモード）に入った時刻。一度入ったら、レジカウンター側の「解除」が押されるまで続く。
    /// 押すのは誰でもよい（駆け付けた警察官・救急隊も）。ログインだけでは解除しない
    emergency: Option<u64>,
    /// 直前に解除した非常事態モードの（発動時刻, 解除時刻）。解除と同時にこの二つを印字したレシートを出し、
    /// レジカウンター側に EMERGENCY_LOG_MS のあいだ案内する
    emergency_log: Option<(u64, u64)>,
}

impl Register {
    /// セルフ操作モードでスタッフがログインしないまま、呼び鈴が EMERGENCY_WINDOW_MS 以上鳴らしっぱなし（押しっ放し）、
    /// または EMERGENCY_WINDOW_MS 以内に EMERGENCY_PRESSES 回以上鳴らされた（連打）。
    /// 応答のなかった時間では決めない：お客様が自己解決してスタッフがログインしなかっただけの呼び出しで誤って発動するため。
    /// 呼び鈴が届いているかどうかは問わない（不通でも、スタッフが応答しない状況には違いない）
    fn emergency_due(&self, now: u64) -> bool {
        let held = self
            .press_since
            .is_some_and(|t0| now.saturating_sub(t0) >= EMERGENCY_WINDOW_MS);
        let rung = self
            .press_log
            .iter()
            .filter(|&&t| now.saturating_sub(t) < EMERGENCY_WINDOW_MS)
            .count()
            >= EMERGENCY_PRESSES;
        self.mode == Mode::SelfOperated && self.staff.is_none() && (held || rung)
    }

    /// 今の取引の状態から、スタッフの対応が要る呼び出し（B-3）。出来事で立てるのではなく状態から導くので、
    /// ログインで呼び出しが片付いたあと対応せずにログアウトしても、取引に残っていれば立ち直る。
    /// ボタンで立てる呼び出し（ベル・FF・金券・その他・たばこ）は出来事のまま
    fn required_calls(&self) -> Vec<(CallKind, String)> {
        if self.staff_state() == StaffState::Ready || self.paused {
            return vec![];
        }
        let t = &self.txn;
        let mut out = vec![];
        if let Some(l) = t.lines.iter().find(|l| l.is_expired()) {
            out.push((CallKind::Expired, l.name.to_string()));
        }
        if let Some(l) = t
            .lines
            .iter()
            .find(|l| matches!(l.kind, LineKind::Service { done: false, .. }))
        {
            out.push((CallKind::Service, l.name.to_string()));
        }
        if let Some(l) = t.lines.iter().find(|l| {
            l.kind
                == LineKind::Ff {
                    state: FfState::Waiting,
                }
        }) {
            out.push((CallKind::FastFood, l.name.to_string()));
        }
        if t.paying {
            let slips = t.bill_slips();
            if slips > 0 {
                out.push((CallKind::Bill, format!("{slips}枚")));
            }
            if !t.age_cleared() {
                out.push((
                    CallKind::AgeCheck,
                    format!("{}歳以上", t.required_age.unwrap_or(0)),
                ));
            }
            if slips == 0 && t.cash_only() > 0 {
                out.push((CallKind::CashOnly, t.cash_only_label()));
            } else if slips == 0 && t.method == Some(PaymentMethod::Cash) {
                out.push((CallKind::CashOnly, crate::calls::CASH_CHOSEN.to_string()));
            }
        }
        if self.receipt_stamp.is_some() {
            out.push((CallKind::ReceiptStamp, "レシート".to_string()));
        }
        out
    }

    fn sync_mode(&mut self) {
        if self.staff_state() != StaffState::Ready {
            self.menu = None;
            if self.txn.age_early {
                self.txn.age_early = false;
                self.txn.age_method = None;
            }
        }
        // 廃棄登録・FF鮮度管理は店舗メニューの中だけ。メニューが閉じたら（ログアウト・無操作など）登録しかけた明細ごと捨てる
        if self.menu.is_none() && self.txn.purpose != TxnPurpose::Sale {
            self.txn = Txn::default();
        }
        self.mode = if self.staff.is_some() {
            Mode::StaffOperated
        } else {
            Mode::SelfOperated
        };
    }

    fn change_timers(&self) -> (u64, u64) {
        if self.mode == Mode::StaffOperated {
            (STAFF_OP_CHANGE_REMIND_MS, STAFF_OP_CHANGE_CALL_MS)
        } else {
            (CHANGE_REMIND_MS, CHANGE_CALL_MS)
        }
    }

    fn idle(&self) -> bool {
        self.txn.lines.is_empty()
            && self.txn.coupons.is_empty()
            && !self.txn.paying
            && self.emoney.is_none()
    }

    fn hold_idle_countdown(&mut self, held: bool, now: u64) {
        if held {
            self.idle_hold.get_or_insert(now);
        } else if let Some(since) = self.idle_hold.take() {
            self.last_op = (self.last_op + now.saturating_sub(since)).min(now);
            self.last_counter_op = (self.last_counter_op + now.saturating_sub(since)).min(now);
        }
    }

    /// 無操作の時計の起点。スタッフ操作モードはレジカウンター側の操作だけを数える（仕様 12.2）
    fn idle_since(&self) -> u64 {
        if self.mode == Mode::StaffOperated {
            self.last_counter_op
        } else {
            self.last_op
        }
    }

    fn idle_revert_in(&self, now: u64, limit: u64) -> u64 {
        let since = self.idle_since();
        let counted_until = self.idle_hold.unwrap_or(now).max(since);
        limit.saturating_sub(counted_until - since)
    }

    /// 取引の中身がある（明細・クーポン・会計中・電子マネーの手続き・ポイントカード）
    fn busy(&self) -> bool {
        !self.idle() || self.txn.point_card.is_some()
    }

    /// 決済後のお渡し（払込票・控え伝票・荷物・収入印紙・チケット）が残っている
    fn handover_pending(&self) -> bool {
        self.bill_handover.is_some()
            || self.parcel_handover.is_some()
            || self.pickup_handover.is_some()
            || self.receipt_stamp.is_some()
            || !self.ticket_handover.is_empty()
            || self.held_change.total() > 0
    }

    /// 取引中：取引の中身があるあいだと、終えた取引の後始末（お渡し・お釣り・「ありがとうございました」）が済むまで
    fn in_txn(&self) -> bool {
        self.busy()
            || (self.closing
                && (self.handover_pending()
                    || self.last_receipt.is_some()
                    || self.outlet.total() > 0))
    }

    /// 取引中にログインしているスタッフを担当にする。担当のいる取引を終えたら、後始末が済んだところで担当をログアウトさせ、
    /// セルフ操作モードに戻す。後始末の途中で次の取引が始まったときも、そこでログアウトさせる（次の取引は改めてログインする）
    fn sync_owner(&mut self) {
        let busy = self.busy();
        let in_txn = self.in_txn();
        let staff = self.staff.map(|s| s.account.id);
        if let Some(h) = &mut self.on_hold {
            h.interrupted |= busy;
            // 割り込みの取引が後始末まで済んだ、または割り込む前に担当がログアウトした（休止も）ら、保留した取引に戻る
            if !in_txn && (h.interrupted || staff != h.owner.map(|o| o.id)) {
                self.resume_held();
            }
        }
        if self.closing && (self.busy() || !self.in_txn()) {
            self.closing = false;
            if self.owner.take().is_some() {
                self.staff = None;
            }
        }
        if self.busy() {
            if self.owner.is_none() {
                self.owner = self.staff.map(|s| s.account);
            }
        } else if !self.closing {
            self.owner = None;
        }
        self.sync_mode();
    }

    /// 保留した取引に戻る。担当も保留したときのスタッフに戻す（ログインしているスタッフはそのまま）
    fn resume_held(&mut self) {
        if let Some(h) = self.on_hold.take() {
            self.closing = false;
            self.txn = h.txn;
            self.owner = h.owner;
        }
    }

    /// 保留できるか：スタッフ操作モードの商品登録の画面で、お支払い（公共料金など）・宅配便・チケットを含まない取引を一件だけ
    fn hold_refusal(&self) -> Option<&'static str> {
        let t = &self.txn;
        if self.staff.is_none() || self.mode != Mode::StaffOperated {
            return Some(HOLD_STAFF_ONLY);
        }
        if self.on_hold.is_some() {
            return Some(HOLD_ONE);
        }
        if t.lines.is_empty() {
            return Some(HOLD_NOTHING);
        }
        if t.paying || self.emoney.is_some() || self.menu.is_some() || t.passed.is_some() {
            return Some(HOLD_REGISTERING);
        }
        if t.lines.iter().any(Line::is_bill) {
            return Some(HOLD_BILL);
        }
        if t.lines.iter().any(|l| l.is_parcel() || l.is_pickup()) {
            return Some(HOLD_PARCEL);
        }
        if t.lines.iter().any(|l| l.tickets() > 0) {
            return Some(HOLD_TICKET);
        }
        None
    }

    /// 取引を終えた（決済・取引中止・荷物が見つからないお受け取り・電子マネーのチャージ）
    fn end_txn(&mut self) {
        self.closing = self.owner.is_some();
    }

    fn staff_state(&self) -> StaffState {
        match self.staff {
            None => StaffState::Absent,
            Some(_) => StaffState::Ready,
        }
    }

    fn context(&self, rules: &AgeRules) -> Context {
        let t = &self.txn;
        // 廃棄登録・FF鮮度管理には、年齢確認・販売期限切れの回収など販売の決まりを効かせない
        let sale = t.purpose == TxnPurpose::Sale;
        Context {
            mode: self.mode,
            phase: if t.paying {
                Phase::Paying
            } else {
                Phase::Registering
            },
            staff: self.staff_state(),
            has_lines: !t.lines.is_empty(),
            age_choice_pending: t.age_choice_pending(),
            id_pending: t.id_pending(),
            age_unchecked: sale && t.age_unchecked(rules),
            age_early: t.age_early,
            handover_waiting: t.handover_waiting(),
            has_handover: t
                .lines
                .iter()
                .any(|l| matches!(l.kind, LineKind::Ff { .. } | LineKind::Shelf { .. })),
            service_pending: t.service_pending(),
            parcel_ask: t.parcel_ask,
            has_bills: t.bill_slips() > 0,
            bill_unchecked: t.bill_unchecked(),
            has_stamps: t.has_stamps(),
            stamp_pending: t.stamp_pending(),
            expired: sale && t.lines.iter().any(Line::is_expired),
            bill_handover: self.bill_handover.is_some() || self.parcel_handover.is_some(),
            receipt_stamp: self.receipt_stamp.is_some(),
            ticket_handover: self.tickets_issued && !self.ticket_handover.is_empty(),
            point_pending: t.paying
                && !t.point_checked
                && !(t.age_choice_pending() || t.id_pending()),
            has_coupons: !t.coupons.is_empty(),
            has_point_card: t.point_card.is_some(),
            coupon_unmatched: t.paying && t.coupon_unmatched(),
            method: t.method,
            floor_turn: t.floor_turn,
            menu_open: self.menu.is_some(),
            touching: self.touch.map(|(side, _)| side),
            items_full: t.item_count() >= MAX_ITEMS,
            emoney_short: t.emoney_short || t.emoney_partial,
            cash_only_goods: t.cash_only() > 0,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AuditEntry {
    pub at: u64,
    pub register: u8,
    pub staff: &'static str,
    pub operation: &'static str,
    pub amount: u32,
    pub result: String,
}

pub struct Store {
    now: u64,
    rng: Rng,
    registers: Vec<Register>,
    bells: Vec<Bell>,
    calls: Calls,
    age_rules: AgeRules,
    tax: TaxSettings,
    auth: Authenticator,
    /// 作り置きの FF（FF鮮度管理で登録した回ごと、古い順）。在庫の段階は、販売期限内の回の
    /// 作り置き数から売れた数・廃棄した数を差し引いた残りで決める
    ff_batches: Vec<FfBatch>,
    audit: Vec<AuditEntry>,
    bell_loss: u8,
    signal: BellSignal,
    seen_raised: u64,
    presses: u64,
    /// 呼び鈴が最後に鳴った時刻と、そのときの presses（応答のない呼び出しの鳴らし直し用、保存しない）
    rung_at: u64,
    rung_presses: u64,
    /// 最後の呼び出し（押された・新しい呼び出し）から鳴らし直した回数
    reminds: u8,
    receipts: u32,
    emoney_balance: u32,
    /// ポイントカードの番号ごとの残高（ポイント）
    point_balances: Vec<(String, u32)>,
    /// チケットの発券の列（先入れ先出し）。決済が済んだ順にレジ番号が並び、先頭のレジだけが発券する。
    /// 複数のレジで同時・僅差に申し込まれても、先のチケットの発券とお渡しが済むまで次は発券しない
    ticket_queue: VecDeque<u8>,
    /// 最後にレシートに出した両替の段取り（保存しない：紙のレシートなので、作り直したら出し直す）
    exchange: Option<PrintedPlan>,
    /// 試作：電子錠のロッカー（保存しない）
    locker: Vec<locker::Slot>,
}

/// レシートに出した両替の段取り
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrintedPlan {
    /// レシートの番号（出し直すたびに増える）
    pub no: u32,
    pub at: u64,
    /// 出したレジ
    pub register: u8,
    /// 出したスタッフの番号
    pub staff: &'static str,
    pub plan: ExchangePlan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
enum AgeMethod {
    Skip,
    Id,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CouponView {
    pub id: u32,
    pub code: &'static str,
    pub name: &'static str,
    /// 対象商品の名前（適用先のないクーポンの行に「割引 50 サンドイッチ」「引換券 ソフトドリンク」と出す）
    pub target_name: &'static str,
    pub kind: catalog::CouponKind,
    /// 値引き額（引換券は対象商品 1 個の価格）。適用先がなければ None
    pub discount: Option<u32>,
    /// 適用先の明細。画面はクーポンの行を出さず、この明細に値引き・お引換えのフラグを立てる
    pub line_id: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ReturnedCoupon {
    pub name: &'static str,
    pub unmatched: bool,
}

/// 照合イベントの結果（済んだもの）。年確＝身分証の生年月日で確かめた年齢、FF＝すべてのお渡し数が一致
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Passed {
    Age {
        age: u8,
    },
    /// お渡し照合（FF のお渡し数・仮登録のたばこの本登録）がすべて済んだ
    Handover,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Confiscated {
    pub name: &'static str,
    pub qty: u32,
}

fn ymd(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim();
    let (y, m, d) = if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        (
            s[..4].parse().ok()?,
            s[4..6].parse().ok()?,
            s[6..].parse().ok()?,
        )
    } else {
        let mut it = s.split('-').map(|x| x.parse::<u32>().ok());
        let ymd = (it.next()??, it.next()??, it.next()??);
        if it.next().is_some() {
            return None;
        }
        ymd
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (y >= 1900 && (1..=days).contains(&d)).then_some((y, m, d))
}

pub fn age_on(birth: &str, today: &str) -> Result<u8, String> {
    let birth = birth.trim();
    if birth.len() != 8 || !birth.bytes().all(|b| b.is_ascii_digit()) {
        return Err("西暦8桁で入力してください".into());
    }
    let (by, bm, bd) = ymd(birth).ok_or("存在しない日付です")?;
    let (ty, tm, td) = ymd(today).ok_or("日付が正しくありません")?;
    if (by, bm, bd) > (ty, tm, td) {
        return Err("生年月日が今日より後です".into());
    }
    let age = ty - by - u32::from((tm, td) < (bm, bd));
    Ok(age.min(150) as u8)
}

fn counter_side() -> Side {
    Side::Counter
}

fn floor_side() -> Side {
    Side::Floor
}

/// 決済後の「ありがとうございました」の画面
pub const THANKS_MS: u64 = 3000;
/// 足りた状態で最後の投入からこの時間入れなければ、投入おわりとみなして決済する
pub const INSERT_DONE_MS: u64 = 30 * 1000;

/// 無操作で取引を中止し、セルフ操作モードに戻る
pub const IDLE_REVERT_MS: u64 = 5 * 60 * 1000;
/// 非常事態モード：セルフ操作モードでスタッフがログインしないまま、呼び鈴をこの時間以上鳴らしっぱなし（押しっ放し）にするか、
/// この時間以内に EMERGENCY_PRESSES 回以上鳴らす（連打）。常軌を逸した押し方で、悪戯であっても発動したこと自体が抑止力になる。
/// 実機もシミュレーターも同じ 3 分（連打なら待たずに確かめられる）
pub const EMERGENCY_WINDOW_MS: u64 = 3 * 60 * 1000;
/// 非常事態モード：EMERGENCY_WINDOW_MS 以内にこの回数以上、呼び鈴が鳴らされると発動する
pub const EMERGENCY_PRESSES: usize = 30;
/// 非常事態モードの解除のあと、レジカウンター側に「レシートを出力しました」と発動・解除時刻を出しておく時間
pub const EMERGENCY_LOG_MS: u64 = 10_000;

/// 応答のない呼び出しがあるあいだ、最後に鳴ってからこの間隔で呼び鈴を鳴らし直す
pub const BELL_REMIND_MS: u64 = 30 * 1000;
/// 鳴らし直しは、呼び出し（押されたとき・新しい呼び出し）ごとに最大この回数まで。
/// 鳴り続けるとレジ台数が増えたときの騒音になり、繰り返される音に人は鈍くなって、かえって呼び出しに気づきにくくなるため
pub const BELL_REMINDS: u8 = 3;

/// セルフ操作モードで出金ボックスにお金が残ったまま、売り場側に「釣り銭が残っています」を出すまで
pub const CHANGE_REMIND_MS: u64 = 60 * 1000;
/// セルフ操作モードで出金ボックスにお金が残ったまま、釣銭忘れの呼び出しをかけるまで
pub const CHANGE_CALL_MS: u64 = 2 * 60 * 1000;
/// スタッフ操作モードで「釣り銭が残っています」を出すまで
pub const STAFF_OP_CHANGE_REMIND_MS: u64 = 30 * 1000;
/// スタッフ操作モードで釣銭忘れの呼び出しをかけるまで
pub const STAFF_OP_CHANGE_CALL_MS: u64 = 60 * 1000;
/// 呼び出しの音量の最小（最も長く待たせている呼び出しの放置時間で 1 まで大きくなる）
pub const RING_MIN: f32 = 0.25;
/// 呼び出しの音量が最大になる放置時間
pub const RING_FULL_MS: u64 = 60 * 1000;

pub fn ring_volume(waiting_ms: u64) -> f32 {
    let t = waiting_ms.min(RING_FULL_MS) as f32 / RING_FULL_MS as f32;
    RING_MIN + (1.0 - RING_MIN) * t
}

impl Register {
    fn new(id: u8) -> Register {
        Register {
            id,
            mode: Mode::SelfOperated,
            staff: None,
            owner: None,
            closing: false,
            on_hold: None,
            txn: Txn::default(),
            drawer: Drawer::for_register(id),
            last_receipt: None,
            bill_handover: None,
            parcel_handover: None,
            ticket_handover: vec![],
            tickets_issued: false,
            held_change: Cash::default(),
            tickets_received: None,
            tickets_handed: None,
            pickup_handover: None,
            receipt_stamp: None,
            last_op: 0,
            outlet: Cash::default(),
            outlet_since: None,
            idle_hold: None,
            last_counter_op: 0,
            menu: None,
            paused: false,
            touch: None,
            pressing: false,
            emoney: None,
            press_log: vec![],
            press_since: None,
            emergency: None,
            emergency_log: None,
        }
    }
}

impl Store {
    pub fn new(seed: u64, registers: u8, bells: u8) -> Store {
        let registers = registers.clamp(1, MAX_REGISTERS);
        let bells = bells.clamp(1, MAX_BELLS);
        let regs = (1..=registers).map(Register::new).collect();
        Store {
            now: 0,
            rng: Rng::new(seed),
            registers: regs,
            bells: {
                let mut v: Vec<Bell> = vec![];
                for i in 0..bells {
                    let kind = initial_bell(i);
                    let nth = v.iter().filter(|m| m.kind == kind).count() + 1;
                    v.push(Bell::new(kind, &kind.name(nth)));
                }
                v
            },
            calls: Calls::default(),
            age_rules: AgeRules::default(),
            tax: TaxSettings::default(),
            auth: Authenticator::default(),
            // 最初の在庫は、起動した時点で作り置きした回として持つ（販売期限もそこから数える）
            ff_batches: INITIAL_FF_STOCK
                .iter()
                .filter(|&&(_, n)| n > 0)
                .filter_map(|&(code, n)| {
                    Some(FfBatch {
                        code,
                        made: n,
                        left: n,
                        made_at: 0,
                        sell_by: catalog::ff_sell_by_ms(code)?,
                    })
                })
                .collect(),
            audit: vec![],
            bell_loss: 0,
            signal: BellSignal::default(),
            seen_raised: 0,
            presses: 0,
            rung_at: 0,
            rung_presses: 0,
            reminds: 0,
            receipts: 0,
            emoney_balance: EMONEY_INITIAL,
            point_balances: initial_point_balances(),
            ticket_queue: VecDeque::new(),
            exchange: None,
            locker: locker::initial(),
        }
    }

    pub fn now(&self) -> u64 {
        self.now
    }

    pub fn tick(&mut self, now: u64) {
        self.now = self.now.max(now);
        let now = self.now;
        for r in &mut self.registers {
            if r.touch.is_some_and(|(_, until)| until <= now) {
                r.touch = None;
            }
            if r.outlet.total() == 0
                && r.bill_handover.is_none()
                && r.parcel_handover.is_none()
                && r.ticket_handover.is_empty()
                && r.pickup_handover.is_none()
                && r.receipt_stamp.is_none()
                && r.last_receipt
                    .as_ref()
                    .is_some_and(|rc| rc.at + THANKS_MS <= now)
            {
                r.last_receipt = None;
            }
            r.sync_owner();
        }
        let done_ids: Vec<u8> = self
            .registers
            .iter()
            .filter(|r| {
                let t = &r.txn;
                t.paying
                    && t.method == Some(PaymentMethod::Cash)
                    && r.emoney.is_none()
                    && t.inserted.total() > 0
                    && t.inserted.total() >= t.due()
                    && t.inserted_at + INSERT_DONE_MS <= now
            })
            .map(|r| r.id)
            .collect();
        for id in done_ids {
            let _ = self.finish_insert_auto(id);
        }
        if self.calls.raised > self.seen_raised {
            self.seen_raised = self.calls.raised;
            self.presses += 1;
        }
        // 応答のない呼び出しが残っていれば、最後に鳴ってから BELL_REMIND_MS ごとに BELL_REMINDS 回まで鳴らし直す
        if self.presses != self.rung_presses {
            self.rung_presses = self.presses;
            self.rung_at = now;
            self.reminds = 0;
        } else if !self.calls.open.is_empty()
            && self.reminds < BELL_REMINDS
            && now.saturating_sub(self.rung_at) >= BELL_REMIND_MS
        {
            self.reminds += 1;
            self.presses += 1;
            self.rung_presses = self.presses;
            self.rung_at = now;
        }
        let mut signal = self.signal;
        signal.held = self.registers.iter().filter(|r| r.pressing).count();
        signal.presses = self.presses;
        if signal != self.signal {
            signal.seq += 1;
            self.signal = signal;
            for m in &mut self.bells {
                m.kick();
            }
        }
        for m in self.bells.iter_mut().filter(|m| m.bell_on) {
            m.tick(now, self.signal, self.bell_loss, &mut self.rng);
        }
        for r in &mut self.registers {
            if r.emergency.is_none() && r.emergency_due(now) {
                r.emergency = Some(now);
            }
            if r.emergency_log
                .is_some_and(|(_, end)| end + EMERGENCY_LOG_MS <= now)
            {
                r.emergency_log = None;
            }
            if r.outlet.total() > 0 {
                let since = *r.outlet_since.get_or_insert(now);
                if now.saturating_sub(since) >= r.change_timers().1 {
                    self.calls.raise(
                        r.id,
                        CallKind::ChangeLeft,
                        now,
                        "排出口に釣り銭が残っています",
                    );
                }
            } else {
                r.outlet_since = None;
                self.calls.resolve(r.id, CallKind::ChangeLeft, now);
            }
        }
        self.raise_required_calls();
        self.hold_idle_countdowns();
        let due: Vec<u8> = self
            .registers
            .iter()
            .filter(|r| {
                (r.mode != Mode::SelfOperated || !r.idle())
                    && r.idle_hold.is_none()
                    && now.saturating_sub(r.idle_since()) >= IDLE_REVERT_MS
            })
            .map(|r| r.id)
            .collect();
        for id in due {
            if !self.reg(id).is_some_and(|r| r.idle()) {
                self.void_txn(id, now);
            }
            // 保留した取引も、無操作が続けば中止する
            if self.reg(id).is_some_and(|r| r.on_hold.is_some()) {
                if let Ok(r) = self.reg_mut(id) {
                    r.resume_held();
                }
                self.void_txn(id, now);
            }
            if let Ok(r) = self.reg_mut(id) {
                if r.mode != Mode::SelfOperated {
                    r.staff = None;
                    r.mode = Mode::SelfOperated;
                }
                r.owner = None;
                r.closing = false;
                r.menu = None;
                r.bill_handover = None;
                r.parcel_handover = None;
                r.pickup_handover = None;
                r.receipt_stamp = None;
                r.last_op = now;
                r.last_counter_op = now;
            }
        }
    }

    /// スタッフは最後にログインしたレジにいる（仕様 12.2）。同じスタッフがログインしたままのほかのレジのうち、
    /// 取引のない有人レジはすぐセルフ操作モードに戻す（誰もいない有人レジでお客様が立ち往生しないように）。
    /// 取引のある有人レジは、どう始まった取引でもスタッフ操作モードのまま：スタッフ操作モードが主役で、
    /// 取引の途中でお客様に押し戻すと、現金などで呼び直されてかえってスタッフの手間が増える
    fn release_empty_registers(&mut self, here: u8, staff: &str, now: u64) {
        for r in self.registers.iter_mut() {
            if r.id == here
                || r.mode != Mode::StaffOperated
                || !r.staff.as_ref().is_some_and(|s| s.account.id == staff)
            {
                continue;
            }
            if r.busy() || r.emoney.is_some() || r.on_hold.is_some() || r.handover_pending() {
                continue;
            }
            r.staff = None;
            r.menu = None;
            r.owner = None;
            r.closing = false;
            r.sync_mode();
            r.last_op = now;
            r.last_counter_op = now;
        }
    }

    fn void_txn(&mut self, register: u8, now: u64) -> u32 {
        let Some(r) = self.registers.iter_mut().find(|r| r.id == register) else {
            return 0;
        };
        // 廃棄登録・FF鮮度管理の取消しは明細を空にするだけで、店舗メニューの同じ画面に留まる（担当もログアウトしない）
        let purpose = r.txn.purpose;
        if purpose != TxnPurpose::Sale && r.menu.is_some() {
            r.txn = Txn {
                purpose,
                ..Txn::default()
            };
            return 0;
        }
        r.menu = None;
        r.end_txn();
        let txn = std::mem::take(&mut r.txn);
        r.outlet.merge(&txn.inserted);
        let mut back = txn.inserted.total();
        if let Some(EmoneyTask::Charge { inserted }) = r.emoney.take() {
            back += inserted.total();
            r.outlet.merge(&inserted);
        }
        r.emoney = None;
        if txn.prepaid_method == Some(PaymentMethod::Emoney) {
            self.emoney_balance += txn.prepaid;
        }
        if let Some(no) = &txn.point_card {
            let used = txn.points_used();
            self.add_points(no, used);
        }
        for l in &txn.lines {
            if l.kind
                == (LineKind::Ff {
                    state: FfState::Waiting,
                })
            {
                self.restock(l.code, l.qty);
            }
        }
        for k in [
            CallKind::AgeCheck,
            CallKind::FastFood,
            CallKind::Service,
            CallKind::Tobacco,
            CallKind::Voucher,
            CallKind::Bill,
            CallKind::Emoney,
            CallKind::CashOnly,
            CallKind::Expired,
        ] {
            self.calls.resolve(register, k, now);
        }
        back
    }

    fn point_balance(&self, no: &str) -> u32 {
        self.point_balances
            .iter()
            .find(|(n, _)| n == no)
            .map_or(0, |e| e.1)
    }

    fn add_points(&mut self, no: &str, points: u32) {
        match self.point_balances.iter_mut().find(|(n, _)| n == no) {
            Some(e) => e.1 += points,
            None => self.point_balances.push((no.to_string(), points)),
        }
    }

    fn take_points(&mut self, no: &str, points: u32) {
        if let Some(e) = self.point_balances.iter_mut().find(|(n, _)| n == no) {
            e.1 = e.1.saturating_sub(points);
        }
    }

    /// 読み取ったポイントカードの残高から want ポイントを、ポイントを使える商品の分を上限に充てる（1ポイント＝1円）。
    /// 足りない分や付与対象外の商品の分は、別の支払方法で払う
    fn use_points(&mut self, register: u8, want: u32) -> Result<Outcome, String> {
        let r = self.reg(register).ok_or("レジがありません")?;
        let Some(no) = r.txn.point_card.clone() else {
            return Err(NO_POINT_CARD.into());
        };
        let part = r.txn.points_due();
        if part == 0 {
            return Err(NO_POINTS.into());
        }
        let balance = self.point_balance(&no);
        if balance == 0 {
            let r = self.reg_mut(register)?;
            r.txn.method = None;
            return Err(NO_POINT_BALANCE.into());
        }
        let used = part.min(balance).min(want);
        if used == 0 {
            return Err("使うポイント数を入力してください".into());
        }
        let r = self.reg_mut(register)?;
        let due = r.txn.due();
        if used == due {
            self.take_points(&no, used);
            let out = self.settle(register, PaymentMethod::Points, due, Cash::default());
            if out.is_err() {
                self.add_points(&no, used);
            }
            return out;
        }
        r.txn.prepaid += used;
        r.txn.prepaid_method = Some(PaymentMethod::Points);
        let cash = r.txn.cashless_due() == 0;
        r.txn.method = cash.then_some(PaymentMethod::Cash);
        let rest = r.txn.due();
        self.take_points(&no, used);
        done(if cash {
            format!("ポイントで {used}円 お支払いしました\n残り {rest}円を現金でお支払いください")
        } else {
            format!(
                "ポイントで {used}円 お支払いしました\n残り {rest}円のお支払い方法を選んでください"
            )
        })
    }

    fn reg(&self, id: u8) -> Option<&Register> {
        self.registers.iter().find(|r| r.id == id)
    }

    fn reg_mut(&mut self, id: u8) -> Result<&mut Register, String> {
        self.registers
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("レジ{id}はありません"))
    }

    fn check_active(&self, register: u8, action: Action) -> Result<(), String> {
        let r = self
            .reg(register)
            .ok_or_else(|| format!("レジ{register}はありません"))?;
        let c = r.context(&self.age_rules);
        permitted(active_side(&c).unwrap_or(Side::Floor), action, &c).map_err(String::from)
    }

    fn check(&self, register: u8, side: Side, action: Action) -> Result<(), String> {
        let r = self
            .reg(register)
            .ok_or_else(|| format!("レジ{register}はありません"))?;
        permitted(side, action, &r.context(&self.age_rules)).map_err(String::from)
    }

    pub fn dispatch(&mut self, cmd: Command) -> Result<Outcome, String> {
        if let Some(id) = cmd.register() {
            let resume = match &cmd {
                Command::Scan { code, .. } => {
                    matches!(catalog::classify(code), Scanned::Staff(_))
                }
                Command::TakeOutlet { .. } => true,
                _ => false,
            };
            if !resume && self.reg(id).is_some_and(|r| r.paused) {
                return Err("このレジは休止中です（スタッフバーコードで再開）".into());
            }
        }
        if let Some(id) = cmd.register() {
            let now = self.now;
            // 解除のレシートの案内は、そのレジで次の操作があれば閉じる（待たせない）
            let keep_log = matches!(
                cmd,
                Command::EndEmergency { .. } | Command::ReleaseCall { .. }
            );
            let floor_op = match &cmd {
                Command::Scan { side, .. } => *side == Side::Floor,
                Command::Touch { side, .. } => *side == Some(Side::Floor),
                Command::TapEmoney { .. } => true,
                c => c.screen() == Some(Side::Floor),
            };
            if let Ok(r) = self.reg_mut(id) {
                r.last_op = now;
                if !floor_op {
                    r.last_counter_op = now;
                }
                if !keep_log {
                    r.emergency_log = None;
                }
            }
        }
        // 割り込みの取引の後始末の途中で次の商品を読んだら、それは保留していたお客様の商品：保留した取引に戻してから受け付ける
        let starts_txn = match &cmd {
            Command::Scan { code, .. } => !matches!(catalog::classify(code), Scanned::Staff(_)),
            Command::RegisterFf { .. } => true,
            _ => false,
        };
        if let (true, Some(id)) = (starts_txn, cmd.register()) {
            if let Ok(r) = self.reg_mut(id) {
                if r.closing && !r.busy() && r.on_hold.as_ref().is_some_and(|h| h.interrupted) {
                    r.resume_held();
                }
            }
        }
        let screen = cmd.screen().zip(cmd.register());
        let reg_id = cmd.register();
        let mut res = self.apply(cmd);
        // 取引金額が0円なら、会計に進んだ（年齢確認なども済んだ）時点で決済手段を選ばずに取引を終える
        if let (Ok(_), Some(id)) = (&res, reg_id) {
            if self.reg(id).is_some_and(|r| r.txn.free_settle_ready()) {
                res = self.settle(id, PaymentMethod::Cash, 0, Cash::default());
            }
        }
        if let (Ok(_), Some((side, id))) = (&res, screen) {
            let now = self.now;
            if let Ok(r) = self.reg_mut(id) {
                r.touch = Some((side, now + TOUCH_LOCK_MS));
            }
        }
        for r in &mut self.registers {
            r.sync_owner();
        }
        self.raise_required_calls();
        self.hold_idle_countdowns();
        res
    }

    /// 出金ボックスにお金があるか呼び出しがあるあいだ、無操作のカウントダウンを止める（B-5）。コマンドと tick のたびに行う。
    /// 店舗メニューを開いているあいだ（店舗処理モード）は無操作の仕組みの対象外（仕様 12.2、user 2026-12-02）
    fn hold_idle_countdowns(&mut self) {
        let now = self.now;
        for r in &mut self.registers {
            let held = r.outlet.total() > 0
                || r.menu.is_some()
                || self.calls.open.iter().any(|c| c.register == r.id);
            r.hold_idle_countdown(held, now);
        }
    }

    /// スタッフの対応が要るのに呼び出しが立っていないものを立てる（B-3）。コマンドと tick のたびに行う。
    /// 片付けるのは今までどおり、対応が済んだときの各コマンド
    fn raise_required_calls(&mut self) {
        let now = self.now;
        for r in &self.registers {
            for (kind, detail) in r.required_calls() {
                self.calls.raise(r.id, kind, now, detail);
            }
        }
    }

    fn apply(&mut self, cmd: Command) -> Result<Outcome, String> {
        use Command as C;
        match cmd {
            C::Scan {
                register,
                side,
                code,
            } => {
                let res = self.scan(register, side, &code);
                // 試作（ロッカー）：取り出した商品を読んだら、手元の商品から外す
                if res.is_ok() {
                    if let Ok(r) = self.reg_mut(register) {
                        if let Some(i) = r.txn.locker.hand.iter().position(|c| *c == code) {
                            r.txn.locker.hand.remove(i);
                        }
                    }
                }
                res
            }
            C::RegisterFf {
                register,
                side,
                code,
                qty,
                force,
            } => self.register_ff(register, side, &code, qty, force),
            C::FfButton { register } => {
                self.check_active(register, Action::FfButton)?;
                self.call(register, CallKind::FastFood, "FF のご注文");
                self.press(register)?;
                done("スタッフをお呼びしました\nFF のご注文を伺います")
            }
            C::CheckFf {
                register,
                side,
                line_id,
                handed,
            } => {
                self.check(register, side, Action::CheckHandover)?;
                let r = self.reg_mut(register)?;
                let l = r
                    .txn
                    .lines
                    .iter_mut()
                    .find(|l| {
                        l.id == line_id
                            && matches!(l.kind, LineKind::Ff { state } if state != FfState::SelfServe)
                    })
                    .ok_or("FF の明細が見つかりません")?;
                let name = l.name;
                let matched = handed == l.qty - l.ff_base;
                l.kind = LineKind::Ff {
                    state: if matched {
                        FfState::Received
                    } else {
                        FfState::Waiting
                    },
                };
                // お渡し照合を待つ明細（FF・仮登録のたばこ）がすべて済んだら、照合が済んだことをはっきり示す
                if matched && !r.txn.handover_waiting() && side == Side::Counter {
                    r.txn.passed = Some(Passed::Handover);
                    return done(format!("{name}：照合 OK\n{HANDOVER_DONE}"));
                }
                done(if matched {
                    format!("{name}：照合 OK")
                } else {
                    format!("{name}：照合 NG（お渡し数 {handed} が注文数と合いません）")
                })
            }
            C::HoldShelf {
                register,
                side,
                entries,
            } => self.hold_shelf(register, side, &entries),
            C::LockerSelect {
                register,
                side,
                slot,
            } => self.locker_select(register, side, slot),
            C::LockerBack { register, side } => self.locker_back(register, side),
            C::ReadId {
                register,
                side,
                birth,
                today,
            } => self.read_id(register, side, &birth, &today),
            C::LockerNoId { register, side } => self.locker_no_id(register, side),
            C::LockerApprove { register, ok } => self.locker_approve(register, ok),
            C::LockerTake { slot } => self.locker_take(slot),
            C::LockerClose { slot } => self.locker_close(slot),
            C::MatchShelf {
                register,
                side,
                line_id,
                code,
            } => self.match_shelf(register, side, line_id, &code),
            C::SetShelfRead {
                register,
                side,
                line_id,
                read,
            } => self.set_shelf_read(register, side, line_id, read),
            C::CompleteService {
                register,
                line_id,
                amount,
            } => {
                self.check_active(register, Action::CompleteService)?;
                let r = self.reg_mut(register)?;
                let l = r
                    .txn
                    .lines
                    .iter_mut()
                    .find(|l| {
                        l.id == line_id && matches!(l.kind, LineKind::Service { done: false, .. })
                    })
                    .ok_or("受付待ちのサービス商品が見つかりません")?;
                if l.is_parcel() {
                    return Err("荷物の料金は、サイズと届け先の郵便番号で決まります".into());
                }
                if l.is_pickup() {
                    return Err("荷物のバーコードを読んで照合してから、お渡しください".into());
                }
                l.unit_price = amount;
                l.kind = LineKind::Service {
                    done: true,
                    confirm_pending: catalog::find(l.code).is_some_and(|p| p.utility_bill),
                };
                let name = l.name;
                if !self.reg_mut(register)?.txn.service_pending() {
                    self.calls.resolve(register, CallKind::Service, self.now);
                }
                done(format!("{name}を受け付けました（{amount}円）"))
            }
            C::ParcelSize {
                register,
                line_id,
                sum_cm,
                weight_g,
            } => {
                self.check_active(register, Action::CompleteService)?;
                let size = parcel::size_for(sum_cm, weight_g)?;
                let pc = self.pending_parcel(register, line_id)?;
                pc.sum_cm = sum_cm;
                pc.weight_g = weight_g;
                pc.size = Some(size);
                // 複数口（同じお届け先）の2個目からは、届け先を引き継いでサイズだけで料金が決まる
                if let Some(code) = pc.postal.as_deref().map(|p| p.replace('-', "")) {
                    return self.fix_parcel(register, line_id, &code);
                }
                done(format!(
                    "{size} サイズに決まりました\n届け先の郵便番号を入力してください"
                ))
            }
            C::ParcelLength {
                register,
                line_id,
                sum_cm,
            } => {
                self.check_active(register, Action::CompleteService)?;
                parcel::check_length(sum_cm)?;
                let pc = self.pending_parcel(register, line_id)?;
                pc.sum_cm = sum_cm;
                pc.weight_g = 0;
                pc.size = None;
                done("重さを入力してください".to_string())
            }
            C::ParcelBack { register, line_id } => {
                self.check_active(register, Action::CompleteService)?;
                let pc = self.pending_parcel(register, line_id)?;
                if pc.size.is_some() {
                    pc.size = None;
                    return done("重さを入力し直してください".to_string());
                }
                if pc.sum_cm > 0 {
                    pc.sum_cm = 0;
                    pc.weight_g = 0;
                    return done("三辺の合計を入力し直してください".to_string());
                }
                let now = self.now;
                let r = self.reg_mut(register)?;
                r.txn.lines.retain(|l| l.id != line_id);
                // 複数口の続きをやめたときは、同じお届け先の荷物を尋ねる画面に戻る
                r.txn.parcel_ask = r.txn.lines.iter().any(|l| {
                    l.parcel
                        .as_ref()
                        .is_some_and(|p| p.multi && p.postal.is_some())
                });
                if !r.txn.service_pending() {
                    self.calls.resolve(register, CallKind::Service, now);
                }
                done("荷物の受付をやめました".to_string())
            }
            C::ParcelPostal {
                register,
                line_id,
                postal,
            } => {
                self.check_active(register, Action::CompleteService)?;
                let code = parcel::normalize_postal(&postal)?;
                self.fix_parcel(register, line_id, &code)
            }
            C::ParcelNext { register, more } => {
                self.check_active(register, Action::ParcelNext)?;
                let r = self.reg_mut(register)?;
                r.txn.parcel_ask = false;
                if !more {
                    return done("荷物の受付が済みました".to_string());
                }
                if r.txn.item_count() >= MAX_ITEMS {
                    return Err(ITEMS_FULL.into());
                }
                // 複数口：直前の荷物と同じ種類（発払い／着払い）・同じお届け先
                let last = r
                    .txn
                    .lines
                    .iter()
                    .filter(|l| l.is_parcel())
                    .max_by_key(|l| l.touched);
                let code = last.map_or(PARCEL_CODE, |l| l.code);
                let dest = last
                    .and_then(|l| l.parcel.as_ref())
                    .map(|p| (p.postal.clone(), p.region));
                let p = catalog::find(code).ok_or("荷物の商品が見つかりません")?;
                let tax = self.tax_for(p.code);
                let now = self.now;
                let r = self.reg_mut(register)?;
                r.txn.push(
                    p,
                    1,
                    LineKind::Service {
                        done: false,
                        confirm_pending: false,
                    },
                    tax,
                );
                let seed = now ^ (u64::from(register) << 56) ^ (u64::from(r.txn.next_line) << 40);
                if let Some(pc) = r.txn.lines.last_mut().and_then(|l| l.parcel.as_mut()) {
                    pc.slip = parcel_slip(seed);
                    if let Some((postal, region)) = dest {
                        pc.postal = postal;
                        pc.region = region;
                        pc.continued = true;
                    }
                }
                done("同じお届け先の荷物：取り扱いサイズを決定してください".to_string())
            }
            C::PickupHandover { register } => {
                let now = self.now;
                let r = self.reg_mut(register)?;
                if r.staff_state() != StaffState::Ready {
                    return Err(PICKUP_STAFF.into());
                }
                if let Some(no) = r.pickup_handover.take() {
                    return done(format!("荷物（{no}）をお渡ししました"));
                }
                let pk = r
                    .txn
                    .lines
                    .iter()
                    .find_map(|l| l.pickup.as_ref())
                    .ok_or("お受け取りの手続き中ではありません")?;
                if !pk.missing {
                    return Err(if pk.matched {
                        "代金引換のお会計を済ませてから、荷物をお渡しください"
                    } else {
                        "先に保管場所の荷物を照合してください"
                    }
                    .into());
                }
                let no = pk.no.clone();
                r.end_txn();
                r.txn = Txn::default();
                r.last_receipt = None;
                self.calls.resolve(register, CallKind::Service, now);
                done(format!(
                    "荷物（{no}）が見つからないため、お受け取りを終えました"
                ))
            }
            C::PickupFound { register, found } => {
                let r = self.reg_mut(register)?;
                if r.staff_state() != StaffState::Ready {
                    return Err(PICKUP_STAFF.into());
                }
                if r.txn.paying {
                    return Err("お会計中です（登録に戻ってから選び直してください）".into());
                }
                let l = r
                    .txn
                    .lines
                    .iter_mut()
                    .find(|l| l.is_pickup())
                    .ok_or("お受け取りの手続き中ではありません")?;
                if l.pickup.as_ref().is_some_and(|pk| pk.matched) {
                    return Err(PICKUP_NO_REMOVE.into());
                }
                l.set_pickup_found(found);
                let amount = l.unit_price;
                let now = self.now;
                if found == Some(true) {
                    self.calls.resolve(register, CallKind::Service, now);
                }
                done(match found {
                    Some(true) => format!("代金引換 {amount}円をお預かりしてください"),
                    Some(false) => "お客様にお詫びし、運送会社へお問い合わせください".into(),
                    None => "保管場所から荷物を探してください".into(),
                })
            }
            C::RemoveLine {
                register,
                side,
                line_id,
            } => {
                self.check(register, side, Action::RemoveLine)?;
                let r = self.reg_mut(register)?;
                let i = r
                    .txn
                    .lines
                    .iter()
                    .position(|l| l.id == line_id)
                    .ok_or("明細が見つかりません")?;
                if r.txn.lines[i].is_bill() {
                    return Err(BILL_NO_REMOVE.into());
                }
                if r.txn.lines[i].is_parcel() {
                    return Err(PARCEL_SLIP_TO_REMOVE.into());
                }
                if r.txn.lines[i].is_pickup() {
                    return Err(PICKUP_NO_REMOVE.into());
                }
                // 販売期限切れの明細を消せるのは、レジカウンター側の「回収しました」だけ（B-3）
                if r.txn.lines[i].is_expired()
                    && (side != Side::Counter || r.staff_state() != StaffState::Ready)
                {
                    return Err(EXPIRED_STAFF_ONLY.into());
                }
                let received = r.txn.lines[i].kind
                    == LineKind::Ff {
                        state: FfState::Received,
                    };
                if received && r.staff_state() != StaffState::Ready {
                    return Err(FF_RECEIVED_SELF.into());
                }
                let l = r.txn.lines.remove(i);
                if received {
                    r.txn.ff_collect.push((l.name, l.qty));
                }
                if l.kind
                    == (LineKind::Ff {
                        state: FfState::Waiting,
                    })
                {
                    self.restock(l.code, l.qty);
                }
                let r = self.reg_mut(register)?;
                let service_pending = r.txn.service_pending();
                let expired = r.txn.lines.iter().any(Line::is_expired);
                if !service_pending {
                    self.calls.resolve(register, CallKind::Service, self.now);
                }
                if !expired {
                    self.calls.resolve(register, CallKind::Expired, self.now);
                }
                done(format!("{}を取り消しました", l.name))
            }
            C::CancelItem {
                register,
                side,
                code,
            } => self.cancel_item(register, side, &code),
            C::SetQty {
                register,
                side,
                line_id,
                qty,
            } => self.set_qty(register, side, line_id, qty),
            C::Checkout { register, side } => {
                // 試作（ロッカー）：取り出した商品を読み終えるまでお会計に進まない。開いている扉はお会計で閉める
                if let Some(r) = self.reg(register) {
                    if !r.txn.locker.hand.is_empty() {
                        return Err(
                            "ロッカーから取り出した商品を\nスキャナで読み取ってください".into()
                        );
                    }
                }
                let res = self.checkout(register, side);
                if res.is_ok() {
                    if let Ok(r) = self.reg_mut(register) {
                        r.txn.locker = locker::TxnLocker::default();
                    }
                }
                res
            }
            C::BackToRegistering { register, side } => {
                self.check(register, side, Action::BackToRegistering)?;
                let r = self.reg_mut(register)?;
                if r.txn.inserted.total() > 0 {
                    let cash = std::mem::take(&mut r.txn.inserted);
                    let back = cash.total();
                    r.outlet.merge(&cash);
                    r.txn.method = None;
                    return done(format!(
                        "お支払い方法を選び直します\n{back}円を出金ボックスから取り出してください"
                    ));
                }
                if r.txn.prepaid > 0 {
                    return Err("一部お支払い済みです\n残りをお支払いください".into());
                }
                // セルフ操作モードで「現金」（店員呼び出し）を選んだあと引き返したら、呼び出しも取り下げる
                let undo_cash_call = r.mode == Mode::SelfOperated
                    && r.txn.method == Some(PaymentMethod::Cash)
                    && r.txn.cash_only() == 0;
                r.txn.paying = false;
                r.txn.method = None;
                r.txn.floor_turn = false;
                if undo_cash_call {
                    self.calls.resolve(register, CallKind::CashOnly, self.now);
                }
                done("登録画面に戻りました")
            }
            C::SelectPayment {
                register,
                side,
                method,
            } => {
                self.check(register, side, Action::SelectPayment)?;
                let r = self.reg_mut(register)?;
                if r.txn.inserted.total() > 0 && method != PaymentMethod::Cash {
                    return Err("現金が投入済みです\n現金でお支払いください".into());
                }
                let self_op = r.mode == Mode::SelfOperated;
                // 支払方法のボタンは待ち受けの案内ボタンと同じ挙動：選択中のボタンをもう一度押すと選択を外す
                // （セルフ操作モードの「現金」は店員呼び出しなので外さない）
                if r.txn.method == Some(method)
                    && r.txn.inserted.total() == 0
                    && !(self_op && method == PaymentMethod::Cash)
                {
                    r.txn.method = None;
                    return done(format!("{}の選択を外しました", method.label()));
                }
                if let Some(why) = r.txn.method_refusal(method) {
                    return Err(why.into());
                }
                let card = r.txn.point_card.clone();
                if method == PaymentMethod::Points
                    && card.is_some_and(|no| self.point_balance(&no) == 0)
                {
                    return Err(NO_POINT_BALANCE.into());
                }
                let r = self.reg_mut(register)?;
                r.txn.method = Some(method);
                let no_cash_goods = r.txn.cash_only() == 0;
                if self_op {
                    if method == PaymentMethod::Cash {
                        self.calls.raise(
                            register,
                            CallKind::CashOnly,
                            self.now,
                            crate::calls::CASH_CHOSEN,
                        );
                        return done(
                            "スタッフをお呼びしました\n現金はスタッフがお預かりいたします",
                        );
                    }
                    if no_cash_goods {
                        self.calls.resolve(register, CallKind::CashOnly, self.now);
                    }
                }
                let r = self.reg_mut(register)?;
                if method == PaymentMethod::Points {
                    if r.txn.point_card.is_none() {
                        r.txn.point_checked = false;
                        return done(NO_POINT_CARD);
                    }
                    return done("ポイントの使い方を選んでください");
                }
                done(format!("{}を選びました", method.label()))
            }
            C::ChooseAgeCheck {
                register,
                side,
                id_check,
            } => {
                self.check(register, side, Action::ChooseAgeCheck)?;
                self.calls.resolve(register, CallKind::AgeCheck, self.now);
                let rules = &self.age_rules;
                let r = self
                    .registers
                    .iter_mut()
                    .find(|r| r.id == register)
                    .ok_or("レジがありません")?;
                if id_check {
                    r.txn.age_method = Some(AgeMethod::Id);
                    done("身分証の生年月日を入力してください")
                } else {
                    r.txn.required_age = r.txn.age_to_check(rules);
                    let age = r.txn.required_age.unwrap_or(0);
                    r.txn.age_method = Some(AgeMethod::Skip);
                    r.txn.verified_age = r.txn.required_age;
                    r.txn.mark_ages_done(rules, true);
                    r.txn.age_early = false;
                    done(format!("{age}歳以上の年齢確認を省略しました"))
                }
            }
            C::EarlyAgeCheck {
                register,
                side,
                start,
            } => {
                self.check(register, side, Action::EarlyAgeCheck)?;
                let rules = &self.age_rules;
                let r = self
                    .registers
                    .iter_mut()
                    .find(|r| r.id == register)
                    .ok_or("レジがありません")?;
                if !start {
                    r.txn.age_early = false;
                    r.txn.age_method = None;
                    return done("登録画面に戻りました");
                }
                let age = r.txn.age_to_check(rules);
                r.txn.required_age = age;
                r.txn.verified_age = None;
                r.txn.age_method = None;
                r.txn.age_early = true;
                r.txn.passed = None;
                done(format!("{}歳以上の年齢確認をします", age.unwrap_or(0)))
            }
            C::CheckId {
                register,
                side,
                birth,
                today,
            } => {
                self.check(register, side, Action::CheckId)?;
                let age = age_on(&birth, &today)?;
                self.verify_age(register, age)
            }
            C::RemoveCoupon {
                register,
                side,
                coupon_id,
            } => {
                self.check(register, side, Action::RemoveCoupon)?;
                let r = self.reg_mut(register)?;
                let unmatched = r
                    .txn
                    .coupon_uses()
                    .iter()
                    .find(|(id, _, _)| *id == coupon_id)
                    .ok_or("クーポンが見つかりません")?
                    .2
                    .is_none();
                let i = r
                    .txn
                    .coupons
                    .iter()
                    .position(|(id, _)| *id == coupon_id)
                    .unwrap();
                let (_, c) = r.txn.coupons.remove(i);
                r.txn.returned.push((c.name, unmatched));
                done(format!(
                    "{}を取り消しました\nお客様に返却してください",
                    c.name
                ))
            }
            C::Touch { .. } => Ok(Outcome { message: None }),
            C::DismissReturned { register } => {
                let r = self.reg_mut(register)?;
                r.txn.returned.clear();
                done("クーポンの返却の案内を閉じました")
            }
            C::DismissConfiscated { register } => {
                let r = self.reg_mut(register)?;
                if r.staff_state() != StaffState::Ready {
                    return Err("回収の確認はスタッフが行います".into());
                }
                r.txn.confiscated.clear();
                done("販売できない商品を回収しました")
            }
            C::DismissPassed { register } => {
                let r = self.reg_mut(register)?;
                if r.staff_state() != StaffState::Ready {
                    return Err("照合の確認はスタッフが行います".into());
                }
                r.txn.passed = None;
                done("照合の案内を閉じました")
            }
            C::DismissFfCollect { register } => {
                let r = self.reg_mut(register)?;
                if r.staff_state() != StaffState::Ready {
                    return Err("FF の回収の確認はスタッフが行います".into());
                }
                r.txn.ff_collect.clear();
                done("FF を回収しました")
            }
            C::CheckBill {
                register,
                side,
                line_id,
                checked,
            } => {
                self.check(register, side, Action::CheckBill)?;
                let now = self.now;
                let r = self.reg_mut(register)?;
                let l = r
                    .txn
                    .lines
                    .iter_mut()
                    .find(|l| l.is_bill() && l.id == line_id)
                    .ok_or("払込票が見つかりません")?;
                l.kind = LineKind::Service {
                    done: true,
                    confirm_pending: !checked,
                };
                let name = format!("{} {}円", l.name, l.amount());
                if !r.txn.bill_unchecked() {
                    self.calls.resolve(register, CallKind::Bill, now);
                }
                done(if checked {
                    format!("{name}：金額を確認しました")
                } else {
                    format!("{name}：確認を外しました")
                })
            }
            C::AffixReceiptStamp { register, side } => {
                self.check(register, side, Action::AffixReceiptStamp)?;
                let now = self.now;
                let r = self.reg_mut(register)?;
                let rs = r
                    .receipt_stamp
                    .take()
                    .ok_or("収入印紙を貼るレシートはありません")?;
                self.calls.resolve(register, CallKind::ReceiptStamp, now);
                done(format!(
                    "レシートに収入印紙 {}円の貼り付けを確認しました",
                    rs.stamp
                ))
            }
            C::AffixStamp {
                register,
                side,
                line_id,
                affixed,
            } => {
                self.check(register, side, Action::AffixStamp)?;
                let r = self.reg_mut(register)?;
                let l = r
                    .txn
                    .lines
                    .iter_mut()
                    .find(|l| Txn::needs_stamp(l) && l.id == line_id)
                    .ok_or("収入印紙が必要な払込票が見つかりません")?;
                l.stamped = affixed;
                let name = format!("{} {}円", l.name, l.amount());
                done(if affixed {
                    format!("{name}：収入印紙の貼り付けを確認しました")
                } else {
                    format!("{name}：収入印紙の確認を外しました")
                })
            }
            C::HandOverBills { register, side } => {
                self.check(register, side, Action::HandOverBills)?;
                let r = self.reg_mut(register)?;
                if let Some(n) = r.parcel_handover.take() {
                    return done(format!("控え伝票 {n}枚をお渡ししました"));
                }
                let n = r.bill_handover.take().unwrap_or(0);
                done(format!("払込票 {n}枚をお渡ししました"))
            }
            C::ReceiveTickets {
                register,
                side,
                received,
            } => {
                self.check(register, side, Action::ReceiveTickets)?;
                let now = self.now;
                let r = self.reg_mut(register)?;
                let n: u32 = r.ticket_handover.iter().map(|t| t.issued).sum();
                r.tickets_received = Some(received);
                if let Some(m) = self.finish_tickets(register, now) {
                    return done(m);
                }
                done(if received == n {
                    "受け取り枚数を入力しました"
                } else {
                    "申込数と受け取り数が一致しません\n再度ご確認ください"
                })
            }
            C::HandTickets {
                register,
                side,
                handed,
            } => {
                self.check(register, side, Action::HandTickets)?;
                let now = self.now;
                let r = self.reg_mut(register)?;
                let n: u32 = r.ticket_handover.iter().map(|t| t.issued).sum();
                r.tickets_handed = Some(handed);
                if let Some(m) = self.finish_tickets(register, now) {
                    return done(m);
                }
                done(if handed == n {
                    "お渡し枚数を入力しました"
                } else {
                    "発券枚数とお渡し枚数が一致しません\n再度ご確認ください"
                })
            }
            C::InsertCash {
                register,
                denomination,
                count,
            } => self.insert_cash(register, denomination, count),
            C::FinishInsert { register } => self.finish_insert(register),
            C::TapEmoney { register, method } => {
                if self.reg(register).is_some_and(|r| r.emoney.is_some()) {
                    return self.tap_emoney_task(register, method);
                }
                if self.reg(register).is_some_and(|r| r.txn.emoney_partial) {
                    if method.is_some_and(|m| m != PaymentMethod::Emoney) {
                        return Err("電子マネーをかざしてください".into());
                    }
                    let balance = self.emoney_balance;
                    let r = self.reg_mut(register)?;
                    if !r.txn.emoney_partial_ok {
                        return Err("案内を確認してから、電子マネーをかざしてください".into());
                    }
                    let drawn = balance.min(r.txn.cashless_due());
                    r.txn.emoney_partial = false;
                    r.txn.emoney_partial_ok = false;
                    r.txn.prepaid += drawn;
                    r.txn.prepaid_method = Some(PaymentMethod::Emoney);
                    r.txn.method = Some(PaymentMethod::Cash);
                    let due = r.txn.due();
                    self.emoney_balance -= drawn;
                    return done(format!(
                        "電子マネーで {drawn}円 お支払いしました\n残り {due}円を現金でお支払いください"
                    ));
                }
                self.check(register, Side::Floor, Action::TapEmoney)?;
                let balance = self.emoney_balance;
                let r = self.reg_mut(register)?;
                let chosen = r.txn.method.unwrap_or(PaymentMethod::Emoney);
                if let Some(m) = method.filter(|&m| m != chosen) {
                    return Err(format!(
                        "{}が選ばれています（{}は使えません）",
                        chosen.label(),
                        m.label()
                    ));
                }
                let method = chosen;
                let due = r.txn.due();
                if method == PaymentMethod::Points {
                    return Err("ポイントの使い方を選んでください".into());
                }
                let part = r.txn.cashless_due();
                if part == 0 {
                    return Err(CASH_ONLY.into());
                }
                if part < due {
                    if method != PaymentMethod::Emoney {
                        return Err(NO_CASH_MIX.into());
                    }
                    if balance < part {
                        r.txn.emoney_short = true;
                        return done(format!(
                            "電子マネーの残高が足りません（残高 {balance}円・お支払い {part}円）"
                        ));
                    }
                    self.emoney_balance -= part;
                    let r = self.reg_mut(register)?;
                    r.txn.prepaid += part;
                    r.txn.prepaid_method = Some(method);
                    r.txn.method = Some(PaymentMethod::Cash);
                    let rest = r.txn.due();
                    return done(format!(
                        "{}で {part}円 お支払いしました\n残り {rest}円は現金のみ取り扱いいたします",
                        method.label()
                    ));
                }
                if method == PaymentMethod::Emoney {
                    if balance < due {
                        r.txn.emoney_short = true;
                        return done(format!(
                            "電子マネーの残高が足りません（残高 {balance}円・お支払い {due}円）"
                        ));
                    }
                    self.emoney_balance -= due;
                }
                self.settle(register, method, due, Cash::default())
            }
            C::StartEmoney {
                register,
                side,
                kind,
            } => {
                self.check(register, side, Action::Emoney)?;
                let r = self.reg_mut(register)?;
                let shopping = !r.txn.lines.is_empty() || !r.txn.coupons.is_empty();
                if r.mode == Mode::SelfOperated && shopping {
                    return Err(EMONEY_NO_CHARGE.into());
                }
                if r.mode == Mode::SelfOperated && kind == EmoneyKind::Charge {
                    r.emoney = None;
                    self.call(register, CallKind::Emoney, "チャージ");
                    return done("チャージはスタッフがお手伝いします\nスタッフをお呼びしました");
                }
                if r.emoney
                    .as_ref()
                    .is_some_and(|e| !matches!(e, EmoneyTask::Menu))
                    || (r.emoney.is_some() && kind == EmoneyKind::Menu)
                {
                    return Err("電子マネーの手続き中です".into());
                }
                r.emoney = Some(match kind {
                    EmoneyKind::Menu => EmoneyTask::Menu,
                    EmoneyKind::Inquiry => EmoneyTask::Inquiry { shown: false },
                    EmoneyKind::Charge => EmoneyTask::Charge {
                        inserted: Cash::default(),
                    },
                });
                done(match kind {
                    EmoneyKind::Menu => "チャージか残高確認を選んでください",
                    EmoneyKind::Inquiry => "電子マネーを入金ボックスにかざしてください",
                    EmoneyKind::Charge => {
                        "チャージする金額の紙幣を入金ボックスに入れ、電子マネーをかざしてください"
                    }
                })
            }
            C::CloseEmoney { register, side } => {
                self.check(register, side, Action::Emoney)?;
                let r = self.reg_mut(register)?;
                match r.emoney.take() {
                    None => Err("電子マネーの手続きはしていません".into()),
                    Some(EmoneyTask::Charge { inserted }) if inserted.total() > 0 => {
                        let back = inserted.total();
                        r.outlet.merge(&inserted);
                        done(format!(
                            "チャージをやめました\n{back}円を出金ボックスから取り出してください"
                        ))
                    }
                    Some(EmoneyTask::Charge { .. }) => done("チャージをやめました"),
                    Some(EmoneyTask::Inquiry { .. }) => done("残高確認を閉じました"),
                    Some(EmoneyTask::Menu) => done("電子マネーの手続きを閉じました"),
                }
            }
            C::ResolveEmoneyShort {
                register,
                side,
                choice,
            } => {
                self.check(register, side, Action::ResolveEmoneyShort)?;
                let balance = self.emoney_balance;
                let r = self.reg_mut(register)?;
                if choice == ShortChoice::Staff {
                    if r.mode != Mode::SelfOperated {
                        return Err(
                            "スタッフ操作モードでは、その場でチャージ・現金併用を選べます".into(),
                        );
                    }
                    self.call_emoney_short(register);
                    return done("スタッフをお呼びしました\nチャージまたは現金併用はスタッフがお手伝いします");
                }
                // スタッフを呼んだあとは、お客様は他の決済に切り替えられない（スタッフの無駄足になる）
                if r.mode == Mode::SelfOperated
                    && choice == ShortChoice::Cancel
                    && self
                        .calls
                        .open
                        .iter()
                        .any(|c| c.register == register && c.kind == CallKind::Emoney)
                {
                    return Err("スタッフが向かっています\nそのままお待ちください".into());
                }
                let r = self.reg_mut(register)?;
                if r.mode == Mode::SelfOperated && choice == ShortChoice::Charge {
                    return Err(EMONEY_NO_CHARGE.into());
                }
                if r.mode == Mode::SelfOperated
                    && matches!(choice, ShortChoice::Cash | ShortChoice::CashConfirmed)
                {
                    return Err(EMONEY_NO_CASH.into());
                }
                if choice == ShortChoice::CashConfirmed {
                    if !r.txn.emoney_partial {
                        return Err("「不足分を現金で払う」が選ばれていません".into());
                    }
                    r.txn.emoney_partial_ok = true;
                    return done("電子マネーを入金ボックスにかざしてください");
                }
                r.txn.emoney_short = false;
                r.txn.emoney_partial = false;
                r.txn.emoney_partial_ok = false;
                match choice {
                    ShortChoice::Cancel => {
                        r.txn.method = None;
                        // セルフ操作モードの残高不足で呼んだスタッフは、他の決済を選んだら取り下げる
                        if r.mode == Mode::SelfOperated {
                            self.calls.resolve(register, CallKind::Emoney, self.now);
                        }
                        done("電子マネーを使うのをやめました\nお支払い方法を選んでください")
                    }
                    ShortChoice::Cash => {
                        r.txn.emoney_partial = true;
                        let drawn = balance.min(r.txn.cashless_due());
                        let rest = r.txn.due().saturating_sub(drawn);
                        done(format!(
                            "電子マネーの残高 {drawn}円を引き出し、残り {rest}円を現金でお支払いいただきます"
                        ))
                    }
                    ShortChoice::CashConfirmed | ShortChoice::Staff => unreachable!(),
                    ShortChoice::Charge => {
                        r.emoney = Some(EmoneyTask::Charge {
                            inserted: Cash::default(),
                        });
                        done("チャージする金額の紙幣を入金ボックスに入れ、電子マネーをかざしてください")
                    }
                }
            }
            C::CallStaff { register, topic } => {
                self.check_active(register, Action::CallStaff)?;
                if topic == Some(CallTopic::Sos) {
                    self.press(register)?;
                    return done("仲間のスタッフを呼んでいます");
                }
                let (kind, detail) = match topic {
                    Some(CallTopic::Other) => (CallKind::CustomerHelp, crate::calls::OTHER_BUTTON),
                    Some(CallTopic::Voucher) => (CallKind::Voucher, "切手・印紙"),
                    Some(CallTopic::Tobacco) => (CallKind::Tobacco, ""),
                    Some(CallTopic::Emoney) => (CallKind::Emoney, "チャージ・残高確認"),
                    Some(CallTopic::Sos) => unreachable!(),
                    None => (CallKind::CustomerHelp, "お客様からの呼び出し"),
                };
                self.call(register, kind, detail);
                self.press(register)?;
                done(match topic {
                    Some(CallTopic::Other) => "スタッフをお呼びしました（その他）",
                    Some(CallTopic::Voucher) => "スタッフをお呼びしました（金券）",
                    Some(CallTopic::Tobacco) => "スタッフをお呼びしました（たばこ）",
                    Some(CallTopic::Emoney) => "スタッフをお呼びしました（電子マネー）",
                    Some(CallTopic::Sos) => unreachable!(),
                    None => "スタッフをお呼びしました",
                })
            }
            C::UsePoints {
                register,
                side,
                how,
                points,
            } => {
                self.check(register, side, Action::SelectPayment)?;
                let r = self.reg(register).ok_or("レジがありません")?;
                if r.txn.method != Some(PaymentMethod::Points) {
                    return Err("「ポイント利用」が選ばれていません".into());
                }
                let usable = r
                    .txn
                    .point_card
                    .as_deref()
                    .map_or(0, |no| self.point_balance(no).min(r.txn.points_due()));
                let n = match how {
                    PointsUse::All => usable,
                    PointsUse::Fraction => {
                        let f = r.txn.due() % FRACTION_UNIT;
                        if f == 0 {
                            return Err(NO_FRACTION.into());
                        }
                        if f > usable {
                            return Err(FRACTION_OVER.into());
                        }
                        f
                    }
                    PointsUse::Amount => {
                        let n = points.unwrap_or(0);
                        if n == 0 {
                            return Err("使うポイント数を入力してください".into());
                        }
                        if n > usable {
                            return Err(format!("ご利用可能なポイントは {usable}P までです"));
                        }
                        n
                    }
                };
                self.use_points(register, n)
            }
            C::ConfirmPointCard { register, side } => {
                self.check(register, side, Action::ConfirmPointCard)?;
                let t = &mut self.reg_mut(register)?.txn;
                t.point_checked = true;
                t.point_declined = true;
                if t.method == Some(PaymentMethod::Points) {
                    t.method = None;
                }
                done("ポイントカードなしで進みます\nお支払い方法を選んでください")
            }
            C::ReleaseCall { register } => {
                let r = self.reg_mut(register)?;
                r.pressing = false;
                r.press_since = None;
                done("")
            }
            C::EndEmergency { register } => {
                let now = self.now;
                let r = self.reg_mut(register)?;
                let Some(since) = r.emergency else {
                    return Err("非常事態モードではありません".into());
                };
                // 解除は誰でもできる：スタッフに連絡が付かないことが問題なので、駆け付けた警察官や救急隊が解除する（user 2026-11-14）
                r.emergency = None;
                r.emergency_log = Some((since, now));
                r.press_log.clear();
                r.press_since = None;
                // 解除したら通常運転：非常事態のもとになった呼び鈴の呼び出しも片付ける（ほかの用件の呼び出しは残す）
                self.calls.resolve(register, CallKind::CustomerHelp, now);
                done("非常事態モードを解除しました")
            }
            C::VoidTransaction { register } => {
                self.check_active(register, Action::VoidTransaction)?;
                let now = self.now;
                let r = self.reg_mut(register)?;
                if r.txn.purpose != TxnPurpose::Sale {
                    self.void_txn(register, now);
                    return done("登録を取り消しました");
                }
                r.menu = None;
                let back = self.void_txn(register, now);
                if back > 0 {
                    done(format!(
                        "取引を中止しました\n{back}円を出金ボックスから取り出してください"
                    ))
                } else {
                    done("取引を中止しました")
                }
            }
            C::HoldTransaction { register } => {
                let r = self.reg_mut(register)?;
                if let Some(why) = r.hold_refusal() {
                    return Err(why.into());
                }
                let txn = std::mem::take(&mut r.txn);
                let owner = r.owner.take();
                r.on_hold = Some(OnHold {
                    txn,
                    owner,
                    interrupted: false,
                });
                done("")
            }
            C::ResumeHeld { register } => {
                let r = self.reg_mut(register)?;
                if r.on_hold.is_none() {
                    return Err("保留中の取引はありません".into());
                }
                if r.in_txn() {
                    return Err("この取引が終わると、保留した取引に戻ります".into());
                }
                r.resume_held();
                done("")
            }
            C::Pause { register } => {
                self.check_active(register, Action::Pause)?;
                let r = self.reg_mut(register)?;
                r.staff = None;
                r.menu = None;
                r.touch = None;
                r.paused = true;
                done("レジを休止しました（スタッフバーコードで再開）")
            }
            C::EndStaffMode { register } => {
                self.check_active(register, Action::EndStaffMode)?;
                let r = self.reg_mut(register)?;
                r.staff = None;
                r.menu = None;
                done("ログアウトしました（セルフ操作モード）")
            }
            C::CashOut {
                register,
                kind,
                amount,
                password,
            } => self.cash_out(register, kind, amount, &password),
            C::CashIn {
                register,
                kind,
                amount,
            } => self.cash_in(register, kind, amount),
            C::PrintExchangePlan {
                register,
                unavailable,
            } => self.print_exchange_plan(register, unavailable),
            C::OpenMenu {
                register,
                screen,
                exchange_to,
            } => self.open_menu(register, screen, exchange_to),
            C::WasteExpiredFf { register, code } => self.waste_expired_ff(register, &code),
            C::Insert { register, amount } => self.insert(register, amount),
            C::TakeOutlet { register } => {
                let now = self.now;
                let r = self.reg_mut(register)?;
                let total = r.outlet.total();
                if total == 0 {
                    return Err("出金ボックスにお金はありません".into());
                }
                r.outlet = Cash::default();
                if let Some(rc) = r.last_receipt.as_mut() {
                    rc.at = now;
                }
                r.outlet_since = None;
                self.calls.resolve(register, CallKind::ChangeLeft, now);
                done(format!("{total}円を取り出しました"))
            }
            C::Claim { register, side } => self.claim(register, side),
            C::AddAgeRule {
                owner_id,
                password,
                target,
                min_age,
            } => {
                let by = self.owner(&owner_id, &password)?;
                self.age_rules.add(target, min_age, by, self.now)?;
                done("年確ルールを追加しました")
            }
            C::RemoveAgeRule {
                owner_id,
                password,
                rule_id,
            } => {
                let by = self.owner(&owner_id, &password)?;
                self.age_rules.remove(rule_id, by, self.now)?;
                done("年確ルールを削除しました")
            }
            C::SetProductAge {
                owner_id,
                password,
                code,
                min_age,
            } => {
                let by = self.owner(&owner_id, &password)?;
                self.age_rules.set_product(&code, min_age, by, self.now)?;
                done("年確ルールを変更しました")
            }
            C::SetSaleLimit {
                owner_id,
                password,
                code,
                limit,
            } => {
                let by = self.owner(&owner_id, &password)?;
                self.age_rules.set_limit(&code, limit, by, self.now)?;
                done("販売個数の上限を変更しました")
            }
            C::SetFloorCall {
                owner_id,
                password,
                key,
                call,
            } => {
                let by = self.owner(&owner_id, &password)?;
                let label = self.age_rules.set_floor_call(&key, call, by, self.now)?;
                done(format!(
                    "「{label}」{}",
                    if call {
                        "を押すと呼び出すようにしました"
                    } else {
                        "はお客様が操作できるようにしました"
                    }
                ))
            }
            C::VerifyOwner { owner_id, password } => {
                self.owner(&owner_id, &password)?;
                Ok(Outcome::default())
            }
            C::SetTaxRate {
                owner_id,
                password,
                class_id,
                rate_bp,
            } => {
                let by = self.owner(&owner_id, &password)?;
                let change = self.tax.set_rate(&class_id, rate_bp)?;
                self.age_rules.record(by, change, self.now);
                done("税率を変更しました")
            }
            C::AddTaxClass {
                owner_id,
                password,
                name,
                kind,
                rate_bp,
            } => {
                let by = self.owner(&owner_id, &password)?;
                let change = self.tax.add_class(&name, kind, rate_bp)?;
                self.age_rules.record(by, change, self.now);
                done("税区分を追加しました")
            }
            C::SetProductTax {
                owner_id,
                password,
                code,
                class_id,
            } => {
                let by = self.owner(&owner_id, &password)?;
                let change = self.tax.set_product(&code, &class_id)?;
                self.age_rules.record(by, change, self.now);
                done("商品の税区分を変更しました")
            }
            C::SetInvoice {
                owner_id,
                password,
                invoice_no,
                rounding,
            } => {
                let by = self.owner(&owner_id, &password)?;
                let change = self.tax.set_invoice(&invoice_no, rounding)?;
                self.age_rules.record(by, change, self.now);
                done("インボイスの設定を変更しました")
            }
            C::SetBellLoss { percent } => {
                self.bell_loss = percent.min(100);
                done(format!("Bell の通信ロスを {}% にしました", self.bell_loss))
            }
            C::SetBellOn { bell, on } => {
                let signal = self.signal;
                let m = self.bells.get_mut(bell).ok_or("Bell が見つかりません")?;
                if m.kind == BellKind::Fixed {
                    return Err("据え付け端末は OFF にできません".into());
                }
                if on && !m.bell_on {
                    m.received.presses = signal.presses;
                    m.buzz_until = 0;
                }
                m.bell_on = on;
                done(format!(
                    "{}の呼び鈴を{}にしました",
                    m.id,
                    if on { "ON" } else { "OFF" }
                ))
            }
            C::SetBellOffline { bell, offline } => {
                let m = self.bells.get_mut(bell).ok_or("Bell が見つかりません")?;
                m.offline = offline;
                done(format!(
                    "{}を{}にしました",
                    m.id,
                    if offline { "不通" } else { "復旧" }
                ))
            }
        }
    }

    fn tax_for(&self, code: &str) -> (String, u32) {
        let c = self.tax.class_for(code);
        (c.id.clone(), c.rate_bp)
    }

    fn owner(&mut self, id: &str, password: &str) -> Result<&'static str, String> {
        self.auth.verify_owner(id, password, self.now)?;
        Ok(auth::account(id).map_or("?", |a| a.name))
    }

    /// 取り扱いサイズと届け先の郵便番号（7桁）で料金を決め、荷物の受付を済ませる
    fn fix_parcel(&mut self, register: u8, line_id: u32, code: &str) -> Result<Outcome, String> {
        let region = parcel::region(code)?;
        let pc = self.pending_parcel(register, line_id)?;
        let size = pc.size.ok_or("先に取り扱いサイズを決めてください")?;
        let fee = parcel::fee(size, region);
        pc.postal = Some(format!("{}-{}", &code[..3], &code[3..]));
        pc.region = Some(region.label());
        pc.fee = fee;
        let charge = if pc.collect { 0 } else { fee };
        let multi = pc.multi;
        let now = self.now;
        let r = self.reg_mut(register)?;
        if let Some(l) = r.txn.lines.iter_mut().find(|l| l.id == line_id) {
            l.unit_price = charge;
            l.kind = LineKind::Service {
                done: true,
                confirm_pending: false,
            };
        }
        // 複数口の伝票だけ、同じお届け先の荷物があるか尋ねる。ほかは伝票ごとに受付が済む
        r.txn.parcel_ask = multi;
        if !r.txn.service_pending() {
            self.calls.resolve(register, CallKind::Service, now);
        }
        done(format!(
            "{size} サイズ・{}あて：料金 {fee}円",
            region.label()
        ))
    }

    fn pending_parcel(&mut self, register: u8, line_id: u32) -> Result<&mut Parcel, String> {
        self.reg_mut(register)?
            .txn
            .lines
            .iter_mut()
            .find(|l| l.id == line_id && matches!(l.kind, LineKind::Service { done: false, .. }))
            .and_then(|l| l.parcel.as_mut())
            .ok_or_else(|| "受付中の荷物が見つかりません".to_string())
    }

    /// 販売個数の上限。超える分は登録しない（ブラウザのアラートではなく、操作した側の登録画面の中央に一瞬だけ理由を重ねる）
    fn check_limit(&mut self, register: u8, code: &str, add: u32) -> Result<(), String> {
        // 個数制限は販売の決まりなので、廃棄登録・FF鮮度管理には効かせない
        if self
            .reg(register)
            .is_some_and(|r| r.txn.purpose != TxnPurpose::Sale)
        {
            return Ok(());
        }
        let limit = self.age_rules.limit_for(code);
        let have = self.reg(register).map_or(0, |r| r.txn.qty_of(code));
        let r = self.reg_mut(register)?;
        let Some(limit) = limit.filter(|&n| have + add > n) else {
            return Ok(());
        };
        let p = catalog::find(code);
        let name = p.map_or("この商品", |p| p.name);
        if let Some(p) = p.filter(|p| !r.txn.limit_hit.contains(&p.code)) {
            r.txn.limit_hit.push(p.code);
        }
        Err(format!(
            "{name}は1回のお会計で{limit}点までです\n{limit}点を超える分はお売りできません"
        ))
    }

    /// セルフ操作モードで電子マネーの残高が足りず、お客様が「チャージまたは現金併用」を選んだとき：
    /// セルフは現金を扱わずチャージもできないので、スタッフを呼ぶ（残高不足の時点では呼ばない。
    /// 他の決済を使うならスタッフの無駄足になるため）。スタッフがログインすると、スタッフ操作モードの
    /// 「電子マネーの残高が足りません」（不足額を現金で払う／チャージする）につながる
    fn call_emoney_short(&mut self, register: u8) {
        if self
            .reg(register)
            .is_some_and(|r| r.mode == Mode::SelfOperated)
        {
            self.calls
                .raise(register, CallKind::Emoney, self.now, "残高不足");
        }
    }

    /// まだ応答のない呼び出しの種類（どの呼び出しも同じく、売り場側の最下段に呼び出し中の案内を出す。user 2026-11-14）
    fn waiting_calls(&self, register: u8) -> Vec<CallKind> {
        let mut kinds: Vec<CallKind> = vec![];
        for c in self.calls.open.iter().filter(|c| c.register == register) {
            if !kinds.contains(&c.kind) {
                kinds.push(c.kind);
            }
        }
        kinds
    }

    fn call(&mut self, register: u8, kind: CallKind, detail: &str) {
        if self
            .reg(register)
            .is_some_and(|r| r.staff_state() == StaffState::Ready)
        {
            return;
        }
        self.calls.raise(register, kind, self.now, detail);
    }

    fn press(&mut self, register: u8) -> Result<(), String> {
        let now = self.now;
        let r = self.reg_mut(register)?;
        if !r.pressing {
            r.press_since = Some(now);
        }
        r.pressing = true;
        if r.staff.is_none() {
            r.press_log
                .retain(|&t| now.saturating_sub(t) < EMERGENCY_WINDOW_MS);
            r.press_log.push(now);
        }
        self.presses += 1;
        Ok(())
    }

    /// 商品取消し：読んだ商品のいちばん新しい明細を一点減らす（一点なら明細ごと取り消す）。
    /// 登録していない商品は登録せずに知らせる（取り消せたら登録済みだった、取り消せなければ登録していなかったとわかる）
    fn cancel_item(&mut self, register: u8, side: Side, code: &str) -> Result<Outcome, String> {
        self.check(register, side, Action::RemoveLine)?;
        let r = self.reg(register).ok_or("レジがありません")?;
        if r.mode != Mode::StaffOperated {
            return Err(CANCEL_STAFF_ONLY.into());
        }
        // FF はスキャンせず、取消しの画面の最下段の FF ボタンで選ぶ（user 2026-11-21）
        let p = match catalog::classify(code) {
            Scanned::Product(p) => p,
            _ => catalog::find(code)
                .filter(|p| p.category == Category::FastFood)
                .ok_or(CANCEL_NOT_ITEM)?,
        };
        let not_registered = if p.category == Category::FastFood {
            CANCEL_FF_NOT_REGISTERED
        } else {
            CANCEL_NOT_REGISTERED
        };
        let Some(l) = r
            .txn
            .lines
            .iter()
            .filter(|l| l.code == p.code)
            .max_by_key(|l| l.touched)
        else {
            return Err(format!("{}{not_registered}", p.name));
        };
        let (line_id, qty, name) = (l.id, l.qty, l.name);
        let handed = l.kind
            == LineKind::Ff {
                state: FfState::Received,
            };
        let res = if qty > 1 {
            self.set_qty(register, side, line_id, qty - 1)?
        } else {
            self.apply(Command::RemoveLine {
                register,
                side,
                line_id,
            })?
        };
        // お渡し済みの FF は回収の案内（ff_collect）が出るので、そちらの知らせを優先する
        if handed {
            return Ok(res);
        }
        done(format!("{name}を1点取り消しました"))
    }

    fn set_qty(
        &mut self,
        register: u8,
        side: Side,
        line_id: u32,
        qty: u32,
    ) -> Result<Outcome, String> {
        self.check(register, side, Action::RemoveLine)?;
        // 仕様 5.1：数量 0 は明細から取り除く（「削除」と同じ。確認の画面と取り除いた案内は web が出す）
        if qty == 0 {
            return self.apply(Command::RemoveLine {
                register,
                side,
                line_id,
            });
        }
        let r = self.reg(register).ok_or("レジがありません")?;
        let l = r
            .txn
            .lines
            .iter()
            .find(|l| l.id == line_id)
            .ok_or("明細が見つかりません")?;
        let (code, name, old, kind) = (l.code, l.name, l.qty, l.kind);
        let received = kind
            == LineKind::Ff {
                state: FfState::Received,
            };
        match kind {
            LineKind::Service { .. } => return Err("サービス商品の個数は変えられません".into()),
            LineKind::Shelf { read, .. } if qty < read => {
                return Err(format!(
                    "読み取ったたばこ（{read}個）より少なくはできません"
                ))
            }
            _ if received && r.staff_state() != StaffState::Ready => {
                return Err(FF_RECEIVED_SELF.into())
            }
            _ => {}
        }
        if qty > old && catalog::find(code).is_some_and(|p| p.fresh) {
            return Err(FRESH_ONE_BY_ONE.into());
        }
        if qty > old && r.txn.item_count() - old + qty > MAX_ITEMS {
            return Err(ITEMS_FULL.into());
        }
        // 廃棄登録・FF鮮度管理の明細は、お会計で登録が成立するまで在庫を動かさない
        let sale = r.txn.purpose == TxnPurpose::Sale;
        if qty > old {
            self.check_limit(register, code, qty - old)?;
        }
        if sale && matches!(kind, LineKind::Ff { .. }) && !catalog::is_made_to_order(code) {
            if qty > old {
                if self.ff_left(code) < qty - old {
                    return Err(format!("{name}{FF_OUT}"));
                }
                self.take_ff(code, qty - old);
            } else if !received {
                self.restock(code, old - qty);
            }
        }
        let t = &mut self.reg_mut(register)?.txn;
        let l = t.lines.iter_mut().find(|l| l.id == line_id).unwrap();
        l.qty = qty;
        if received && qty > old {
            l.ff_base = old;
            l.kind = LineKind::Ff {
                state: FfState::Waiting,
            };
        }
        if matches!(kind, LineKind::Ff { .. }) && !received && qty <= l.ff_base {
            let handed = l.ff_base;
            l.ff_base = qty;
            l.kind = LineKind::Ff {
                state: FfState::Received,
            };
            if handed > qty {
                t.ff_collect.push((name, handed - qty));
                return done(format!("{name}を{}点回収してください", handed - qty));
            }
        }
        if received && qty < old {
            t.ff_collect.push((name, old - qty));
            return done(format!("{name}を{}点回収してください", old - qty));
        }
        done(format!("{name}の個数を {qty} にしました"))
    }

    /// 発券の列の先頭のレジがまだ発券していなければ発券する（先のお渡しが済むまで次は発券しない）
    pub(super) fn issue_next_tickets(&mut self) {
        let Some(&id) = self.ticket_queue.front() else {
            return;
        };
        if let Some(r) = self.registers.iter_mut().find(|r| r.id == id) {
            r.tickets_issued = true;
        }
    }

    /// スタッフのお渡し枚数とお客様の受け取り枚数が、どちらも発券枚数と一致したらお渡しを終える
    /// （スタッフとお客様の入力どうしは比べない）。
    /// 留めていたお釣りとレシートを出し、発券の列の次のレジに発券させる
    fn finish_tickets(&mut self, register: u8, now: u64) -> Option<String> {
        let r = self.registers.iter_mut().find(|r| r.id == register)?;
        let n: u32 = r.ticket_handover.iter().map(|t| t.issued).sum();
        if r.ticket_handover.is_empty()
            || r.tickets_received != Some(n)
            || r.tickets_handed != Some(n)
        {
            return None;
        }
        r.ticket_handover.clear();
        r.tickets_issued = false;
        r.tickets_received = None;
        r.tickets_handed = None;
        let held = std::mem::take(&mut r.held_change);
        r.outlet.merge(&held);
        if let Some(rc) = r.last_receipt.as_mut() {
            rc.at = now;
        }
        self.ticket_queue.retain(|&id| id != register);
        self.issue_next_tickets();
        Some(format!("チケット {n}枚をお渡ししました"))
    }

    /// 廃棄登録・FF鮮度管理で読んだバーコード。廃棄登録は商品だけを明細に加える（販売期限切れも、年齢制限・個数制限も
    /// 販売の決まりなので問わない）。FF鮮度管理は FF ボタンで登録するので、バーコードは受け付けない
    fn scan_stock(
        &mut self,
        register: u8,
        purpose: TxnPurpose,
        scanned: Scanned,
    ) -> Result<Outcome, String> {
        if purpose == TxnPurpose::FfMake {
            return Err(FRESH_FF_ONLY.into());
        }
        let Scanned::Product(p) = scanned else {
            return Err(match scanned {
                Scanned::Unknown => "登録されていないバーコードです".into(),
                _ => WASTE_GOODS_ONLY.into(),
            });
        };
        if p.utility_bill || p.tickets > 0 || p.needs_staff {
            return Err(WASTE_GOODS_ONLY.into());
        }
        let tax = self.tax_for(p.code);
        let r = self.reg_mut(register)?;
        if r.txn.item_count() >= MAX_ITEMS {
            return Err(ITEMS_FULL.into());
        }
        r.txn.push(p, 1, LineKind::Item, tax);
        done(format!("{}を廃棄登録の明細に加えました", p.name))
    }

    /// 廃棄登録・FF鮮度管理で FF ボタンを押した。在庫の段階にかかわらず登録でき（欠品の品も廃棄・作り置きする）、
    /// お渡しの照合はない（SelfServe と同じくフラグなし）。FF鮮度管理は作り置きのない FF（ドリンク・コールド）を受け付けない
    fn register_stock_ff(
        &mut self,
        register: u8,
        purpose: TxnPurpose,
        code: &str,
        qty: u32,
    ) -> Result<Outcome, String> {
        let p = catalog::find(code)
            .filter(|p| p.category == Category::FastFood)
            .ok_or("FF の商品が見つかりません")?;
        if purpose == TxnPurpose::FfMake && catalog::ff_sell_by_ms(code).is_none() {
            return Err(format!("{}{FRESH_NOT_TARGET}", p.name));
        }
        let qty = qty.max(1);
        let tax = self.tax_for(p.code);
        let r = self.reg_mut(register)?;
        if r.txn.item_count() + qty > MAX_ITEMS {
            return Err(ITEMS_FULL.into());
        }
        r.txn.push(
            p,
            qty,
            LineKind::Ff {
                state: FfState::SelfServe,
            },
            tax,
        );
        done(format!("{} ×{qty} を登録しました", p.name))
    }

    /// 廃棄登録・FF鮮度管理の「お会計」：お支払いの代わりに登録を成立させる。廃棄は FF の在庫から差し引き、
    /// 作り置きは一行ごとに販売期限を数え始める。記録は担当者名つきで残し（ジャーナル）、明細を空にして同じ画面に留まる
    fn settle_stock(&mut self, register: u8, purpose: TxnPurpose) -> Result<Outcome, String> {
        let now = self.now;
        let r = self.reg_mut(register)?;
        let staff = r.staff.map_or("", |s| s.account.name);
        let txn = std::mem::take(&mut r.txn);
        r.txn.purpose = purpose;
        let count = txn.item_count();
        let amount = txn.total();
        let summary = txn
            .lines
            .iter()
            .map(|l| format!("{}×{}", l.name, l.qty))
            .collect::<Vec<_>>()
            .join("・");
        for l in &txn.lines {
            if l.category != Category::FastFood {
                continue;
            }
            match purpose {
                TxnPurpose::Waste => self.waste_ff(l.code, l.qty),
                TxnPurpose::FfMake => {
                    if let Some(ms) = catalog::ff_sell_by_ms(l.code) {
                        self.ff_batches.push(FfBatch {
                            code: l.code,
                            made: l.qty,
                            left: l.qty,
                            made_at: now,
                            sell_by: now + ms,
                        });
                    }
                }
                TxnPurpose::Sale => {}
            }
        }
        self.prune_ff();
        let operation = if purpose == TxnPurpose::Waste {
            "廃棄登録"
        } else {
            "FF鮮度管理"
        };
        self.audit.push(AuditEntry {
            at: now,
            register,
            staff,
            operation,
            amount,
            result: summary,
        });
        done(if purpose == TxnPurpose::Waste {
            format!("{count}点の廃棄を登録しました")
        } else {
            format!("{count}点の作り置きを登録しました\n販売期限のカウントを始めました")
        })
    }

    /// 販売期限内の作り置きの残り（売れる数）
    fn ff_left(&self, code: &str) -> u32 {
        let now = self.now;
        self.ff_batches
            .iter()
            .filter(|b| b.code == code && !b.expired(now))
            .map(|b| b.left)
            .sum()
    }

    /// 売れた FF を、販売期限内の古い回から差し引く（足りない分＝予約注文は差し引かない）
    fn take_ff(&mut self, code: &str, qty: u32) {
        let now = self.now;
        let mut rest = qty;
        for b in self
            .ff_batches
            .iter_mut()
            .filter(|b| b.code == code && !b.expired(now))
        {
            let n = rest.min(b.left);
            b.left -= n;
            rest -= n;
        }
    }

    /// 取り消した FF を、販売期限内の一番新しい回に戻す（期限が切れていれば戻さない）
    fn restock(&mut self, code: &str, qty: u32) {
        let now = self.now;
        if let Some(b) = self
            .ff_batches
            .iter_mut()
            .rev()
            .find(|b| b.code == code && !b.expired(now))
        {
            b.left = (b.left + qty).min(b.made);
        }
    }

    /// 廃棄した FF を差し引く：販売期限の切れた回から先に、次に販売期限内の古い回から
    fn waste_ff(&mut self, code: &str, qty: u32) {
        let now = self.now;
        let mut rest = qty;
        for pass in [true, false] {
            for b in self
                .ff_batches
                .iter_mut()
                .filter(|b| b.code == code && b.expired(now) == pass)
            {
                let n = rest.min(b.left);
                b.left -= n;
                rest -= n;
            }
        }
        self.prune_ff();
    }

    /// 販売期限の切れた作り置きの残り（廃棄する数）
    fn ff_expired_left(&self, code: &str) -> u32 {
        let now = self.now;
        self.ff_batches
            .iter()
            .filter(|b| b.code == code && b.expired(now))
            .map(|b| b.left)
            .sum()
    }

    /// 仕様 13：FF鮮度管理の「販売期限」フラグ。廃棄登録の画面に移り、その FF の販売期限切れの残りを廃棄の明細に入れる。
    /// 「廃棄」を押せば期限切れの回から差し引かれて一覧から消える（user 2026-12-01）
    fn waste_expired_ff(&mut self, register: u8, code: &str) -> Result<Outcome, String> {
        let on_fresh = self
            .reg(register)
            .is_some_and(|r| r.menu.is_some_and(|m| m.screen == MenuScreen::FfFresh));
        if !on_fresh {
            return Err("販売期限のフラグは FF鮮度管理の画面で使います".into());
        }
        let qty = self.ff_expired_left(code);
        if qty == 0 {
            return Err("販売期限の切れた作り置きはありません".into());
        }
        self.open_menu(register, Some(MenuScreen::Waste), None)?;
        self.register_stock_ff(register, TxnPurpose::Waste, code, qty.min(MAX_ITEMS))
    }

    /// 販売期限が切れて残りのない回は片付ける
    fn prune_ff(&mut self) {
        let now = self.now;
        self.ff_batches.retain(|b| b.left > 0 || !b.expired(now));
    }

    fn scan(&mut self, register: u8, side: Side, code: &str) -> Result<Outcome, String> {
        let scanned = catalog::classify(code);
        if let Scanned::Staff(id) = &scanned {
            let acc = auth::account(id).ok_or("登録されていないスタッフバーコードです")?;
            let now = self.now;
            let r = self.reg_mut(register)?;
            if let Some(o) = r.owner.filter(|o| o.id != acc.id) {
                if r.busy() || r.handover_pending() {
                    return Err(format!(
                        "取引中は担当スタッフを切り替えられません\n{}さんの取引です",
                        o.name
                    ));
                }
            }
            if let Some(o) = r
                .on_hold
                .as_ref()
                .and_then(|h| h.owner)
                .filter(|o| o.id != acc.id)
            {
                return Err(format!(
                    "保留中の取引があるため、担当スタッフを切り替えられません\n{}さんの取引です",
                    o.name
                ));
            }
            if r.closing && !r.handover_pending() {
                r.closing = false;
                r.owner = None;
            }
            let was = r.staff_state();
            let resumed = std::mem::take(&mut r.paused);
            let took_over = r.txn.floor_turn;
            r.staff = Some(StaffSession { account: acc });
            r.press_log.clear();
            r.touch = None;
            r.txn.floor_turn = false;
            r.pressing = false;
            r.press_since = None;
            let service_pending = r.txn.service_pending();
            self.calls.resolve(register, CallKind::CustomerHelp, now);
            if self.calls.is_open(register, CallKind::Tobacco) {
                self.reg_mut(register)?.txn.tobacco_asked = true;
            }
            self.calls.resolve(register, CallKind::Tobacco, now);
            self.calls.resolve(register, CallKind::Voucher, now);
            self.calls.resolve(register, CallKind::Emoney, now);
            if !service_pending {
                self.calls.resolve(register, CallKind::Service, now);
            }
            for k in [
                CallKind::FastFood,
                CallKind::Service,
                CallKind::AgeCheck,
                CallKind::Bill,
                CallKind::CashOnly,
                CallKind::Expired,
            ] {
                self.calls.resolve(register, k, now);
            }
            self.release_empty_registers(register, acc.id, now);
            return done(match was {
                _ if resumed => {
                    format!("{}さんがレジを再開しました（スタッフ操作モード）", acc.name)
                }
                _ if took_over => format!("{}さんが操作を引き継ぎました", acc.name),
                _ => format!("{}さんがログインしました（スタッフ操作モード）", acc.name),
            });
        }
        self.check(register, side, Action::Scan)?;
        let purpose = self
            .reg(register)
            .map_or(TxnPurpose::Sale, |r| r.txn.purpose);
        if purpose != TxnPurpose::Sale {
            return self.scan_stock(register, purpose, scanned);
        }
        // チケットのお渡しが済むまで、そのレジは取引を終えられない（発券待ちのあいだも同じ）
        if self
            .reg(register)
            .is_some_and(|r| !r.ticket_handover.is_empty())
        {
            return Err(TICKETS_FIRST.into());
        }
        if let Scanned::Pickup(no) = &scanned {
            return self.match_pickup(register, side, no);
        }
        if let Scanned::ParcelSlip(no) = &scanned {
            return self.cancel_parcel(register, side, no);
        }
        if let Scanned::Product(p) = &scanned {
            self.check_limit(register, p.code, 1)?;
        }
        let tax = match &scanned {
            Scanned::Product(p) => self.tax_for(p.code),
            _ => (String::new(), 0),
        };
        let now = self.now;
        let r = self.reg_mut(register)?;
        r.last_receipt = None;
        r.bill_handover = None;
        r.parcel_handover = None;
        r.pickup_handover = None;
        r.receipt_stamp = None;
        if let Scanned::PointCard(no) = &scanned {
            // 決済が終わるまではいつでも付与できる。支払い中に読んでも登録画面へは戻さない
            if r.txn.paying {
                let asked = !r.txn.point_checked;
                r.txn.point_card = Some(no.clone());
                r.txn.point_checked = true;
                return done(if asked && r.txn.method.is_none() {
                    "ポイントカードを読みました\nお支払い方法を選んでください"
                } else {
                    "ポイントカードを読みました"
                });
            }
        }
        if let Scanned::Product(p) = &scanned {
            if r.txn.lines.iter().any(Line::is_pickup) || p.parcel_pickup && !r.txn.lines.is_empty()
            {
                return Err(PICKUP_ALONE.into());
            }
            let slips = r.txn.bill_slips();
            if p.utility_bill && r.txn.lines.iter().any(|l| !l.is_bill())
                || !p.utility_bill && slips > 0
            {
                return Err(BILL_ALONE.into());
            }
            if r.txn.lines.iter().any(|l| l.is_parcel() != p.parcel_send) {
                return Err(PARCEL_ALONE.into());
            }
            // チケットは一件（申込券一枚）ずつ、ほかの商品ともほかのチケットとも一緒に会計しない
            if r.txn.lines.iter().any(|l| l.tickets() > 0)
                || p.tickets > 0 && !r.txn.lines.is_empty()
            {
                return Err(TICKET_ALONE.into());
            }
        }
        if matches!(scanned, Scanned::Product(_)) && r.txn.item_count() >= MAX_ITEMS {
            return Err(ITEMS_FULL.into());
        }
        let back = if r.txn.paying {
            r.txn.paying = false;
            r.txn.method = None;
            r.txn.floor_turn = false;
            "（登録画面に戻りました）"
        } else {
            ""
        };
        match scanned {
            Scanned::Staff(_) | Scanned::Pickup(_) | Scanned::ParcelSlip(_) => unreachable!(),
            Scanned::Unknown => Err("登録されていないバーコードです".into()),
            Scanned::PointCard(no) => {
                r.txn.point_card = Some(no);
                done(format!("ポイントカードを読みました{back}"))
            }
            Scanned::Coupon(c) => {
                r.txn.next_line += 1;
                let id = r.txn.next_line;
                r.txn.coupons.push((id, c));
                let waiting = r
                    .txn
                    .coupon_uses()
                    .last()
                    .is_some_and(|(_, _, u)| u.is_none());
                done(if waiting {
                    format!(
                        "{}を読みました\n対象商品を登録すると値引きします{back}",
                        c.name
                    )
                } else {
                    format!("{}を読みました{back}", c.name)
                })
            }
            Scanned::Product(p) if p.utility_bill => {
                r.txn.push(
                    p,
                    1,
                    LineKind::Service {
                        done: true,
                        confirm_pending: true,
                    },
                    tax,
                );
                let seed = now ^ (u64::from(register) << 56) ^ (u64::from(r.txn.next_line) << 40);
                let seed = seed ^ p.code.parse::<u64>().unwrap_or(0);
                if let Some(l) = r.txn.lines.last_mut() {
                    l.slip_no = Some(slip_no(seed));
                }
                done(format!("{} {}円{back}", p.name, p.price))
            }
            // チケットの申込券：お支払いのあとに発券する。申込券ごとに一行（重ねない）
            Scanned::Product(p) if p.tickets > 0 => {
                r.txn.push(
                    p,
                    1,
                    LineKind::Service {
                        done: true,
                        confirm_pending: false,
                    },
                    tax,
                );
                done(format!("{} {}枚 {}円{back}", p.name, p.tickets, p.price))
            }
            Scanned::Product(p) if p.needs_staff => {
                r.txn.push(
                    p,
                    1,
                    LineKind::Service {
                        done: false,
                        confirm_pending: false,
                    },
                    tax,
                );
                if p.parcel_send {
                    let seed =
                        now ^ (u64::from(register) << 56) ^ (u64::from(r.txn.next_line) << 40);
                    if let Some(pc) = r.txn.lines.last_mut().and_then(|l| l.parcel.as_mut()) {
                        pc.slip = parcel_slip(seed);
                    }
                }
                if p.parcel_pickup {
                    let seed = now ^ (u64::from(register) << 56) ^ 0x5049_434B;
                    if let Some(l) = r.txn.lines.last_mut() {
                        let pk = Pickup {
                            no: pickup_no(seed),
                            amount: 1_000 + (mix(seed ^ 0xC0D) % 90) as u32 * 100,
                            matched: false,
                            wrong: None,
                            missing: false,
                        };
                        l.unit_price = pk.amount;
                        l.pickup = Some(pk);
                    }
                }
                r.txn.parcel_ask = false;
                let ready = r.staff_state() == StaffState::Ready;
                if !ready {
                    self.calls.raise(register, CallKind::Service, now, p.name);
                }
                done(if ready && p.parcel_send {
                    format!("{}：取り扱いサイズを決定してください{back}", p.name)
                } else if ready && p.parcel_pickup {
                    format!(
                        "{}：保管場所から荷物を探し、バーコードを読み取ってください",
                        p.name
                    )
                } else if ready {
                    format!("{}：受付内容を入力してください{back}", p.name)
                } else {
                    format!("{}：スタッフをお呼びしました{back}", p.name)
                })
            }
            Scanned::Product(p) => {
                if p.category == Category::Tobacco {
                    r.txn.tobacco_asked = false;
                }
                r.txn.push(p, 1, LineKind::Item, tax);
                if p.expired() {
                    // 販売期限切れ：明細に「期限切れ」のフラグを出し、回収（取り消す）までお会計に進めない
                    if r.staff_state() != StaffState::Ready {
                        self.calls.raise(register, CallKind::Expired, now, p.name);
                        return done(format!(
                            "{}は販売期限が切れています\nスタッフをお呼びしました{back}",
                            p.name
                        ));
                    }
                    return done(format!(
                        "{}は販売期限が切れています\n販売期限切れ商品を回収してください{back}",
                        p.name
                    ));
                }
                done(format!("{} {}円{back}", p.name, p.price))
            }
        }
    }

    /// たばこの仮登録（仕様 8 たばこの仮登録）。棚番号とお求めの個数を一件ずつ明細に加える。セルフ操作モードで
    /// スタッフがいなければ、たばこの呼び出しを立てる（ふつうは「たばこ」ボタンを押した時点で立っている）
    fn hold_shelf(
        &mut self,
        register: u8,
        side: Side,
        entries: &[ShelfEntry],
    ) -> Result<Outcome, String> {
        self.check(register, side, Action::HoldShelf)?;
        if entries.is_empty() {
            return Err("棚番号とお求めの数量を入力してください".into());
        }
        if entries.iter().any(|e| e.shelf == 0 || e.shelf > 999) {
            return Err("棚番号は 1〜999 で入力してください".into());
        }
        if entries.iter().any(|e| e.qty == 0 || e.qty > 99) {
            return Err("お求めの数量は 1〜99 で入力してください".into());
        }
        let tax = self.tax_for(TOBACCO_CODE);
        let r = self.reg_mut(register)?;
        if r.txn.lines.iter().any(Line::is_pickup) {
            return Err(PICKUP_ALONE.into());
        }
        if r.txn.bill_slips() > 0 {
            return Err(BILL_ALONE.into());
        }
        if r.txn.lines.iter().any(Line::is_parcel) {
            return Err(PARCEL_ALONE.into());
        }
        if r.txn.lines.iter().any(|l| l.tickets() > 0) {
            return Err(TICKET_ALONE.into());
        }
        let add: u32 = entries.iter().map(|e| e.qty).sum();
        if r.txn.item_count() + add > MAX_ITEMS {
            return Err(ITEMS_FULL.into());
        }
        for e in entries {
            let kind = LineKind::Shelf {
                shelf: e.shelf,
                carton: e.carton,
                read: 0,
            };
            r.txn
                .push(&catalog::TOBACCO_SHELF, e.qty, kind, tax.clone());
        }
        let staffed = r.staff_state() == StaffState::Ready;
        if !staffed && !self.calls.is_open(register, CallKind::Tobacco) {
            self.call(register, CallKind::Tobacco, "");
        }
        done(if staffed {
            "たばこを仮登録しました\n棚から取って、お渡し照合で読み取ってください"
        } else {
            "たばこを仮登録しました\nスタッフがお持ちします"
        })
    }

    /// 試作（ロッカー）：枠の年齢制限（年齢・法令か）
    fn locker_age(&self, code: &str) -> Option<(u8, bool)> {
        let p = catalog::find(code)?;
        let age = self.age_rules.age_for(p.code, p.category)?;
        Some((
            age,
            self.age_rules.legal_age_for(p.code, p.category).is_some(),
        ))
    }

    /// 試作（ロッカー）：ほかのレジがその枠を使っている（扉を開けている・身分証を待っている）
    fn locker_taken_by_other(&self, register: u8, slot: u8) -> bool {
        self.registers.iter().any(|r| {
            r.id != register && (r.txn.locker.open == Some(slot) || r.txn.locker.ask == Some(slot))
        })
    }

    /// 試作（ロッカー）：売り場側でロッカーの番号を選ぶ（user 2026-12-07）
    fn locker_select(&mut self, register: u8, side: Side, slot: u8) -> Result<Outcome, String> {
        if side != Side::Floor {
            return Err("ロッカーは売り場側の画面で選んでいただきます".into());
        }
        if self
            .reg(register)
            .is_some_and(|r| r.mode != Mode::SelfOperated)
        {
            return Err("ロッカーはセルフ操作モードで使えます".into());
        }
        self.check(register, side, Action::HoldShelf)?;
        let s = self
            .locker
            .iter()
            .find(|s| s.no == slot)
            .ok_or("その番号のロッカーはありません")?
            .clone();
        if s.stock == 0 {
            return Err(format!("ロッカー{slot}は売り切れです"));
        }
        if self.locker_taken_by_other(register, slot) {
            return Err(format!(
                "ロッカー{slot}はほかのレジで使用中です\nしばらくお待ちください"
            ));
        }
        let need = self.locker_age(s.code);
        let r = self.reg_mut(register)?;
        if let Some(n) = r.txn.locker.open.or(r.txn.locker.ask) {
            if n != slot {
                return Err(format!(
                    "ロッカー{n}を使用中です\n扉を閉めてから選んでください"
                ));
            }
        }
        let name = locker::name_of(s.code);
        match need {
            Some((age, legal)) if !r.txn.age_is_done(age, legal) => {
                r.txn.locker.ask = Some(slot);
                r.txn.locker.remote = false;
                done(format!(
                    "{name}は{age}歳以上の年齢確認が必要です\n身分証をスキャナにかざしてください"
                ))
            }
            _ => {
                r.txn.locker.ask = None;
                r.txn.locker.open = Some(slot);
                done(format!("ロッカー{slot}の扉が開きました"))
            }
        }
    }

    /// 試作（ロッカー）：身分証の読み取り・承認待ちをやめる。開いている扉も閉める
    fn locker_back(&mut self, register: u8, side: Side) -> Result<Outcome, String> {
        if side != Side::Floor {
            return Err("ロッカーは売り場側の画面で選んでいただきます".into());
        }
        let r = self.reg_mut(register)?;
        let remote = r.txn.locker.remote;
        r.txn.locker.ask = None;
        r.txn.locker.remote = false;
        r.txn.locker.open = None;
        if remote {
            self.calls.resolve(register, CallKind::AgeCheck, self.now);
        }
        done("ロッカーを閉じました")
    }

    /// 試作（ロッカー）：身分証の年齢が届いたら扉を開ける。公的な身分証として、同じ取引のほかの年確にも使う
    fn locker_verified(
        &mut self,
        register: u8,
        age: u8,
        official: bool,
    ) -> Result<Outcome, String> {
        let slot = self
            .reg(register)
            .and_then(|r| r.txn.locker.ask)
            .ok_or("年齢確認を待っているロッカーはありません")?;
        let code = self
            .locker
            .iter()
            .find(|s| s.no == slot)
            .map(|s| s.code)
            .ok_or("ロッカーがありません")?;
        let (need, _) = self.locker_age(code).unwrap_or((0, false));
        if age < need {
            return Err(format!(
                "{age}歳です\n{need}歳未満のお客様には販売できません"
            ));
        }
        let r = self.reg_mut(register)?;
        // 身分証で確かめた年齢は、その年齢以下の年確すべてに使う
        for a in [need, 18, 20].into_iter().filter(|&a| a > 0 && a <= age) {
            match r.txn.age_done.iter_mut().find(|(d, _)| *d == a) {
                Some(e) => e.1 |= official,
                None => r.txn.age_done.push((a, official)),
            }
        }
        // お会計の年確（求める年齢と確かめた年齢）にもそのまま使う。スタッフの承認は年齢を見ないので、承認した年齢まで
        let seen = if age == u8::MAX { need.max(20) } else { age };
        r.txn.verified_age = Some(r.txn.verified_age.map_or(seen, |v| v.max(seen)));
        r.txn.locker.ask = None;
        r.txn.locker.remote = false;
        r.txn.locker.open = Some(slot);
        self.calls.resolve(register, CallKind::AgeCheck, self.now);
        done(format!(
            "年齢確認が済みました\nロッカー{slot}の扉が開きました"
        ))
    }

    /// 試作（ロッカー）：お客様が身分証をスキャナで読ませる
    fn read_id(
        &mut self,
        register: u8,
        side: Side,
        birth: &str,
        today: &str,
    ) -> Result<Outcome, String> {
        if side != Side::Floor {
            return Err("身分証は売り場側のスキャナにかざしてください".into());
        }
        if !self
            .reg(register)
            .is_some_and(|r| r.txn.locker.ask.is_some())
        {
            return Err("いまは身分証の読み取りは不要です".into());
        }
        let age = age_on(birth, today)?;
        self.locker_verified(register, age, true)
    }

    /// 試作（ロッカー）：身分証のないお客様。スタッフを呼ぶ（可搬性端末で顔を見て承認）
    fn locker_no_id(&mut self, register: u8, side: Side) -> Result<Outcome, String> {
        if side != Side::Floor {
            return Err("ロッカーは売り場側の画面で選んでいただきます".into());
        }
        let r = self.reg_mut(register)?;
        let slot = r
            .txn
            .locker
            .ask
            .ok_or("年齢確認を待っているロッカーはありません")?;
        r.txn.locker.remote = true;
        self.calls.raise(
            register,
            CallKind::AgeCheck,
            self.now,
            format!("ロッカー{slot}"),
        );
        done("スタッフが確認しています\nそのままお待ちください")
    }

    /// 試作（ロッカー）：スタッフが可搬性端末で承認する（法令の年確にも使う＝スタッフの判断）・断る
    fn locker_approve(&mut self, register: u8, ok: bool) -> Result<Outcome, String> {
        if !self.reg(register).is_some_and(|r| r.txn.locker.remote) {
            return Err("承認を待っているロッカーはありません".into());
        }
        if ok {
            return self.locker_verified(register, u8::MAX, true);
        }
        let r = self.reg_mut(register)?;
        r.txn.locker.remote = false;
        r.txn.locker.ask = None;
        self.calls.resolve(register, CallKind::AgeCheck, self.now);
        done("ロッカーの販売をお断りしました")
    }

    /// 試作（ロッカー）：開いている扉から商品を 1 個取り出す
    fn locker_take(&mut self, slot: u8) -> Result<Outcome, String> {
        let register = self
            .registers
            .iter()
            .find(|r| r.txn.locker.open == Some(slot))
            .map(|r| r.id)
            .ok_or(format!("ロッカー{slot}の扉は閉まっています"))?;
        let s = self
            .locker
            .iter_mut()
            .find(|s| s.no == slot)
            .ok_or("ロッカーがありません")?;
        if s.stock == 0 {
            return Err(format!("ロッカー{slot}は空です"));
        }
        s.stock -= 1;
        let code = s.code;
        let now = self.now;
        let r = self.reg_mut(register)?;
        r.txn.locker.hand.push(code);
        r.last_op = now;
        done(format!(
            "ロッカー{slot}から{}を取り出しました\nスキャナで読み取ってください",
            locker::name_of(code)
        ))
    }

    /// 試作（ロッカー）：扉を閉める
    fn locker_close(&mut self, slot: u8) -> Result<Outcome, String> {
        let r = self
            .registers
            .iter_mut()
            .find(|r| r.txn.locker.open == Some(slot))
            .ok_or(format!("ロッカー{slot}の扉は閉まっています"))?;
        r.txn.locker.open = None;
        done(format!("ロッカー{slot}の扉を閉めました"))
    }

    /// お渡し照合で、仮登録のたばこに商品のたばこを読み取る（本登録）。FF のお渡し照合と同じ形（user 2026-11-27）：
    /// 仮登録は一行のまま、読み取るたびに読み取り数が増え、個数に届くとその行が読んだたばこに置き換わる
    /// （違う銘柄が混じれば銘柄ごとの行に分ける）
    fn match_shelf(
        &mut self,
        register: u8,
        side: Side,
        line_id: u32,
        code: &str,
    ) -> Result<Outcome, String> {
        self.check(register, side, Action::CheckHandover)?;
        let p = match catalog::classify(code) {
            Scanned::Product(p) if p.category == Category::Tobacco => p,
            Scanned::Product(p) => {
                return Err(format!(
                    "{}はたばこではありません\n仮登録のたばこには、たばこを読み取ってください",
                    p.name
                ))
            }
            _ => return Err("仮登録のたばこには、たばこを読み取ってください".into()),
        };
        // 棚番号は仮登録のためだけの文字なので照らし合わせない。単位（個・カートン）は合わせる（user 2026-11-26）：
        // 数量に意味があるので、カートンの行にはカートン、個の行には 1 個のたばこだけを充てる。
        // 指した行と単位が違えば、同じ単位の仮登録の行（上から順）に充てる
        let carton = catalog::is_carton(p.code);
        let unit = |l: &Line| matches!(l.kind, LineKind::Shelf { carton: c, read, .. } if c == carton && read < l.qty);
        let line_id = {
            let lines = &self.reg(register).ok_or("レジがありません")?.txn.lines;
            let picked = lines.iter().find(|l| l.id == line_id && l.is_shelf());
            if picked.is_none() {
                return Err("仮登録のたばこの明細が見つかりません".into());
            }
            let mut same: Vec<&Line> = lines.iter().filter(|l| unit(l)).collect();
            same.sort_by_key(|l| l.id);
            match picked.filter(|l| unit(l)).or(same.first().copied()) {
                Some(l) => l.id,
                None if carton => {
                    return Err(
                        "カートンの仮登録はありません\n1 個のたばこを読み取ってください".into(),
                    )
                }
                None => {
                    return Err(
                        "1 個の仮登録はありません\nカートンのたばこを読み取ってください".into(),
                    )
                }
            }
        };
        self.check_limit(register, p.code, 1)?;
        let r = self.reg_mut(register)?;
        r.txn.next_line += 1;
        let touched = r.txn.next_line;
        let at = r
            .txn
            .lines
            .iter()
            .position(|l| l.id == line_id)
            .ok_or("仮登録のたばこの明細が見つかりません")?;
        let l = &mut r.txn.lines[at];
        l.shelf_read.push(p.code);
        l.touched = touched;
        let (read, qty) = (l.shelf_read.len() as u32, l.qty);
        if let LineKind::Shelf { read: n, .. } = &mut l.kind {
            *n = read;
        }
        if read < qty {
            return done(format!(
                "{} {}円：読み取りました（{read}/{qty}）",
                p.name, p.price
            ));
        }
        self.finish_shelf(register, side, line_id)
    }

    /// 本登録の画面で、読み取り数をテンキーで直す（user 2026-11-27：仮登録が多いとスキャンが大変）。
    /// FF のお渡し数と同じ入力欄。銘柄を決めるため先に 1 個は読み取り、増やした分は最後に読んだ銘柄で数える
    /// （減らせば後から読んだ分を外す）。個数に届けば本登録
    fn set_shelf_read(
        &mut self,
        register: u8,
        side: Side,
        line_id: u32,
        read: u32,
    ) -> Result<Outcome, String> {
        self.check(register, side, Action::CheckHandover)?;
        let (qty, have, last) = {
            let l = self
                .reg(register)
                .ok_or("レジがありません")?
                .txn
                .lines
                .iter()
                .find(|l| l.id == line_id && l.is_shelf())
                .ok_or("仮登録のたばこの明細が見つかりません")?;
            (
                l.qty,
                l.shelf_read.len() as u32,
                l.shelf_read.last().copied(),
            )
        };
        let Some(last) = last else {
            return Err("先にたばこを 1 個読み取ってください\n読み取った銘柄で数えます".into());
        };
        if read == 0 {
            return Err("読み取り数は 1 以上で入力してください".into());
        }
        if read > qty {
            return Err(format!("個数（{qty}個）より多くはできません"));
        }
        if read > have {
            self.check_limit(register, last, read - have)?;
        }
        let r = self.reg_mut(register)?;
        r.txn.next_line += 1;
        let touched = r.txn.next_line;
        let l = r
            .txn
            .lines
            .iter_mut()
            .find(|l| l.id == line_id)
            .ok_or("仮登録のたばこの明細が見つかりません")?;
        l.shelf_read.resize(read as usize, last);
        l.touched = touched;
        if let LineKind::Shelf { read: n, .. } = &mut l.kind {
            *n = read;
        }
        if read < qty {
            return done(format!("読み取り数 {read}/{qty}"));
        }
        self.finish_shelf(register, side, line_id)
    }

    /// 仮登録のたばこの読み取り数が個数に届いた：銘柄ごとに数え、最初の銘柄はその行に、ほかの銘柄はすぐ下の行に置き換える
    fn finish_shelf(&mut self, register: u8, side: Side, line_id: u32) -> Result<Outcome, String> {
        let r = self.reg_mut(register)?;
        let at = r
            .txn
            .lines
            .iter()
            .position(|l| l.id == line_id)
            .ok_or("仮登録のたばこの明細が見つかりません")?;
        let l = &mut r.txn.lines[at];
        let mut brands: Vec<(&'static str, u32)> = Vec::new();
        for c in std::mem::take(&mut l.shelf_read) {
            match brands.iter_mut().find(|(b, _)| *b == c) {
                Some((_, n)) => *n += 1,
                None => brands.push((c, 1)),
            }
        }
        let shelf = l.clone();
        let mut rows = Vec::new();
        for (i, (c, n)) in brands.into_iter().enumerate() {
            let p = catalog::find(c).ok_or("たばこが見つかりません")?;
            let mut row = shelf.clone();
            if i > 0 {
                r.txn.next_line += 1;
                row.id = r.txn.next_line;
            }
            row.code = p.code;
            row.name = p.name;
            row.unit_price = p.price;
            row.category = p.category;
            row.cash_only = p.cash_only;
            row.kind = LineKind::Item;
            row.qty = n;
            rows.push(row);
        }
        for row in &mut rows {
            (row.tax, row.rate_bp) = self.tax_for(row.code);
        }
        let r = self.reg_mut(register)?;
        let names = rows
            .iter()
            .map(|l| format!("{} × {}", l.name, l.qty))
            .collect::<Vec<_>>()
            .join("、");
        r.txn.lines.splice(at..=at, rows);
        r.txn.tobacco_asked = false;
        let head = format!("{names}：本登録しました");
        if !r.txn.handover_waiting() && side == Side::Counter {
            r.txn.passed = Some(Passed::Handover);
            return done(format!("{head}\n{HANDOVER_DONE}"));
        }
        done(head)
    }

    fn cancel_parcel(&mut self, register: u8, side: Side, no: &str) -> Result<Outcome, String> {
        let now = self.now;
        let r = self.reg_mut(register)?;
        if r.staff_state() != StaffState::Ready || side != Side::Counter {
            return Err(
                "宅配便の取り消しは、スタッフがレジカウンター側で伝票を読み取って行います".into(),
            );
        }
        if r.txn.paying {
            return Err("お会計中です（登録に戻ってから伝票を読み取ってください）".into());
        }
        let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
        let i = r
            .txn
            .lines
            .iter()
            .position(|l| {
                l.parcel
                    .as_ref()
                    .is_some_and(|pc| digits(&pc.slip) == digits(no))
            })
            .ok_or("この取引で受け付けた荷物の伝票ではありません")?;
        let name = r.txn.lines[i].name;
        r.txn.lines.remove(i);
        if !r.txn.lines.iter().any(Line::is_parcel) {
            r.txn.parcel_ask = false;
        }
        if !r.txn.service_pending() {
            self.calls.resolve(register, CallKind::Service, now);
        }
        done(format!("{name}の受付を取り消しました"))
    }

    fn match_pickup(&mut self, register: u8, side: Side, no: &str) -> Result<Outcome, String> {
        let r = self.reg_mut(register)?;
        if r.staff_state() != StaffState::Ready || side != Side::Counter {
            return Err(
                "お預かりの荷物のバーコードは、スタッフがレジカウンター側で読み取ります".into(),
            );
        }
        let pk = r
            .txn
            .lines
            .iter_mut()
            .find_map(|l| l.pickup.as_mut())
            .ok_or("お受け取りの手続き中ではありません（先にお客様の受取用バーコードを読み取ってください）")?;
        if !pk.matches(no) {
            pk.wrong = Some(no.to_string());
            return Err(format!(
                "番号が違います\nこの荷物はお渡しできません（お受け取りの荷物は {}）",
                pk.no
            ));
        }
        let now = self.now;
        if let Some(l) = self
            .reg_mut(register)?
            .txn
            .lines
            .iter_mut()
            .find(|l| l.is_pickup())
        {
            l.set_pickup_found(Some(true));
        }
        self.calls.resolve(register, CallKind::Service, now);
        done("照合しました\n代金引換の金額をお預かりしてください")
    }

    fn register_ff(
        &mut self,
        register: u8,
        side: Side,
        code: &str,
        qty: u32,
        force: bool,
    ) -> Result<Outcome, String> {
        self.check(register, side, Action::RegisterFf)?;
        let purpose = self
            .reg(register)
            .map_or(TxnPurpose::Sale, |r| r.txn.purpose);
        if purpose != TxnPurpose::Sale {
            return self.register_stock_ff(register, purpose, code, qty);
        }
        // セルフ操作モードの売り場側でも、どの FF のタブの品も登録できる。設定の「呼出し」は、タブを選んだ時点で
        // 呼び出しを立てるかどうかだけを決める（user 2026-11-26：呼び出しの設定でもお客様が登録できる、たばこと同じ）
        let self_op = self
            .reg(register)
            .is_some_and(|r| r.mode == Mode::SelfOperated);
        if self.reg(register).is_some_and(|r| r.txn.bill_slips() > 0) {
            return Err(BILL_ALONE.into());
        }
        if self
            .reg(register)
            .is_some_and(|r| r.txn.lines.iter().any(|l| l.tickets() > 0))
        {
            return Err(TICKET_ALONE.into());
        }
        if self
            .reg(register)
            .is_some_and(|r| r.txn.lines.iter().any(Line::is_parcel))
        {
            return Err(PARCEL_ALONE.into());
        }
        if self
            .reg(register)
            .is_some_and(|r| r.txn.lines.iter().any(Line::is_pickup))
        {
            return Err(PICKUP_ALONE.into());
        }
        let p = catalog::find(code)
            .filter(|p| p.category == Category::FastFood)
            .ok_or("FF の商品が見つかりません")?;
        let qty = qty.max(1);
        let count = self.reg(register).map_or(0, |r| r.txn.item_count());
        if count + qty > MAX_ITEMS {
            return Err(ITEMS_FULL.into());
        }
        self.check_limit(register, code, qty)?;
        let mut reserved = false;
        if !catalog::is_made_to_order(code) {
            reserved = self.ff_left(code) < qty;
            if reserved && !force {
                return Err(format!("{}{FF_OUT}", p.name));
            }
            self.take_ff(code, qty);
        }
        let tax = self.tax_for(p.code);
        let now = self.now;
        let r = self.reg_mut(register)?;
        r.last_receipt = None;
        if r.txn.paying {
            r.txn.paying = false;
            r.txn.method = None;
            r.txn.floor_turn = false;
        }
        // セルフ操作モードで登録した作り置きのない FF（コーヒーなど）はお客様がご自分でお取りになる。
        // 作り置きの FF はスタッフのお渡し（照合）が要るので「お渡し前」になり、スタッフを呼ぶ（required_calls）
        let state = if self_op && catalog::is_made_to_order(code) {
            FfState::SelfServe
        } else {
            FfState::Waiting
        };
        r.txn.push(p, qty, LineKind::Ff { state }, tax);
        if !self_op {
            self.calls.resolve(register, CallKind::FastFood, now);
        }
        done(format!(
            "{} ×{qty} を{}しました\nお渡ししたらチェックを入れてください",
            p.name,
            if reserved {
                "予約注文として登録"
            } else {
                "登録"
            }
        ))
    }

    fn verify_age(&mut self, register: u8, age: u8) -> Result<Outcome, String> {
        let rules = &self.age_rules;
        let r = self
            .registers
            .iter_mut()
            .find(|r| r.id == register)
            .ok_or("レジがありません")?;
        let need = r.txn.required_age;
        let official = r.txn.age_official_id(rules);
        let mut removed: Vec<(&'static str, u32)> = vec![];
        r.txn.lines.retain(|l| {
            let keep = rules.age_for(l.code, l.category).is_none_or(|a| a <= age);
            if !keep {
                match removed.iter_mut().find(|(n, _)| *n == l.name) {
                    Some(e) => e.1 += l.qty,
                    None => removed.push((l.name, l.qty)),
                }
            }
            keep
        });
        r.txn.verified_age = Some(age);
        r.txn.mark_ages_done(rules, official);
        r.txn.required_age = r.txn.age_to_check(rules);
        r.txn.age_early = false;
        if r.txn.lines.is_empty() {
            r.txn.paying = false;
            r.txn.method = None;
            r.txn.floor_turn = false;
        }
        if removed.is_empty() {
            r.txn.passed = need.map(|a| Passed::Age { age: a });
            return done(format!("{age}歳です\n年齢確認が済みました"));
        }
        let list = removed
            .iter()
            .map(|(n, q)| format!("{n}×{q}"))
            .collect::<Vec<_>>()
            .join("・");
        r.txn.confiscated.extend(removed);
        done(format!("{age}歳です\n販売できない{list}を取り除きました"))
    }

    fn checkout(&mut self, register: u8, side: Side) -> Result<Outcome, String> {
        self.check(register, side, Action::Checkout)?;
        let purpose = self
            .reg(register)
            .map_or(TxnPurpose::Sale, |r| r.txn.purpose);
        if purpose != TxnPurpose::Sale {
            return self.settle_stock(register, purpose);
        }
        let rules = &self.age_rules;
        let r = self
            .registers
            .iter_mut()
            .find(|r| r.id == register)
            .ok_or("レジがありません")?;
        let age = r.txn.age_to_check(rules);
        r.txn.paying = true;
        r.txn.age_early = false;
        r.txn.required_age = age;
        if r.txn.age_unchecked(rules) {
            r.txn.verified_age = None;
        }
        if !r.txn.age_cleared() {
            r.txn.age_method = None;
        }
        r.txn.point_checked = r.txn.point_card.is_some()
            || r.txn.point_declined
            || r.txn.bill_slips() > 0
            || r.txn.free()
            || !r.txn.lines.iter().any(Line::earns_points);
        r.txn.floor_turn = r.mode == Mode::SelfOperated;
        let ready = r.staff_state() == StaffState::Ready;
        let pending = r.txn.age_choice_pending();
        let mode = r.mode;
        let slips = r.txn.bill_slips();
        if slips > 0 {
            r.txn.method = Some(PaymentMethod::Cash);
            if !r.txn.bill_unchecked() && r.txn.stamp_pending() {
                return done(format!(
                    "公共料金 {slips}枚：領収証に収入印紙を貼り付けてください"
                ));
            }
            if !r.txn.bill_unchecked() {
                return done(format!("公共料金 {slips}枚：現金のみ取り扱いいたします"));
            }
            if mode != Mode::StaffOperated && !ready {
                self.calls
                    .raise(register, CallKind::Bill, self.now, format!("{slips}枚"));
                return done("公共料金のお支払いのためスタッフをお呼びしました");
            }
            return done(format!(
                "公共料金 {slips}枚：レジカウンター側の画面で払込票の内容を確認してください"
            ));
        }
        if mode != Mode::StaffOperated && !ready && r.txn.cash_only() > 0 {
            let label = r.txn.cash_only_label();
            self.calls
                .raise(register, CallKind::CashOnly, self.now, label.clone());
            if !pending {
                return done(format!("{label}は現金のみのためスタッフをお呼びしました"));
            }
        }
        if pending && mode != Mode::StaffOperated && !ready {
            self.calls.raise(
                register,
                CallKind::AgeCheck,
                self.now,
                format!("{}歳以上", age.unwrap_or(0)),
            );
            return done("年齢確認のためスタッフをお呼びしました");
        }
        if !pending {
            self.calls.resolve(register, CallKind::AgeCheck, self.now);
        }
        if pending {
            done(format!(
                "{}歳以上の年齢確認があります\nレジカウンター側の画面で年齢確認をするか選んでください",
                age.unwrap_or(0)
            ))
        } else {
            done("お会計に進みました")
        }
    }

    fn insert_cash(&mut self, register: u8, d: u32, count: u32) -> Result<Outcome, String> {
        if !is_valid_denomination(d) {
            return Err("使えない金種です".into());
        }
        let mut c = Cash::default();
        c.add(d, count.max(1));
        // 二千円札は取り扱わない。自動釣銭機は受け付けず、そのまま出金ボックスに吐き出す
        // （テンキーで 2000 と打った場合は千円札 2 枚とみなすので、これに当たらない）
        if d == 2_000 {
            self.reg_mut(register)?.outlet.merge(&c);
            return done("二千円札を出金ボックスに返却しました（取り扱い対象外）");
        }
        if self.reg(register).is_some_and(|r| r.emoney.is_some()) {
            return self.charge_cash(register, c);
        }
        self.check(register, Side::Floor, Action::InsertCash)?;
        self.pay_cash(register, c)
    }

    fn charge_cash(&mut self, register: u8, c: Cash) -> Result<Outcome, String> {
        let balance = self.emoney_balance;
        let r = self.reg_mut(register)?;
        let Some(EmoneyTask::Charge { inserted }) = &mut r.emoney else {
            return Err("チャージを選ぶと、お金を受け付けます".into());
        };
        if c.0.iter().any(|&(d, n)| n > 0 && d < 1000) {
            return Err("チャージは千円札・紙幣で入れてください".into());
        }
        if balance + inserted.total() + c.total() > EMONEY_MAX {
            return Err(format!(
                "チャージすると残高の上限（{EMONEY_MAX}円）を超えます"
            ));
        }
        inserted.merge(&c);
        done(format!(
            "チャージ {}円\n電子マネーをかざしてください",
            inserted.total()
        ))
    }

    fn tap_emoney_task(
        &mut self,
        register: u8,
        method: Option<PaymentMethod>,
    ) -> Result<Outcome, String> {
        if method.is_some_and(|m| m != PaymentMethod::Emoney) {
            return Err("電子マネーをかざしてください".into());
        }
        let balance = self.emoney_balance;
        let r = self.reg_mut(register)?;
        let paying_emoney = r.txn.paying && r.txn.method == Some(PaymentMethod::Emoney);
        match &mut r.emoney {
            Some(EmoneyTask::Inquiry { shown }) => {
                *shown = true;
                done(format!("電子マネーの残高は {balance}円です"))
            }
            Some(EmoneyTask::Charge { inserted }) => {
                let amount = inserted.total();
                if amount == 0 {
                    return Err("先にチャージする紙幣を入金ボックスに入れてください".into());
                }
                let cash = std::mem::take(inserted);
                r.drawer.cash.merge(&cash);
                r.emoney = None;
                if r.txn.lines.is_empty() && !r.txn.paying {
                    r.end_txn();
                }
                self.emoney_balance += amount;
                let now = self.emoney_balance;
                done(if paying_emoney {
                    format!("{amount}円チャージしました（残高 {now}円）\nもう一度電子マネーをかざしてください")
                } else {
                    format!("{amount}円チャージしました（残高 {now}円）")
                })
            }
            Some(EmoneyTask::Menu) => Err("チャージか残高確認を選んでください".into()),
            None => Err("電子マネーの手続きはしていません".into()),
        }
    }

    fn claim(&mut self, register: u8, side: Side) -> Result<Outcome, String> {
        let r = self.reg(register).ok_or("レジがありません")?;
        let c = r.context(&self.age_rules);
        match active_side(&c) {
            Some(s) if s != side => Err(if c.menu_open {
                "もう一方の画面で店舗メニューを操作中です"
            } else if c.staff != StaffState::Ready {
                "スタッフバーコードでログインしてください"
            } else if c.floor_turn {
                "お客様がお支払い中です"
            } else {
                "もう一方の画面で操作中です"
            }
            .into()),
            _ => Ok(Outcome::default()),
        }
    }

    fn insert(&mut self, register: u8, amount: u32) -> Result<Outcome, String> {
        if amount == 0 {
            return Err("金額を入力してください".into());
        }
        let menu = self.reg(register).ok_or("レジがありません")?.menu;
        match menu.map(|m| (m.screen, m.exchange_to)) {
            Some((MenuScreen::Deposit, _)) => self.cash_in(register, CashInKind::Deposit, amount),
            Some((MenuScreen::Changer, to)) => self.exchange(register, amount, to),
            Some(_) => Err("この画面ではお金を受け付けません".into()),
            None if self.reg(register).is_some_and(|r| r.emoney.is_some()) => {
                self.charge_cash(register, Cash::from_amount(amount))
            }
            None => {
                self.check(register, Side::Floor, Action::InsertCash)?;
                self.pay_cash(register, Cash::from_amount(amount))
            }
        }
    }

    fn exchange(&mut self, register: u8, amount: u32, to: u32) -> Result<Outcome, String> {
        self.check_active(register, Action::CashIn)?;
        if !amount.is_multiple_of(to) {
            return Err(format!("{to}円単位で入れてください"));
        }
        let now = self.now;
        let r = self.reg_mut(register)?;
        let staff = r.staff.map_or("?", |s| s.account.name);
        let out = r.drawer.take_exact(to, amount / to)?;
        r.drawer.put(amount);
        r.outlet.merge(&out);
        self.audit.push(AuditEntry {
            at: now,
            register,
            staff,
            operation: "両替",
            amount,
            result: "実行".into(),
        });
        done(format!(
            "{amount}円を {to}円×{} に両替しました\n出金ボックスから取り出してください",
            amount / to
        ))
    }

    fn pay_cash(&mut self, register: u8, c: Cash) -> Result<Outcome, String> {
        let now = self.now;
        let r = self.reg_mut(register)?;
        r.txn.method = Some(PaymentMethod::Cash);
        r.txn.inserted.merge(&c);
        r.txn.inserted_at = now;
        let paid = r.txn.inserted.total();
        let total = r.txn.due();
        if paid < total {
            return done(format!("{paid}円 投入（あと {}円）", total - paid));
        }
        done(format!(
            "{paid}円 投入\n{}秒の無操作で、お支払いを確定します",
            INSERT_DONE_MS / 1000
        ))
    }

    fn finish_insert(&mut self, register: u8) -> Result<Outcome, String> {
        self.check(register, Side::Floor, Action::InsertCash)?;
        self.finish_insert_auto(register)
    }

    fn finish_insert_auto(&mut self, register: u8) -> Result<Outcome, String> {
        let r = self.reg_mut(register)?;
        let paid = r.txn.inserted.total();
        if paid == 0 {
            return Err("お金を入れてください".into());
        }
        let total = r.txn.due();
        if paid < total {
            return Err(format!("あと {}円 入れてください", total - paid));
        }
        let inserted = r.txn.inserted.clone();
        self.settle(register, PaymentMethod::Cash, paid, inserted)
    }

    fn settle(
        &mut self,
        register: u8,
        method: PaymentMethod,
        paid: u32,
        inserted: Cash,
    ) -> Result<Outcome, String> {
        self.receipts += 1;
        let no = self.receipts;
        let now = self.now;
        let rates = self.tax.display_rates();
        let rounding = self.tax.rounding;
        let point_before = self
            .reg(register)
            .and_then(|r| r.txn.point_card.as_deref())
            .map_or(0, |no| self.point_balance(no));
        let r = self.reg_mut(register)?;
        let total = r.txn.total();
        let due = r.txn.due();
        for (d, n) in &inserted.0 {
            r.drawer.cash.add(*d, *n);
        }
        let change = match r.drawer.take(paid - due, true) {
            Ok(c) => c,
            Err(e) => {
                for (d, n) in &inserted.0 {
                    if let Some(x) = r.drawer.cash.0.iter_mut().find(|(x, _)| x == d) {
                        x.1 -= n;
                    }
                }
                self.receipts -= 1;
                return Err(format!("{e}\nスタッフをお呼びください"));
            }
        };
        // チケットはお渡しの確認が済むまでレシートもお釣りも出さない
        if r.txn.lines.iter().any(|l| l.tickets() > 0) {
            r.held_change.merge(&change);
        } else {
            r.outlet.merge(&change);
        }
        r.end_txn();
        let txn = std::mem::take(&mut r.txn);
        let slips = txn.bill_slips();
        r.bill_handover = (slips > 0).then_some(slips);
        // 控え伝票は伝票ごとに1枚。複数口で続けた荷物は1個目の伝票にまとまる
        let copies = txn
            .lines
            .iter()
            .filter(|l| l.parcel.as_ref().is_some_and(|p| !p.continued))
            .count() as u32;
        r.parcel_handover = (copies > 0).then_some(copies);
        // チケットのお渡しが済むまで次の取引は始められないので、ここに残っているチケットはない
        r.ticket_handover.extend(
            txn.lines
                .iter()
                .filter(|l| l.tickets() > 0)
                .map(|l| TicketRow {
                    line_id: no * 1000 + l.id,
                    code: l.code,
                    name: l.name,
                    issued: l.tickets(),
                }),
        );
        let has_tickets = !r.ticket_handover.is_empty();
        // 払込票は払込票ごとに確認済み。通常のお買い物はレシートの税抜金額で判定する
        let base = total.saturating_sub(txn.taxes(&rates, rounding).iter().map(|t| t.tax).sum());
        let credit = method == PaymentMethod::Credit && txn.prepaid == 0;
        r.receipt_stamp = (slips == 0 && !credit && stamp_duty(base) > 0).then_some(ReceiptStamp {
            stamp: stamp_duty(base),
            base,
        });
        let stamp_call = r.receipt_stamp.is_some() && r.staff_state() != StaffState::Ready;
        r.pickup_handover = txn
            .lines
            .iter()
            .find_map(|l| l.pickup.as_ref())
            .map(|p| p.no.clone());
        // ポイントで払い切ったときも、その分にはポイントを付けない
        let points_used = txn.points_used()
            + if method == PaymentMethod::Points {
                due
            } else {
                0
            };
        let earned = if txn.point_card.is_some() {
            txn.point_eligible().saturating_sub(points_used) / YEN_PER_POINT
        } else {
            0
        };
        let receipt = Receipt {
            no,
            at: now,
            total,
            method: match (txn.prepaid_method.filter(|_| txn.prepaid > 0), method) {
                (Some(PaymentMethod::Points), PaymentMethod::Emoney) => "ポイント利用・電子マネー",
                (Some(PaymentMethod::Points), PaymentMethod::Qr) => "ポイント利用・バーコード決済",
                (Some(PaymentMethod::Points), PaymentMethod::Credit) => {
                    "ポイント利用・クレジットカード"
                }
                (Some(PaymentMethod::Points), _) => "ポイント利用・現金",
                (Some(PaymentMethod::Emoney), _) => "電子マネー・現金",
                (Some(PaymentMethod::Qr), _) => "バーコード決済・現金",
                (Some(PaymentMethod::Credit), _) => "クレジットカード・現金",
                _ if txn.free()
                    && txn
                        .lines
                        .iter()
                        .any(|l| l.parcel.as_ref().is_some_and(|p| p.collect)) =>
                {
                    "着払い"
                }
                _ if txn.free() => "お支払いなし",
                _ => method.label(),
            },
            paid,
            change_total: change.total(),
            change,
            items: txn.lines.iter().map(|l| l.qty).sum(),
            points: earned,
            points_used,
            point_balance: txn.point_card.as_ref().map(|_| point_before + earned),
            point_card: txn.point_card,
        };
        let msg = if receipt.change_total > 0 {
            format!("お支払いが完了しました\nおつり {}円", receipt.change_total)
        } else {
            "お支払いが完了しました".to_string()
        };
        let card = receipt.point_card.clone();
        r.last_receipt = Some(receipt);
        if let Some(no) = card {
            self.add_points(&no, earned);
        }
        for k in [
            CallKind::AgeCheck,
            CallKind::FastFood,
            CallKind::Service,
            CallKind::Tobacco,
            CallKind::Voucher,
            CallKind::Bill,
            CallKind::Emoney,
            CallKind::CashOnly,
        ] {
            self.calls.resolve(register, k, now);
        }
        if has_tickets {
            self.ticket_queue.push_back(register);
            self.issue_next_tickets();
        }
        if stamp_call {
            self.calls
                .raise(register, CallKind::ReceiptStamp, now, "レシート");
            return done(format!(
                "{msg}\nレシートに収入印紙を貼るためスタッフをお呼びしました"
            ));
        }
        done(msg)
    }

    fn open_menu(
        &mut self,
        register: u8,
        screen: Option<MenuScreen>,
        exchange_to: Option<u32>,
    ) -> Result<Outcome, String> {
        let r = self.reg(register).ok_or("レジがありません")?;
        if r.staff_state() != StaffState::Ready {
            return Err("店舗メニューはログインしたスタッフだけが使えます".into());
        }
        let r = self.reg_mut(register)?;
        // 廃棄登録・FF鮮度管理の画面を離れるときは、登録しかけた明細がないこと（取消しで取り消す）
        if r.txn.purpose != TxnPurpose::Sale {
            if r.busy() {
                return Err(STOCK_LEAVE.into());
            }
            r.txn = Txn::default();
        }
        let Some(screen) = screen else {
            r.menu = None;
            return Ok(Outcome::default());
        };
        // 保留した取引があるあいだも取引中
        if !r.idle() || r.on_hold.is_some() {
            return Err("取引中は店舗メニューを開けません".into());
        }
        r.txn.purpose = TxnPurpose::of(screen);
        let to = exchange_to
            .or(r.menu.map(|m| m.exchange_to))
            .unwrap_or(1_000);
        if !is_valid_denomination(to) {
            return Err("使えない金種です".into());
        }
        r.menu = Some(Menu {
            screen,
            exchange_to: to,
        });
        Ok(Outcome::default())
    }

    fn require_cash_menu(&self, register: u8) -> Result<(), String> {
        let r = self.reg(register).ok_or("レジがありません")?;
        if r.menu.is_some() {
            Ok(())
        } else {
            Err("お金の出し入れは、レジカウンター側の画面の店舗メニューで行います".into())
        }
    }

    fn cash_out(
        &mut self,
        register: u8,
        kind: CashOutKind,
        amount: u32,
        password: &str,
    ) -> Result<Outcome, String> {
        self.check_active(register, Action::CashOut)?;
        self.require_cash_menu(register)?;
        if amount == 0 {
            return Err("金額を入力してください".into());
        }
        self.auth.verify_store(password, self.now)?;
        let now = self.now;
        let staff = self
            .reg(register)
            .and_then(|r| r.staff)
            .map_or("?", |s| s.account.name);
        let log = |s: &mut Store, result: String| {
            s.audit.push(AuditEntry {
                at: now,
                register,
                staff,
                operation: kind.label(),
                amount,
                result,
            });
        };
        let r = self.reg_mut(register)?;
        match r.drawer.take(amount, false) {
            Ok(c) => {
                r.outlet.merge(&c);
                log(self, "実行".into());
                done(format!(
                    "{} {amount}円を出金しました\n出金ボックスから取り出してください",
                    kind.label()
                ))
            }
            Err(e) => {
                log(self, format!("失敗：{e}"));
                Err(e)
            }
        }
    }

    fn print_exchange_plan(
        &mut self,
        register: u8,
        unavailable: Vec<u32>,
    ) -> Result<Outcome, String> {
        self.check_active(register, Action::CashIn)?;
        self.require_cash_menu(register)?;
        let drawers: Vec<(u8, Cash)> = self
            .registers
            .iter()
            .map(|r| (r.id, r.drawer.cash.clone()))
            .collect();
        let plan = exchange_plan::plan_from(&drawers, &unavailable, Some(register));
        let staff = self
            .reg(register)
            .and_then(|r| r.staff)
            .map_or("?", |s| s.account.id);
        let no = self.exchange.as_ref().map_or(1, |p| p.no + 1);
        let empty = plan.is_empty();
        self.exchange = Some(PrintedPlan {
            no,
            at: self.now,
            register,
            staff,
            plan,
        });
        done(if empty {
            "どのレジの在高も目安の範囲にあります\n両替は要りません".to_string()
        } else {
            "釣銭調整の手順をレシートに出力しました".to_string()
        })
    }

    fn cash_in(&mut self, register: u8, kind: CashInKind, amount: u32) -> Result<Outcome, String> {
        self.check_active(register, Action::CashIn)?;
        self.require_cash_menu(register)?;
        if amount == 0 {
            return Err("金額を入力してください".into());
        }
        let now = self.now;
        let r = self.reg_mut(register)?;
        let staff = r.staff.map_or("?", |s| s.account.name);
        r.drawer.put(amount);
        self.audit.push(AuditEntry {
            at: now,
            register,
            staff,
            operation: kind.label(),
            amount,
            result: "実行".into(),
        });
        done(format!("{} {amount}円を入金しました", kind.label()))
    }

    pub fn snapshot(&self) -> Snapshot {
        let now = self.now;
        let sos = self.registers.iter().any(|r| r.emergency.is_some());
        Snapshot {
            now,
            registers: self
                .registers
                .iter()
                .map(|r| self.register_view(r))
                .collect(),
            bells: self
                .bells
                .iter()
                .map(|m| BellView {
                    id: m.id.clone(),
                    kind: m.kind,
                    // 非常事態モードのあいだは、届く呼び鈴が解除まで鳴り続ける（警報音は画面側）
                    buzzing: m.buzzing(now) || (sos && m.bell_on && !m.offline),
                    link_ok: m.rx_ok(now),
                    rings: m.rings,
                    offline: m.offline,
                    bell_on: m.bell_on,
                })
                .collect(),
            bell_links: self
                .bells
                .iter()
                .map(|m| BellLink {
                    id: m.id.clone(),
                    link_ok: m.link_ok(now),
                    acked_seq: m.acked_seq,
                    sent: m.sent,
                    retries: m.retries,
                })
                .collect(),
            signal: self.signal,
            calls: self.calls.open.clone(),
            call_history: self.calls.history.clone(),
            age_rules: AgeRulesView {
                rules: self.age_rules.rules.clone(),
                history: self.age_rules.history.clone(),
            },
            audit: self.audit.clone(),
            ff_stock: self.ff_menu(),
            ff_batches: self
                .ff_batches
                .iter()
                .filter_map(|b| {
                    Some(FfBatchView {
                        code: b.code,
                        name: catalog::find(b.code)?.name,
                        made: b.made,
                        made_at: b.made_at,
                        sell_by: b.sell_by,
                        expired: b.expired(now),
                        sold_out: b.left == 0,
                    })
                })
                .collect(),
            floor_nav: catalog::NAV
                .iter()
                .map(|b| NavButtonView {
                    key: b.key,
                    label: b.label,
                    call: self.age_rules.floor_calls(b.key),
                    tabs: b
                        .tabs
                        .iter()
                        .map(|t| NavTabView {
                            key: t.key,
                            label: t.label,
                            call: self.age_rules.floor_calls(t.key),
                            codes: t.codes.to_vec(),
                        })
                        .collect(),
                })
                .collect(),
            bell_loss: self.bell_loss,
            accounts: ACCOUNTS
                .iter()
                .map(|a| AccountView {
                    barcode: format!("{}{}", catalog::STAFF_PREFIX, a.id),
                    id: a.id,
                    name: a.name,
                    role: a.role,
                })
                .collect(),
            catalog: CATALOG
                .iter()
                .filter(|p| p.category != Category::FastFood)
                .map(|p| CatalogItem {
                    code: p.code,
                    name: p.name,
                    price: p.price,
                    category: p.category,
                    category_label: p.category.label(),
                    age: self.age_rules.age_for(p.code, p.category),
                    legal_age: self.age_rules.legal_age_for(p.code, p.category),
                    store_age: self.age_rules.store_age_for(p.code),
                    limit: self.age_rules.limit_for(p.code),
                    tax_class: self.tax.class_for(p.code).id.clone(),
                    tickets: p.tickets,
                    fresh: p.fresh,
                    dates: p.dates,
                })
                .collect(),
            tax: TaxView {
                classes: self
                    .tax
                    .classes
                    .iter()
                    .map(|c| TaxClassView {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        kind: c.kind,
                        kind_label: c.kind.label(),
                        rate_bp: c.rate_bp,
                        rate: tax::rate_label(c.rate_bp),
                    })
                    .collect(),
                invoice_no: self.tax.invoice_no.clone(),
                rounding: self.tax.rounding,
            },
            categories: Category::ALL.iter().map(|c| (*c, c.label())).collect(),
            emoney_balance: self.emoney_balance,
            exchange_plan: self.exchange.clone(),
            locker: self
                .locker
                .iter()
                .map(|sl| {
                    let p = catalog::find(sl.code);
                    locker::SlotView {
                        no: sl.no,
                        code: sl.code,
                        name: locker::name_of(sl.code),
                        price: p.map_or(0, |p| p.price),
                        stock: sl.stock,
                        age: self.locker_age(sl.code).map(|(a, _)| a),
                        open_for: self
                            .registers
                            .iter()
                            .find(|r| r.txn.locker.open == Some(sl.no))
                            .map(|r| r.id),
                        asked_by: self
                            .registers
                            .iter()
                            .find(|r| r.txn.locker.ask == Some(sl.no))
                            .map(|r| r.id),
                    }
                })
                .collect(),
            cash_bands: exchange_plan::BANDS.to_vec(),
        }
    }

    fn ff_menu(&self) -> Vec<FfMenuItem> {
        FF_MENU
            .iter()
            .filter_map(|&(code, tab)| {
                let p = catalog::find(code)?;
                let level = if catalog::is_made_to_order(code) {
                    StockLevel::MadeToOrder
                } else {
                    StockLevel::of(self.ff_left(code))
                };
                Some(FfMenuItem {
                    code: p.code,
                    name: p.name,
                    price: p.price,
                    level,
                    tab,
                    tab_label: tab.label(),
                })
            })
            .collect()
    }

    fn register_view(&self, r: &Register) -> RegisterView {
        let c = r.context(&self.age_rules);
        let t = &r.txn;
        let taxes = t.taxes(&self.tax.display_rates(), self.tax.rounding);
        let c_side = active_side(&c).unwrap_or(Side::Floor);
        let actions = |side: Side, list: &[Action]| {
            list.iter()
                .map(|&a| {
                    let side = fixed_side(a).unwrap_or(side);
                    let res = permitted(side, a, &c);
                    ActionState {
                        action: a,
                        allowed: res.is_ok(),
                        reason: res.err(),
                    }
                })
                .collect::<Vec<_>>()
        };
        let total = t.total();
        let inserted = t.inserted.total();
        let settle_in_ms = (t.paying
            && t.method == Some(PaymentMethod::Cash)
            && r.emoney.is_none()
            && inserted > 0
            && inserted >= t.due())
        .then(|| (t.inserted_at + INSERT_DONE_MS).saturating_sub(self.now));
        let coupons: Vec<CouponView> = t
            .coupon_uses()
            .into_iter()
            .map(|(id, c, u)| CouponView {
                id,
                code: c.code,
                name: c.name,
                target_name: catalog::find(c.target).map_or("", |p| p.name),
                kind: c.kind,
                discount: u.map(|(yen, _, _)| yen),
                line_id: u.map(|(_, _, line)| line),
            })
            .collect();
        let returned: Vec<ReturnedCoupon> = t
            .returned
            .iter()
            .map(|&(name, unmatched)| ReturnedCoupon { name, unmatched })
            .collect();
        let calls = self.calls.for_register(r.id);
        let staff_called = !calls.is_empty() && c.staff != StaffState::Ready;
        let waiting = staff_called
            .then(|| calls.iter().map(|c| c.created_at).min())
            .flatten()
            .map(|t0| self.now.saturating_sub(t0));
        let staff = r.staff.map(|s| s.account);
        let bell_down = self
            .bells
            .iter()
            .filter(|m| m.bell_on && !m.link_ok(self.now))
            .map(|m| m.id.clone())
            .collect();

        let sale = t.purpose == TxnPurpose::Sale;
        let lines: Vec<CounterLine> = t
            .lines
            .iter()
            .map(|l| CounterLine {
                line: l.clone(),
                amount: l.amount(),
                age: l.age(&self.age_rules).filter(|_| sale),
                age_checked: t.line_age_checked(
                    l.age(&self.age_rules),
                    self.age_rules.legal_age_for(l.code, l.category).is_some(),
                ),
                limit: self.age_rules.limit_for(l.code).filter(|_| sale),
                limit_hit: t.limit_hit.contains(&l.code),
                fresh: l.is_fresh(),
                expired: sale && l.is_expired(),
                dates: catalog::find(l.code).and_then(|p| p.dates),
                tickets: l.tickets(),
            })
            .collect();

        let floor_lines = t
            .lines
            .iter()
            .map(|l| FloorLine {
                id: l.id,
                touched: l.touched,
                name: l.name,
                qty: l.qty,
                ff_base: l.ff_base,
                amount: l.amount(),
                age: l.age(&self.age_rules),
                age_checked: t.line_age_checked(
                    l.age(&self.age_rules),
                    self.age_rules.legal_age_for(l.code, l.category).is_some(),
                ),
                limit: self.age_rules.limit_for(l.code),
                limit_hit: t.limit_hit.contains(&l.code),
                cash_only: l.cash_only,
                pickup: l.is_pickup(),
                parcel: l.is_parcel(),
                fresh: l.is_fresh(),
                expired: l.is_expired(),
                dates: catalog::find(l.code).and_then(|p| p.dates),
                tickets: l.tickets(),
                kind: l.kind,
            })
            .collect();

        let bell_dead = !self.bells.iter().any(|m| m.bell_on && m.link_ok(self.now));
        RegisterView {
            id: r.id,
            bell_dead,
            emergency: r.emergency.is_some(),
            emergency_since: r.emergency,
            emergency_log: r.emergency_log.map(|(started_at, ended_at)| EmergencyLog {
                started_at,
                ended_at,
            }),
            active_side: active_side(&c),
            lamp: waiting.is_some(),
            call_waiting_ms: waiting,
            ring_volume: waiting.map_or(0.0, ring_volume),
            tobacco_asked: r.mode == Mode::StaffOperated && t.tobacco_asked,
            locker: {
                let l = &t.locker;
                let code = l
                    .open
                    .or(l.ask)
                    .and_then(|n| self.locker.iter().find(|s| s.no == n))
                    .map(|s| s.code);
                locker::LockerView {
                    ask: l.ask,
                    remote: l.remote,
                    open: l.open,
                    hand: l.hand.clone(),
                    name: code.map(locker::name_of),
                    age: code.and_then(|c| self.locker_age(c)).map(|(a, _)| a),
                }
            },
            waiting_calls: if r.mode == Mode::SelfOperated {
                self.waiting_calls(r.id)
            } else {
                vec![]
            },
            mode: r.mode,
            mode_label: r.mode.label(),
            outlet: r.outlet.total(),
            outlet_detail: r.outlet.0.clone(),
            menu: r.menu,
            purpose: t.purpose,
            paused: r.paused,
            idle_voids: !r.idle() || r.on_hold.is_some(),
            held: r.on_hold.is_some(),
            idle_revert_in: ((r.mode != Mode::SelfOperated || !r.idle()) && r.menu.is_none())
                .then(|| r.idle_revert_in(self.now, IDLE_REVERT_MS)),
            change_left: r
                .outlet_since
                .is_some_and(|t| self.now.saturating_sub(t) >= r.change_timers().0),
            counter: CounterView {
                state: c.staff,
                staff: staff.map(|a| a.id),
                role: staff.map(|a| a.role),
                phase: c.phase,
                lines,
                total,
                taxes: taxes.clone(),
                coupons: coupons.clone(),
                point_card: t.point_card.clone(),
                required_age: t.required_age.filter(|_| t.paying || t.age_early),
                age_official_id: t.age_official_id(&self.age_rules),
                age_choice_pending: c.age_choice_pending,
                age_early: t.age_early,
                confiscated: t
                    .confiscated
                    .iter()
                    .map(|&(name, qty)| Confiscated { name, qty })
                    .collect(),
                ff_collect: t
                    .ff_collect
                    .iter()
                    .map(|&(name, qty)| Confiscated { name, qty })
                    .collect(),
                passed: t.passed,
                id_pending: c.id_pending,
                coupon_unmatched: c.coupon_unmatched,
                returned: returned.clone(),
                bills: t.bill_rows(),
                bill_unchecked: c.bill_unchecked,
                stamp_pending: c.stamp_pending,
                point_pending: c.point_pending,
                parcel_ask: c.parcel_ask,
                method: t.method,
                inserted,
                settle_in_ms,
                due: t.due().saturating_sub(inserted),
                payment_blocker: c.payment_blocker(),
                calls,
                actions: actions(c_side, ACTIONS),
                drawer_total: r.drawer.cash.total(),
                drawer: r.drawer.cash.0.clone(),
                bell_down,
            },
            floor: FloorView {
                phase: c.phase,
                lines: floor_lines,
                coupons,
                coupon_unmatched: c.coupon_unmatched,
                returned,
                total,
                taxes: taxes.clone(),
                inserted,
                settle_in_ms,
                due: t.due().saturating_sub(inserted),
                point_card: t.point_card.is_some(),
                point_pending: c.point_pending,
                parcel_ask: c.parcel_ask,
                bills: t.bill_rows(),
                bill_unchecked: c.bill_unchecked,
                stamp_pending: c.stamp_pending,
                staff_called,
                age_wait: t
                    .required_age
                    .filter(|_| c.age_choice_pending && r.mode != Mode::StaffOperated),
                staff_present: c.staff == StaffState::Ready,
                method: t.method,
                payment_blocker: c.payment_blocker(),
                actions: actions(c_side, ACTIONS),
            },
            emoney: r.emoney.as_ref().map(|e| match e {
                EmoneyTask::Menu => EmoneyView {
                    kind: EmoneyKind::Menu,
                    inserted: 0,
                    balance: None,
                },
                EmoneyTask::Inquiry { shown } => EmoneyView {
                    kind: EmoneyKind::Inquiry,
                    inserted: 0,
                    balance: shown.then_some(self.emoney_balance),
                },
                EmoneyTask::Charge { inserted } => EmoneyView {
                    kind: EmoneyKind::Charge,
                    inserted: inserted.total(),
                    balance: None,
                },
            }),
            emoney_short: t.emoney_short.then_some(self.emoney_balance),
            emoney_partial: t
                .emoney_partial
                .then_some(self.emoney_balance.min(t.cashless_due())),
            emoney_partial_ok: t.emoney_partial_ok,
            points: {
                let balance = t.point_card.as_deref().map(|no| self.point_balance(no));
                PointsView {
                    eligible: t.has_point_goods(),
                    balance,
                    usable: balance.map_or(0, |b| b.min(t.points_due())),
                    earn: t.points_to_earn(),
                    used: t.points_used(),
                    fraction: t.due() % FRACTION_UNIT,
                }
            },
            prepaid: t.prepaid,
            prepaid_method: t
                .prepaid_method
                .filter(|_| t.prepaid > 0)
                .map(PaymentMethod::label),
            cash_only: t.cash_only(),
            cashless_due: t.cashless_due(),
            unavailable: [
                PaymentMethod::Emoney,
                PaymentMethod::Qr,
                PaymentMethod::Credit,
                PaymentMethod::Points,
            ]
            .into_iter()
            .filter_map(|m| {
                let empty = m == PaymentMethod::Points
                    && t.point_card
                        .as_deref()
                        .is_some_and(|no| self.point_balance(no) == 0);
                t.method_refusal(m)
                    .or(empty.then_some(NO_POINT_BALANCE))
                    .map(|reason| Unavailable { method: m, reason })
            })
            .collect(),
            last_receipt: r.last_receipt.clone(),
            bill_handover: r.bill_handover,
            parcel_handover: r.parcel_handover,
            ticket_handover: r.ticket_handover.clone(),
            tickets_issued: r.tickets_issued,
            tickets_received: r.tickets_received,
            tickets_handed: r.tickets_handed,
            tickets_ahead: self
                .ticket_queue
                .iter()
                .position(|&id| id == r.id)
                .unwrap_or(0),
            pickup_handover: r.pickup_handover.clone(),
            receipt_stamp: r.receipt_stamp,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ActionState {
    pub action: Action,
    pub allowed: bool,
    pub reason: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CounterLine {
    #[serde(flatten)]
    pub line: Line,
    pub amount: u32,
    pub age: Option<u8>,
    pub age_checked: bool,
    pub limit: Option<u32>,
    /// 販売個数の上限を超えて登録しようとした（個数制限のフラグ）
    pub limit_hit: bool,
    /// 日配食品（数量を増やせない）
    pub fresh: bool,
    /// 販売期限切れ（回収（取り消す）までお会計に進めない）
    pub expired: bool,
    /// 販売期限・賞味期限（いまからの分）
    pub dates: Option<catalog::Dates>,
    /// チケットの発券枚数（チケットでなければ 0）
    pub tickets: u32,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FloorLine {
    pub id: u32,
    pub touched: u32,
    pub name: &'static str,
    pub qty: u32,
    pub ff_base: u32,
    pub amount: u32,
    pub age: Option<u8>,
    pub age_checked: bool,
    pub limit: Option<u32>,
    /// 販売個数の上限を超えて登録しようとした（個数制限のフラグ）
    pub limit_hit: bool,
    pub cash_only: bool,
    pub pickup: bool,
    pub parcel: bool,
    pub fresh: bool,
    pub expired: bool,
    pub dates: Option<catalog::Dates>,
    pub tickets: u32,
    #[serde(flatten)]
    pub kind: LineKind,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CounterView {
    pub state: StaffState,
    /// 担当スタッフの番号（「001」）。見出しが「スタッフ」なので名前（スタッフ001）は重ねない（user 2026-11-24）
    pub staff: Option<&'static str>,
    pub role: Option<Role>,
    pub phase: Phase,
    pub lines: Vec<CounterLine>,
    pub total: u32,
    pub taxes: Vec<TaxTotal>,
    pub coupons: Vec<CouponView>,
    pub point_card: Option<String>,
    pub required_age: Option<u8>,
    /// 年確に免許証・マイナンバーカードが要る（法令の年齢制限）。false なら顔写真付きの身分証も可
    pub age_official_id: bool,
    pub age_choice_pending: bool,
    pub age_early: bool,
    pub confiscated: Vec<Confiscated>,
    pub ff_collect: Vec<Confiscated>,
    pub passed: Option<Passed>,
    pub coupon_unmatched: bool,
    pub returned: Vec<ReturnedCoupon>,
    pub id_pending: bool,
    pub bills: Vec<BillRow>,
    pub bill_unchecked: bool,
    pub stamp_pending: bool,
    pub point_pending: bool,
    pub parcel_ask: bool,
    pub method: Option<PaymentMethod>,
    pub inserted: u32,
    pub settle_in_ms: Option<u64>,
    pub due: u32,
    pub payment_blocker: Option<&'static str>,
    pub calls: Vec<Call>,
    pub actions: Vec<ActionState>,
    pub drawer_total: u32,
    pub drawer: Vec<(u32, u32)>,
    pub bell_down: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FloorView {
    pub phase: Phase,
    pub lines: Vec<FloorLine>,
    pub coupons: Vec<CouponView>,
    pub coupon_unmatched: bool,
    pub returned: Vec<ReturnedCoupon>,
    pub total: u32,
    pub taxes: Vec<TaxTotal>,
    pub inserted: u32,
    pub settle_in_ms: Option<u64>,
    pub due: u32,
    pub point_card: bool,
    pub point_pending: bool,
    pub parcel_ask: bool,
    pub bills: Vec<BillRow>,
    pub bill_unchecked: bool,
    pub stamp_pending: bool,
    pub staff_called: bool,
    pub age_wait: Option<u8>,
    pub staff_present: bool,
    pub method: Option<PaymentMethod>,
    pub payment_blocker: Option<&'static str>,
    pub actions: Vec<ActionState>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PointsView {
    /// 付与対象の商品がある（ないときはポイントの確認も表示もしない）
    pub eligible: bool,
    /// 読み取ったカードの残高（ポイント）
    pub balance: Option<u32>,
    /// いま支払いに充てられるポイント（残高と、ポイントを使える商品の金額の小さいほう）
    pub usable: u32,
    /// このお会計で付与する見込みのポイント
    pub earn: u32,
    /// 支払いに使ったポイント
    pub used: u32,
    /// お支払い額の端数（100円未満）。ご利用可能なポイントを超えていれば端数では払えない
    pub fraction: u32,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RegisterView {
    pub id: u8,
    /// 試作：このレジのお客様が使っているロッカー
    pub locker: locker::LockerView,
    /// ON の Bell がどれも通じず、呼び出しが誰にも届かない
    pub bell_dead: bool,
    /// 非常事態モード（セルフ操作モードで呼び鈴に応答がない）
    pub emergency: bool,
    /// 非常事態モードに入った時刻
    pub emergency_since: Option<u64>,
    /// 直前に解除した非常事態モードの発動・解除時刻（解除のレシートの中身、しばらくのあいだだけ）
    pub emergency_log: Option<EmergencyLog>,
    pub active_side: Option<Side>,
    pub lamp: bool,
    pub call_waiting_ms: Option<u64>,
    pub ring_volume: f32,
    pub tobacco_asked: bool,
    /// まだ応答のない呼び出し（セルフ操作モード）。種類を問わず、最下段に呼び出し中の案内を出す
    pub waiting_calls: Vec<CallKind>,
    pub mode: Mode,
    pub mode_label: &'static str,
    pub outlet: u32,
    pub outlet_detail: Vec<(u32, u32)>,
    pub menu: Option<Menu>,
    /// 明細画面で何を登録しているか（お買い物・廃棄登録・FF鮮度管理）
    pub purpose: TxnPurpose,
    pub paused: bool,
    pub idle_revert_in: Option<u64>,
    pub idle_voids: bool,
    /// 保留中の取引がある
    pub held: bool,
    pub change_left: bool,
    pub counter: CounterView,
    pub floor: FloorView,
    pub emoney: Option<EmoneyView>,
    pub emoney_short: Option<u32>,
    pub emoney_partial: Option<u32>,
    pub emoney_partial_ok: bool,
    pub prepaid: u32,
    pub prepaid_method: Option<&'static str>,
    /// ポイント：付与対象の商品があるか・カードの残高・いま充てられる分・このお会計で付与する分
    pub points: PointsView,
    pub cash_only: u32,
    pub cashless_due: u32,
    pub unavailable: Vec<Unavailable>,
    pub last_receipt: Option<Receipt>,
    pub bill_handover: Option<u32>,
    /// お客様控えの伝票をお渡しする枚数（宅配便の決済のあと、スタッフが「お渡し済」を押すまで）
    pub parcel_handover: Option<u32>,
    pub ticket_handover: Vec<TicketRow>,
    /// チケットを発券した（列の先頭に来た）。false のあいだは発券待ち
    pub tickets_issued: bool,
    /// お客様が入力した受け取り枚数
    pub tickets_received: Option<u32>,
    /// スタッフが入力したお渡し枚数
    pub tickets_handed: Option<u32>,
    /// 発券の列で、このレジより先に並んでいるレジの数
    pub tickets_ahead: usize,
    pub pickup_handover: Option<String>,
    pub receipt_stamp: Option<ReceiptStamp>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Unavailable {
    pub method: PaymentMethod,
    pub reason: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct EmoneyView {
    pub kind: EmoneyKind,
    pub inserted: u32,
    pub balance: Option<u32>,
}

pub use crate::bell::BellKind;

/// 起動時の i 台目（0 から）の種類：据え付け端末・可搬性端末・ストアコンピューター、それより多ければ可搬性端末
fn initial_bell(i: u8) -> BellKind {
    match i {
        0 => BellKind::Fixed,
        2 => BellKind::StoreComputer,
        _ => BellKind::Handheld,
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BellView {
    pub id: String,
    pub kind: BellKind,
    pub buzzing: bool,
    pub link_ok: bool,
    pub rings: u64,
    pub offline: bool,
    pub bell_on: bool,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BellLink {
    pub id: String,
    pub link_ok: bool,
    pub acked_seq: u64,
    pub sent: u64,
    pub retries: u64,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AgeRulesView {
    pub rules: Vec<crate::age_rules::AgeRule>,
    pub history: Vec<crate::age_rules::RuleChange>,
}

/// 作り置きがこの数（二桁）以上なら豊富、1〜9 は希薄
pub const FF_PLENTY_STOCK: u32 = 10;
const FF_OUT: &str = "は欠品です（FF ボタンの長押しで予約注文として登録できます）";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum StockLevel {
    /// 作り置きの概念が無い（注文を受けてから作る）
    MadeToOrder,
    Plenty,
    Low,
    Out,
}

impl StockLevel {
    pub fn of(stock: u32) -> Self {
        match stock {
            0 => Self::Out,
            n if n < FF_PLENTY_STOCK => Self::Low,
            _ => Self::Plenty,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FfMenuItem {
    pub code: &'static str,
    pub name: &'static str,
    pub price: u32,
    pub level: StockLevel,
    pub tab: FfTab,
    pub tab_label: &'static str,
}

/// 作り置きの FF の一回分（FF鮮度管理の一覧）。残りの数は画面に出さないので、売り切れたかどうかだけ持つ
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FfBatchView {
    pub code: &'static str,
    pub name: &'static str,
    /// 作り置き数
    pub made: u32,
    pub made_at: u64,
    /// 販売期限（シミュレーターの時刻）
    pub sell_by: u64,
    pub expired: bool,
    pub sold_out: bool,
}

/// 四段目のボタン（セルフ操作モードの売り場側で押すと呼び出しになるかつき）
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NavButtonView {
    pub key: &'static str,
    pub label: &'static str,
    /// セルフ操作モードの売り場側で押すと呼び出し（設定の「呼出し」）
    pub call: bool,
    pub tabs: Vec<NavTabView>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NavTabView {
    pub key: &'static str,
    pub label: &'static str,
    /// セルフ操作モードの売り場側で押すと呼び出し（設定の「呼出し」）
    pub call: bool,
    pub codes: Vec<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AccountView {
    pub id: &'static str,
    pub barcode: String,
    pub name: &'static str,
    pub role: Role,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CatalogItem {
    pub code: &'static str,
    pub name: &'static str,
    pub price: u32,
    pub category: Category,
    pub category_label: &'static str,
    pub age: Option<u8>,
    pub legal_age: Option<u8>,
    pub store_age: Option<u8>,
    pub limit: Option<u32>,
    pub tax_class: String,
    /// チケットの申込券で発券する枚数（チケットでなければ 0）
    pub tickets: u32,
    /// 日配食品
    pub fresh: bool,
    /// 販売期限・賞味期限（いまからの分）
    pub dates: Option<catalog::Dates>,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TaxTotal {
    pub rate_bp: u32,
    pub rate: String,
    pub base: u32,
    pub tax: u32,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TaxClassView {
    pub id: String,
    pub name: String,
    pub kind: TaxKind,
    pub kind_label: &'static str,
    pub rate_bp: u32,
    pub rate: String,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TaxView {
    pub classes: Vec<TaxClassView>,
    pub invoice_no: String,
    pub rounding: Rounding,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Snapshot {
    pub now: u64,
    pub registers: Vec<RegisterView>,
    pub bells: Vec<BellView>,
    pub bell_links: Vec<BellLink>,
    pub signal: BellSignal,
    pub calls: Vec<Call>,
    pub call_history: Vec<ResolvedCall>,
    pub age_rules: AgeRulesView,
    pub audit: Vec<AuditEntry>,
    pub ff_stock: Vec<FfMenuItem>,
    /// FF鮮度管理で登録した作り置き（古い順）。販売期限の切れた回は、廃棄して残りがなくなるまで残る
    pub ff_batches: Vec<FfBatchView>,
    pub floor_nav: Vec<NavButtonView>,
    pub bell_loss: u8,
    pub accounts: Vec<AccountView>,
    pub catalog: Vec<CatalogItem>,
    pub tax: TaxView,
    pub categories: Vec<(Category, &'static str)>,
    pub emoney_balance: u32,
    /// 最後にレシートに出した両替の段取り
    pub exchange_plan: Option<PrintedPlan>,
    /// 釣銭機の在高の目安（ニアエンプティ・ニアフル）
    pub cash_bands: Vec<Band>,
    /// 試作：電子錠のロッカーの枠
    pub locker: Vec<locker::SlotView>,
}
