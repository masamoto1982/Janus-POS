// 生成物：手で編集しない（pos/core の型から `npm run gen:types` で作り直す）

export type AccountView = { id: string, barcode: string, name: string, role: Role, };

export type Action = "scan" | "register_ff" | "check_handover" | "complete_service" | "parcel_next" | "remove_line" | "remove_coupon" | "checkout" | "back_to_registering" | "select_payment" | "confirm_point_card" | "choose_age_check" | "early_age_check" | "check_bill" | "affix_stamp" | "affix_receipt_stamp" | "hand_over_bills" | "receive_tickets" | "hand_tickets" | "insert_cash" | "tap_emoney" | "call_staff" | "void_transaction" | "logout" | "pause" | "cash_out" | "cash_in" | "emoney" | "resolve_emoney_short";

export type ActionState = { action: Action, allowed: boolean, reason: string | null, };

export type AgeRule = { id: number, target: RuleTarget, label: string, min_age: number, legal: boolean, };

export type AgeRulesView = { rules: Array<AgeRule>, history: Array<RuleChange>, };

export type AuditEntry = { at: number, register: number, staff: string, operation: string, amount: number, result: string, };

/**
 * 金種ごとの在高の目安。`low` を下回るとニアエンプティ、`high` を上回るとニアフル。段取りは `target` に戻す
 */
export type Band = { denomination: number, low: number, target: number, high: number, };

/**
 * Bell の端末の種類。据え付け端末と可搬性端末はシミュレーターの「+」で足せる（user 2026-11-24）、ストアコンピューターは一台だけ
 */
export type BellKind = "fixed" | "handheld" | "store_computer";

export type BellLink = { id: string, link_ok: boolean, acked_seq: number, sent: number, retries: number, };

export type BellSignal = { seq: number, held: number, presses: number, };

export type BellView = { id: string, kind: BellKind, buzzing: boolean, link_ok: boolean, rings: number, offline: boolean, bell_on: boolean, };

export type BillRow = { line_id: number, code: string, name: string, amount: number, slip_no: string, checked: boolean, 
/**
 * 領収証に貼る収入印紙の額（要らない払込票は 0）
 */
stamp: number, 
/**
 * 収入印紙の貼り付けを確認した
 */
stamped: boolean, };

export type Call = { id: number, register: number, kind: CallKind, label: string, 
/**
 * 用件（[`CallKind::topic`]）
 */
topic: string, created_at: number, detail: string, };

export type CallKind = "customer_help" | "change_left";

export type CallTopic = "sos";

export type Cash = Array<[number, number]>;

export type CashInKind = "deposit" | "changer_refill";

export type CashOutKind = "expense" | "emergency" | "pickup" | "changer_collect";

export type CatalogItem = { code: string, name: string, price: number, category: Category, category_label: string, age: number | null, legal_age: number | null, store_age: number | null, limit: number | null, tax_class: string, 
/**
 * チケットの申込券で発券する枚数（チケットでなければ 0）
 */
tickets: number, 
/**
 * 日配食品
 */
fresh: boolean, 
/**
 * 販売期限・賞味期限（いまからの分）
 */
dates: Dates | null, };

export type Category = "food" | "drink" | "daily" | "newspaper" | "magazine" | "alcohol" | "tobacco" | "smoking_goods" | "adult_book" | "adult_goods" | "lottery" | "fireworks" | "fast_food" | "bag" | "service" | "stamp" | "voucher";

/**
 * 最後に出した電子マネーのチャージのレシート
 */
export type ChargeReceipt = { slip: string, dated: string, register: number, amount: number, balance: number, };

