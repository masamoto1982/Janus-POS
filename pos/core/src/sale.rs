//! 仕様 13.2：取引の記録と返品返金。レシートの取引日時と伝票番号で、この店舗の取引を呼び出す

use serde::{Deserialize, Serialize};

use crate::authority::PaymentMethod;
use crate::rng::Rng;
use crate::store::YEN_PER_POINT;

/// 伝票番号の桁数と、使う文字（0〜9・A〜Z）
pub const SLIP_LEN: usize = 4;
const SLIP_CHARS: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// 返品返金のために残しておく取引の数。超えた分は古いものから消える
pub const SALES_KEPT: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SaleItem {
    pub name: String,
    pub qty: u32,
    pub unit_price: u32,
    /// クーポンの値引き（一点につき一つ）
    pub discounts: Vec<u32>,
    /// ポイント付与・利用の対象
    pub points: bool,
}

impl SaleItem {
    /// 値引き後の小計
    fn amount(&self) -> u32 {
        (self.unit_price * self.qty).saturating_sub(self.discounts.iter().sum())
    }

    /// `n` 点を返品したあとに残る明細。クーポンの付いていない商品から返し、値引きは残った商品に付けておく
    fn kept(&self, n: u32) -> SaleItem {
        let mut kept = self.clone();
        kept.qty -= n;
        kept.discounts.truncate(kept.qty as usize);
        kept
    }
}

/// 支払方法ごとの支払額（お釣りは除く。ポイント利用は points_used に持つ）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SalePart {
    pub method: PaymentMethod,
    pub amount: u32,
}

impl SalePart {
    /// 現金と電子マネーのお支払いは現金で返す。ほかは現金を返さず、取引の情報を取り消す
    pub fn returns_cash(self) -> bool {
        matches!(self.method, PaymentMethod::Cash | PaymentMethod::Emoney)
    }
}

/// 取引の記録。返品した分は引いていき、いつもまだ返品していない分を表す
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SaleRecord {
    pub no: u32,
    /// 伝票番号
    pub slip: String,
    /// 取引日時（年月日時分の 12 桁）
    pub dated: String,
    pub register: u8,
    pub total: u32,
    pub items: Vec<SaleItem>,
    pub parts: Vec<SalePart>,
    /// 決済に使ったクレジットカード（下四桁）
    pub card: Option<String>,
    pub point_card: Option<String>,
    pub points_used: u32,
    pub points_earned: u32,
    /// 返金できない取引（公共料金・電子マネーのチャージ・お支払いのない取引）
    pub no_refund: bool,
    /// 済んだ返品返金の、返品レシートの伝票番号
    pub refund_slips: Vec<String>,
}

