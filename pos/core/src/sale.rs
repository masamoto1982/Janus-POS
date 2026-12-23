//! 仕様 13.2：取引の記録と返品返金。レシートの取引日時と伝票番号で、この店舗の取引を呼び出す

use serde::{Deserialize, Serialize};

use crate::authority::PaymentMethod;
use crate::rng::Rng;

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
    pub point_card: Option<String>,
    pub points_used: u32,
    pub points_earned: u32,
    /// 公共料金の受け付け（返品返金できない）
    pub bill: bool,
    /// 返品返金が済んでいれば、その返品レシートの伝票番号
    pub refund_slip: Option<String>,
}

impl SaleRecord {
    /// 現金で返す額
    pub fn cash_back(&self) -> u32 {
        self.parts
            .iter()
            .filter(|p| p.returns_cash())
            .map(|p| p.amount)
            .sum()
    }
}

/// 最後に出した返品レシート
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RefundReceipt {
    pub slip: String,
    pub dated: String,
    pub register: u8,
    pub staff: &'static str,
    pub sale: SaleRecord,
}

/// ほかの取引・返品と重ならない伝票番号を作る
pub fn new_slip(rng: &mut Rng, sales: &[SaleRecord]) -> String {
    loop {
        let slip: String = (0..SLIP_LEN)
            .map(|_| char::from(SLIP_CHARS[rng.range(0, 35) as usize]))
            .collect();
        let used = sales
            .iter()
            .any(|s| s.slip == slip || s.refund_slip.as_ref() == Some(&slip));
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

    #[test]
    fn slips_are_four_letters_and_unique() {
        let mut rng = Rng::new(7);
        let s = new_slip(&mut rng, &[]);
        assert_eq!(s.len(), SLIP_LEN);
        assert!(s.bytes().all(|b| SLIP_CHARS.contains(&b)));
    }
}