export type Command = { "type": "scan", register: number, side: Side, code: string, } | { "type": "register_ff", register: number, side?: Side, code: string, qty: number, force?: boolean, } | { "type": "check_ff", register: number, side: Side, line_id: number, handed: number, } | { "type": "complete_service", register: number, line_id: number, amount: number, } | { "type": "parcel_length", register: number, line_id: number, sum_cm: number, } | { "type": "parcel_size", register: number, line_id: number, sum_cm: number, weight_g: number, } | { "type": "parcel_postal", register: number, line_id: number, postal: string, } | { "type": "parcel_back", register: number, line_id: number, } | { "type": "parcel_next", register: number, more: boolean, } | { "type": "pickup_handover", register: number, } | { "type": "pickup_found", register: number, found?: boolean | null, } | { "type": "remove_line", register: number, side: Side, line_id: number, } | { "type": "cancel_item", register: number, side: Side, code: string, } | { "type": "set_qty", register: number, side: Side, line_id: number, qty: number, } | { "type": "remove_coupon", register: number, side: Side, coupon_id: number, } | { "type": "dismiss_returned", register: number, } | { "type": "touch", register: number, side?: Side, } | { "type": "checkout", register: number, side: Side, } | { "type": "back_to_registering", register: number, side: Side, } | { "type": "select_payment", register: number, side: Side, method: PaymentMethod, } | { "type": "choose_age_check", register: number, side?: Side, id_check: boolean, } | { "type": "early_age_check", register: number, side?: Side, start: boolean, } | { "type": "dismiss_confiscated", register: number, } | { "type": "dismiss_ff_collect", register: number, } | { "type": "dismiss_passed", register: number, } | { "type": "check_bill", register: number, side?: Side, line_id: number, checked: boolean, } | { "type": "affix_receipt_stamp", register: number, side?: Side, } | { "type": "affix_stamp", register: number, side?: Side, line_id: number, affixed: boolean, } | { "type": "hand_over_bills", register: number, side?: Side, } | { "type": "hand_tickets", register: number, side?: Side, handed: number, } | { "type": "receive_tickets", register: number, side?: Side, received: number, } | { "type": "insert_cash", register: number, denomination: number, count: number, } | { "type": "finish_insert", register: number, } | { "type": "tap_emoney", register: number, method?: PaymentMethod, 
/**
 * クレジットカードの下四桁（返品で同じカードかを確かめる）
 */
card?: string, } | { "type": "start_emoney", register: number, side: Side, kind: EmoneyKind, } | { "type": "close_emoney", register: number, side: Side, } | { "type": "resolve_emoney_short", register: number, side: Side, choice: ShortChoice, } | { "type": "call_staff", register: number, topic?: CallTopic, } | { "type": "confirm_point_card", register: number, side: Side, } | { "type": "use_points", register: number, side: Side, how: PointsUse, 
/**
 * 使うポイント数（how が amount のときだけ）
 */
points?: number, } | { "type": "read_my_number", register: number, age: number, } | { "type": "answer_call", register: number, } | { "type": "swap_roles", register: number, with: number, } | { "type": "release_call", register: number, } | { "type": "end_emergency", register: number, } | { "type": "void_transaction", register: number, } | { "type": "hold_transaction", register: number, } | { "type": "resume_held", register: number, } | { "type": "logout", register: number, } | { "type": "pause", register: number, } | { "type": "cash_out", register: number, kind: CashOutKind, amount: number, password?: string, } | { "type": "cash_in", register: number, kind: CashInKind, amount: number, } | { "type": "waste_expired_ff", register: number, code: string, } | { "type": "print_exchange_plan", register: number, unavailable?: Array<number>, } | { "type": "open_menu", register: number, screen?: MenuScreen | null, exchange_to?: number, } | { "type": "find_sale", register: number, dated: string, slip: string, } | { "type": "set_refund_qty", register: number, item?: number, qty: number, } | { "type": "refund", register: number, password: string, } | { "type": "insert", register: number, amount: number, } | { "type": "take_outlet", register: number, } | { "type": "claim", register: number, side: Side, } | { "type": "add_age_rule", owner_id: string, password: string, target: RuleTarget, min_age: number, } | { "type": "remove_age_rule", owner_id: string, password: string, rule_id: number, } | { "type": "set_product_age", owner_id: string, password: string, code: string, min_age?: number | null, } | { "type": "set_sale_limit", owner_id: string, password: string, code: string, limit?: number | null, } | { "type": "set_self_ff", owner_id: string, password: string, tab: FfTab, on: boolean, } | { "type": "set_self_tobacco", owner_id: string, password: string, on: boolean, } | { "type": "verify_owner", owner_id: string, password: string, } | { "type": "set_tax_rate", owner_id: string, password: string, class_id: string, rate_bp: number, } | { "type": "add_tax_class", owner_id: string, password: string, name: string, kind: TaxKind, rate_bp: number, } | { "type": "set_product_tax", owner_id: string, password: string, code: string, class_id: string, } | { "type": "set_invoice", owner_id: string, password: string, invoice_no: string, rounding: Rounding, } | { "type": "set_bell_loss", percent: number, } | { "type": "set_bell_offline", bell: number, offline: boolean, } | { "type": "set_bell_on", bell: number, on: boolean, };