/// 一回の返品返金で返すもの
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RefundPlan {
    /// 返品する商品（品名・点数・値引き後の額）
    pub items: Vec<RefundItem>,
    pub total: u32,
    pub parts: Vec<SalePart>,
    pub points_used: u32,
    pub points_earned: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RefundItem {
    pub name: String,
    pub qty: u32,
    pub amount: u32,
}

/// 返品返金の画面：呼び出した取引と、選んだ点数・返し方
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RefundView {
    pub sale: SaleRecord,
    /// 明細ごとの返品する点数
    pub qty: Vec<u32>,
    pub plan: RefundPlan,
    /// 取引の全体だけを取り消せる（クレジットカード）
    pub whole: bool,
    /// クレジットカードを決済端末にあてるのを待っている
    pub card_wait: bool,
}

impl SaleRecord {
    /// クレジットカードの決済は、取引の一部だけを取り消せない
    pub fn whole_only(&self) -> bool {
        self.parts.iter().any(|p| p.method == PaymentMethod::Credit)
    }

    /// 呼び出したときに選んでおく点数。選びようのない取引は全部、ほかは 0 から選ぶ
    pub fn first_qty(&self) -> Vec<u32> {
        let all: Vec<u32> = self.items.iter().map(|i| i.qty).collect();
        if self.whole_only() || all.iter().sum::<u32>() == 1 {
            all
        } else {
            vec![0; all.len()]
        }
    }

    fn eligible(&self) -> u32 {
        let of = |i: &&SaleItem| i.points;
        self.items
            .iter()
            .filter(of)
            .map(SaleItem::amount)
            .sum::<u32>()
    }

    /// 明細ごとの点数を返品するときに返すものと、返品したあとに残る記録。
    /// ポイント利用の分はポイントを使える商品の分だけ先にポイントで返し、残りはキャッシュレスの取り消し、現金の順に充てる
    pub fn split(&self, qty: &[u32]) -> (RefundPlan, SaleRecord) {
        let mut rest = self.clone();
        let mut items = vec![];
        for (item, n) in rest.items.iter_mut().zip(qty) {
            let n = (*n).min(item.qty);
            let kept = item.kept(n);
            if n > 0 {
                items.push(RefundItem {
                    name: item.name.clone(),
                    qty: n,
                    amount: item.amount() - kept.amount(),
                });
            }
            *item = kept;
        }
        let total: u32 = items.iter().map(|i| i.amount).sum();
        let points_used = self.points_used.min(self.eligible() - rest.eligible());
        rest.items.retain(|i| i.qty > 0);
        rest.total -= total;
        rest.points_used -= points_used;
        let mut left = total - points_used;
        let mut parts = vec![];
        for cash in [false, true] {
            for p in rest.parts.iter_mut().filter(|p| p.returns_cash() == cash) {
                let amount = p.amount.min(left);
                left -= amount;
                p.amount -= amount;
                if amount > 0 {
                    parts.push(SalePart {
                        method: p.method,
                        amount,
                    });
                }
            }
        }
        rest.parts.retain(|p| p.amount > 0);
        rest.points_earned = self
            .points_earned
            .min(rest.eligible().saturating_sub(rest.points_used) / YEN_PER_POINT);
        let plan = RefundPlan {
            items,
            total,
            parts,
            points_used,
            points_earned: self.points_earned - rest.points_earned,
        };
        (plan, rest)
    }
}

impl RefundPlan {
    /// 現金で返す額
    pub fn cash_back(&self) -> u32 {
        self.parts
            .iter()
            .filter(|p| p.returns_cash())
            .map(|p| p.amount)
            .sum()
    }
}

/// 最後に出した電子マネーのチャージのレシート
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChargeReceipt {
    pub slip: String,
    pub dated: String,
    pub register: u8,
    pub amount: u32,
    pub balance: u32,
}

/// 最後に出した返品レシート
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RefundReceipt {
    pub slip: String,
    pub dated: String,
    pub register: u8,
    pub staff: &'static str,
    /// 元の取引の取引日時と伝票番号
    pub sale_dated: String,
    pub sale_slip: String,
    pub plan: RefundPlan,
}

/// ほかの取引・返品と重ならない伝票番号を作る
pub fn new_slip(rng: &mut Rng, sales: &[SaleRecord]) -> String {
    loop {
        let slip: String = (0..SLIP_LEN)
            .map(|_| char::from(SLIP_CHARS[rng.range(0, 35) as usize]))
            .collect();
        let used = sales
            .iter()
            .any(|s| s.slip == slip || s.refund_slips.contains(&slip));
        if !used {
            return slip;
        }
    }
}

/// 店舗の現地時刻（1970-01-01 00:00 からのミリ秒）を、年月日時分の 12 桁にする
pub fn dated(local_ms: u64) -> String {
    let minutes = local_ms / 60_000;
    let (h, m) = (minutes / 60 % 24, minutes % 60);
    // 3 月始まりの暦で日数から年月日を求める
    let z = minutes / 1440 + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}{h:02}{m:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dated_is_the_local_minute() {
        assert_eq!(dated(0), "197001010000");
        assert_eq!(dated(951_782_400_000), "200002290000");
        assert_eq!(dated(1_798_096_199_000), "202612240709");
    }

    fn item(name: &str, qty: u32, unit_price: u32, discounts: &[u32], points: bool) -> SaleItem {
        SaleItem {
            name: name.into(),
            qty,
            unit_price,
            discounts: discounts.to_vec(),
            points,
        }
    }

    #[test]
    fn a_part_returns_points_first_and_keeps_the_coupon_on_the_rest() {
        let sale = SaleRecord {
            no: 1,
            slip: "0000".into(),
            dated: String::new(),
            register: 1,
            total: 1350,
            items: vec![
                item("パン", 3, 300, &[50], true),
                item("たばこ", 1, 500, &[], false),
            ],
            parts: vec![SalePart {
                method: PaymentMethod::Cash,
                amount: 950,
            }],
            card: None,
            point_card: Some("P".into()),
            points_used: 400,
            points_earned: 2,
            no_refund: false,
            refund_slips: vec![],
        };
        // ポイントを使えない商品は、ポイントを使った取引でも現金で返す
        let (plan, rest) = sale.split(&[0, 1]);
        assert_eq!((plan.points_used, plan.cash_back()), (0, 500));
        assert_eq!((rest.total, rest.points_used), (850, 400));
        // 値引きの付いていないパンから返し、先にポイントで返す
        let (plan, rest) = sale.split(&[2, 0]);
        assert_eq!(plan.total, 600);
        assert_eq!((plan.points_used, plan.cash_back()), (400, 200));
        assert_eq!((rest.total, rest.points_earned), (750, 1));
        // 何回に分けても、返す合計は全体を返したときと同じ
        let (last, none) = rest.split(&[1, 1]);
        let (all, _) = sale.split(&[3, 1]);
        assert_eq!(plan.cash_back() + last.cash_back(), all.cash_back());
        assert_eq!(plan.points_earned + last.points_earned, all.points_earned);
        assert!(none.items.is_empty() && none.parts.is_empty() && none.total == 0);
    }

    #[test]
    fn slips_are_four_letters_and_unique() {
        let mut rng = Rng::new(7);
        let s = new_slip(&mut rng, &[]);
        assert_eq!(s.len(), SLIP_LEN);
        assert!(s.bytes().all(|b| SLIP_CHARS.contains(&b)));
    }
}