export type Confiscated = { name: string, qty: number, };

export type CounterLine = { amount: number, age: number | null, age_checked: boolean, limit: number | null, 
/**
 * 販売個数の上限を超えて登録しようとした（個数制限のフラグ）
 */
limit_hit: boolean, 
/**
 * 日配食品（数量を増やせない）
 */
fresh: boolean, 
/**
 * 販売期限切れ（回収（取り消す）までお会計に進めない）
 */
expired: boolean, 
/**
 * 販売期限・賞味期限（いまからの分）
 */
dates: Dates | null, 
/**
 * チケットの発券枚数（チケットでなければ 0）
 */
tickets: number, id: number, touched: number, code: string, name: string, unit_price: number, qty: number, ff_base: number, tax: string, rate_bp: number, category: Category, cash_only: boolean, parcel?: Parcel, pickup?: Pickup, } & ({ "kind": "item" } | { "kind": "ff", state: FfState, } | { "kind": "service", done: boolean, confirm_pending: boolean, });

export type CounterView = { state: StaffState, 
/**
 * 担当スタッフの番号（「001」）。見出しが「スタッフ」なので名前（スタッフ001）は重ねない（user 2026-11-24）
 */
staff: string | null, role: Role | null, phase: Phase, lines: Array<CounterLine>, total: number, taxes: Array<TaxTotal>, coupons: Array<CouponView>, point_card: string | null, required_age: number | null, age_choice_pending: boolean, age_early: boolean, confiscated: Array<Confiscated>, ff_collect: Array<Confiscated>, passed: Passed | null, coupon_unmatched: boolean, returned: Array<ReturnedCoupon>, id_pending: boolean, bills: Array<BillRow>, bill_unchecked: boolean, stamp_pending: boolean, point_pending: boolean, parcel_ask: boolean, method: PaymentMethod | null, inserted: number, settle_in_ms: number | null, due: number, payment_blocker: string | null, calls: Array<Call>, actions: Array<ActionState>, drawer_total: number, drawer: Array<[number, number]>, bell_down: Array<string>, };

export type CouponKind = { "kind": "exchange" } | { "kind": "discount", "yen": number };

export type CouponView = { id: number, code: string, name: string, 
/**
 * 対象商品の名前（適用先のないクーポンの行に「割引 50 サンドイッチ」「引換券 ソフトドリンク」と出す）
 */
target_name: string, kind: CouponKind, 
/**
 * 値引き額（引換券は対象商品 1 個の価格）。適用先がなければ None
 */
discount: number | null, 
/**
 * 適用先の明細。画面はクーポンの行を出さず、この明細に値引き・お引換えのフラグを立てる
 */
line_id: number | null, };

/**
 * 販売期限と賞味期限。シミュレーターをいつ開いても同じ状態になるよう、いまからの分で持つ
 * （負の値は期限切れ）。販売期限は賞味期限より前に店が決める売り場から下げる時刻
 */
export type Dates = { sell_by_min: number, best_before_min: number, };

/**
 * 非常事態モードの解除で出すレシートの中身
 */
export type EmergencyLog = { started_at: number, ended_at: number, };

export type EmoneyKind = "menu" | "charge" | "inquiry";

export type EmoneyView = { kind: EmoneyKind, inserted: number, balance: number | null, };

export type ExchangePlan = { 
/**
 * 金庫から用意する棒金（金種, 本数）
 */
rods: Array<[number, number]>, 
/**
 * 金庫から用意するお札（金種, 枚数）
 */
bills: Array<[number, number]>, visits: Array<PlanVisit>, 
/**
 * 最後に金庫へ戻すお金（金種, 枚数）。硬貨があればそれが端数
 */
to_safe: Array<[number, number]>, 
/**
 * 段取りのあとも目安の外に残る（レジ, 金種）
 */
unresolved: Array<[number, number]>, 
/**
 * 金庫に用意できないと指定された金種（お札は札、硬貨は棒金）
 */
unavailable: Array<number>, 
/**
 * 一万円札がニアフルのレジ（両替ではなく途中集金で片付ける）
 */
pickup: Array<number>, };

/**
 * 作り置きの FF の一回分（FF鮮度管理の一覧）。残りの数は画面に出さないので、売り切れたかどうかだけ持つ
 */
export type FfBatchView = { code: string, name: string, 
/**
 * 作り置き数
 */
made: number, made_at: number, 
/**
 * 販売期限（シミュレーターの時刻）
 */
sell_by: number, expired: boolean, sold_out: boolean, };

export type FfMenuItem = { code: string, name: string, price: number, level: StockLevel, tab: FfTab, tab_label: string, };

export type FfState = "waiting" | "received" | "self_serve";

export type FfTab = "fried" | "drink" | "cold" | "bun" | "oden";

export type FloorLine = { id: number, touched: number, name: string, qty: number, ff_base: number, amount: number, age: number | null, age_checked: boolean, limit: number | null, 
/**
 * 販売個数の上限を超えて登録しようとした（個数制限のフラグ）
 */
limit_hit: boolean, cash_only: boolean, pickup: boolean, parcel: boolean, fresh: boolean, expired: boolean, dates: Dates | null, tickets: number, } & ({ "kind": "item" } | { "kind": "ff", state: FfState, } | { "kind": "service", done: boolean, confirm_pending: boolean, });

export type FloorView = { phase: Phase, lines: Array<FloorLine>, coupons: Array<CouponView>, coupon_unmatched: boolean, returned: Array<ReturnedCoupon>, total: number, taxes: Array<TaxTotal>, inserted: number, settle_in_ms: number | null, due: number, point_card: boolean, point_pending: boolean, parcel_ask: boolean, bills: Array<BillRow>, bill_unchecked: boolean, stamp_pending: boolean, staff_called: boolean, staff_present: boolean, method: PaymentMethod | null, payment_blocker: string | null, actions: Array<ActionState>, };

export type Menu = { screen: MenuScreen, exchange_to: number, };

export type MenuScreen = "top" | "refund" | "emergency" | "deposit" | "expense" | "changer" | "journal" | "waste" | "ff_fresh" | "exchange_plan" | "swap";

/**
 * 四段目のボタンと五段目のタブ
 */
export type NavButtonView = { key: string, label: string, tabs: Array<NavTabView>, };

export type NavTabView = { key: string, label: string, 
/**
 * セルフレジでも買える（お客様がご自分でお取りになる商品）
 */
self_service: boolean, codes: Array<string>, };

export type Parcel = { sum_cm: number, weight_g: number, size: number | null, postal: string | null, region: string | null, slip: string, collect: boolean, 
/**
 * 複数口の伝票：受け付けるたびに同じお届け先の荷物があるか尋ねる
 */
multi: boolean, 
/**
 * 複数口で「同じお届け先の荷物がある」として続けた荷物。控え伝票は1個目の伝票にまとまる
 */
continued: boolean, fee: number, };

/**
 * 照合イベントの結果（済んだもの）。年確＝マイナンバーカードで確かめた年齢、FF＝すべてのお渡し数が一致
 */
export type Passed = { "kind": "age", age: number, } | { "kind": "handover" };

export type PaymentMethod = "cash" | "emoney" | "qr" | "credit" | "points";

export type Phase = "registering" | "paying";

export type Pickup = { no: string, amount: number, matched: boolean, wrong: string | null, missing: boolean, };

/**
 * 受け渡しの一行。入れる行では出どころ、出す行では届け先
 */
export type PlanLine = { denomination: number, count: number, 
/**
 * 相手のレジ（なければ金庫）
 */
register: number | null, 
/**
 * 金庫から用意した棒金を崩して入れる
 */
rod: boolean, };

/**
 * 一つのレジでの両替（入れる額と出す額は等しい）
 */
export type PlanVisit = { register: number, put_in: Array<PlanLine>, take_out: Array<PlanLine>, };

/**
 * ポイントの使い方：使える分を全部・お支払いの端数（100円未満）・ポイント数を指定
 */
export type PointsUse = "all" | "fraction" | "amount";

export type PointsView = { 
/**
 * 付与対象の商品がある（ないときはポイントの確認も表示もしない）
 */
eligible: boolean, 
/**
 * 読み取ったカードの残高（ポイント）
 */
balance: number | null, 
/**
 * いま支払いに充てられるポイント（残高と、ポイントを使える商品の金額の小さいほう）
 */
usable: number, 
/**
 * このお会計で付与する見込みのポイント
 */
earn: number, 
/**
 * 支払いに使ったポイント
 */
used: number, 
/**
 * お支払い額の端数（100円未満）。ご利用可能なポイントを超えていれば端数では払えない
 */
fraction: number, };

/**
 * レシートに出した両替の段取り
 */
export type PrintedPlan = { 
/**
 * レシートの番号（出し直すたびに増える）
 */
no: number, at: number, 
/**
 * 出したレジ
 */
register: number, 
/**
 * 出したスタッフの番号
 */
staff: string, plan: ExchangePlan, };

export type Receipt = { no: number, at: number, total: number, method: string, paid: number, change: Cash, change_total: number, items: number, point_card: string | null, 
/**
 * 付与したポイント（付与対象の金額 200円につき1ポイント）
 */
points: number, 
/**
 * 支払いに使ったポイント
 */
points_used: number, 
/**
 * 付与・利用のあとのポイント残高（カードを読んでいなければなし）
 */
point_balance: number | null, 
/**
 * 伝票番号（0〜9・A〜Z の 4 桁）。返品返金のとき、取引日時と合わせて取引を呼び出す
 */
slip: string, 
/**
 * 取引日時（年月日時分の 12 桁）
 */
dated: string, };

/**
 * 通常のお買い物でレシート（金銭の受取書）に収入印紙が要るとき。
 * 税抜の受取金額が 5 万円以上で、クレジットカード払いでないとき
 */
export type ReceiptStamp = { stamp: number, 
/**
 * 印紙税の判定に使う税抜の金額
 */
base: number, };

export type RefundItem = { name: string, qty: number, amount: number, };

/**
 * 一回の返品返金で返すもの
 */
export type RefundPlan = { 
/**
 * 返品する商品（品名・点数・値引き後の額）
 */
items: Array<RefundItem>, total: number, parts: Array<SalePart>, points_used: number, points_earned: number, };

/**
 * 最後に出した返品レシート
 */
export type RefundReceipt = { slip: string, dated: string, register: number, staff: string, 
/**
 * 元の取引の取引日時と伝票番号
 */
sale_dated: string, sale_slip: string, plan: RefundPlan, };

/**
 * 返品返金の画面：呼び出した取引と、選んだ点数・返し方
 */
export type RefundView = { sale: SaleRecord, 
/**
 * 明細ごとの返品する点数
 */
qty: Array<number>, plan: RefundPlan, 
/**
 * 取引の全体だけを取り消せる（クレジットカード）
 */
whole: boolean, 
/**
 * クレジットカードを決済端末にあてるのを待っている
 */
card_wait: boolean, };

export type RegisterKind = "attended" | "self_service";

export type RegisterView = { id: number, 
/**
 * ON の Bell がどれも通じず、呼び出しが誰にも届かない
 */
bell_dead: boolean, 
/**
 * 非常事態モード（スタッフのいないレジで呼び鈴に応答がない）
 */
emergency: boolean, 
/**
 * 非常事態モードに入った時刻
 */
emergency_since: number | null, 
/**
 * 直前に解除した非常事態モードの発動・解除時刻（解除のレシートの中身、しばらくのあいだだけ）
 */
emergency_log: EmergencyLog | null, active_side: Side | null, lamp: boolean, call_waiting_ms: number | null, ring_volume: number, 
/**
 * スタッフがログインしていないレジの、まだ応答のない呼び出し。種類を問わず、最下段に呼び出し中の案内を出す
 */
waiting_calls: Array<CallKind>, kind: RegisterKind, kind_label: string, outlet: number, outlet_detail: Array<[number, number]>, menu: Menu | null, 
/**
 * 返品返金で呼び出した取引
 */
refund: RefundView | null, 
/**
 * 明細画面で何を登録しているか（お買い物・廃棄登録・FF鮮度管理）
 */
purpose: TxnPurpose, paused: boolean, idle_revert_in: number | null, idle_voids: boolean, 
/**
 * 保留中の取引がある
 */
held: boolean, change_left: boolean, counter: CounterView, floor: FloorView, emoney: EmoneyView | null, emoney_short: number | null, emoney_partial: number | null, emoney_partial_ok: boolean, prepaid: number, prepaid_method: string | null, 
/**
 * ポイント：付与対象の商品があるか・カードの残高・いま充てられる分・このお会計で付与する分
 */
points: PointsView, cash_only: number, cashless_due: number, unavailable: Array<Unavailable>, last_receipt: Receipt | null, bill_handover: number | null, 
/**
 * お客様控えの伝票をお渡しする枚数（宅配便の決済のあと、スタッフが「お渡し済」を押すまで）
 */
parcel_handover: number | null, ticket_handover: Array<TicketRow>, 
/**
 * チケットを発券した（列の先頭に来た）。false のあいだは発券待ち
 */
tickets_issued: boolean, 
/**
 * お客様が入力した受け取り枚数
 */
tickets_received: number | null, 
/**
 * スタッフが入力したお渡し枚数
 */
tickets_handed: number | null, 
/**
 * 発券の列で、このレジより先に並んでいるレジの数
 */
tickets_ahead: number, pickup_handover: string | null, receipt_stamp: ReceiptStamp | null, };

export type ResolvedCall = { id: number, register: number, label: string, created_at: number, resolved_at: number, };

export type ReturnedCoupon = { name: string, unmatched: boolean, };

export type Role = "crew" | "owner";

export type Rounding = "floor" | "half_up" | "ceil";

export type RuleChange = { at: number, by: string, change: string, };

export type RuleTarget = { "kind": "category", category: Category, } | { "kind": "product", code: string, };

export type SaleItem = { name: string, qty: number, unit_price: number, 
/**
 * クーポンの値引き（一点につき一つ）
 */
discounts: Array<number>, 
/**
 * ポイント付与・利用の対象
 */
points: boolean, };

/**
 * 支払方法ごとの支払額（お釣りは除く。ポイント利用は points_used に持つ）
 */
export type SalePart = { method: PaymentMethod, amount: number, };

/**
 * 取引の記録。返品した分は引いていき、いつもまだ返品していない分を表す
 */
export type SaleRecord = { no: number, 
/**
 * 伝票番号
 */
slip: string, 
/**
 * 取引日時（年月日時分の 12 桁）
 */
dated: string, register: number, total: number, items: Array<SaleItem>, parts: Array<SalePart>, 
/**
 * 決済に使ったクレジットカード（下四桁）
 */
card: string | null, point_card: string | null, points_used: number, points_earned: number, 
/**
 * 返金できない取引（公共料金・電子マネーのチャージ・お支払いのない取引）
 */
no_refund: boolean, 
/**
 * 済んだ返品返金の、返品レシートの伝票番号
 */
refund_slips: Array<string>, };

export type ShortChoice = "cancel" | "cash" | "cash_confirmed" | "charge";

export type Side = "counter" | "floor";

export type Snapshot = { now: number, registers: Array<RegisterView>, bells: Array<BellView>, bell_links: Array<BellLink>, signal: BellSignal, calls: Array<Call>, call_history: Array<ResolvedCall>, age_rules: AgeRulesView, audit: Array<AuditEntry>, 
/**
 * セルフレジでたばこを扱う（設定）
 */
self_tobacco: boolean, ff_stock: Array<FfMenuItem>, 
/**
 * FF鮮度管理で登録した作り置き（古い順）。販売期限の切れた回は、廃棄して残りがなくなるまで残る
 */
ff_batches: Array<FfBatchView>, nav: Array<NavButtonView>, bell_loss: number, accounts: Array<AccountView>, catalog: Array<CatalogItem>, tax: TaxView, categories: Array<[Category, string]>, emoney_balance: number, 
/**
 * 最後にレシートに出した両替の段取り
 */
exchange_plan: PrintedPlan | null, 
/**
 * 最後に出した返品レシート
 */
refund_receipt: RefundReceipt | null, charge_receipt: ChargeReceipt | null, 
/**
 * 釣銭機の在高の目安（ニアエンプティ・ニアフル）
 */
cash_bands: Array<Band>, };

export type StaffState = "absent" | "ready";

export type StockLevel = "made_to_order" | "plenty" | "low" | "out";

export type TaxClassView = { id: string, name: string, kind: TaxKind, kind_label: string, rate_bp: number, rate: string, };

export type TaxKind = "standard" | "reduced" | "zero" | "exempt";

export type TaxTotal = { rate_bp: number, rate: string, base: number, tax: number, };

export type TaxView = { classes: Array<TaxClassView>, invoice_no: string, rounding: Rounding, };

/**
 * 決済後に発券するチケット。申込券の明細ごとの発券枚数（＝申込数）
 */
export type TicketRow = { line_id: number, code: string, name: string, issued: number, };

/**
 * 仕様 8：明細画面で何を登録しているか。店舗メニューの「廃棄登録」「FF鮮度管理」は買い物の明細画面を流用し、
 * 商品を登録して「お会計」を押すと、お支払いの代わりに廃棄・作り置きの登録が成立する（user 2026-12-01）
 */
export type TxnPurpose = "sale" | "waste" | "ff_make";

export type Unavailable = { method: PaymentMethod, reason: string, };
