//! レジ間の両替の段取り（仕様 13.1）。
//!
//! 全レジの自動釣銭機の在高から、ニアエンプティ・ニアフルの金種を目安の枚数に戻す受け渡しを組み立てる。
//! 金庫から出すのは棒金（50 枚）だけで、硬貨の端数（ばらの硬貨）を金庫に戻さないよう棒金の本数を選ぶ。
//! どのレジも入れた額と出した額が等しい（両替）ので、レジの在高の合計は変わらない。
//! 金庫は棒金を出し、同じ額のお札を受け取る。

use serde::Serialize;

use crate::cash::Cash;

/// 棒金一本の枚数
pub const ROD: u32 = 50;
/// 棒金のある硬貨
pub const ROD_COINS: [u32; 6] = [500, 100, 50, 10, 5, 1];
/// 段取りで扱うお札（二千円札は釣銭機で扱わない）
const BILLS: [u32; 3] = [10_000, 5_000, 1_000];

/// 金種ごとの在高の目安。`low` を下回るとニアエンプティ、`high` を上回るとニアフル。段取りは `target` に戻す
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Band {
    pub denomination: u32,
    pub low: u32,
    pub target: u32,
    pub high: u32,
}

const fn band(denomination: u32, low: u32, target: u32, high: u32) -> Band {
    Band {
        denomination,
        low,
        target,
        high,
    }
}

/// 釣銭機の在高の目安（シミュレーターの値。目安の枚数は釣銭機の初期在高と同じ）
pub const BANDS: [Band; 9] = [
    band(10_000, 0, 5, 30),
    band(5_000, 5, 10, 30),
    band(1_000, 15, 30, 80),
    band(500, 10, 20, 50),
    band(100, 20, 50, 100),
    band(50, 10, 30, 70),
    band(10, 20, 50, 100),
    band(5, 10, 30, 70),
    band(1, 20, 50, 100),
];

pub fn band_of(d: u32) -> Band {
    *BANDS
        .iter()
        .find(|b| b.denomination == d)
        .expect("釣銭機の金種")
}

/// 在高の状態
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Level {
    NearEmpty,
    Normal,
    NearFull,
}

impl Band {
    pub fn level(&self, n: u32) -> Level {
        if n < self.low {
            Level::NearEmpty
        } else if n > self.high {
            Level::NearFull
        } else {
            Level::Normal
        }
    }

    fn cost(&self, n: i64) -> f64 {
        let t = self.target.max(1) as f64;
        let out = (self.low as i64 - n).max(0) + (n - self.high as i64).max(0);
        // お札は目安の範囲の中なら枚数を問わない（釣り合わせに千円札を使い、レジどうしで受け渡せるように）
        let inside = if self.denomination >= 1_000 {
            0.0
        } else {
            (n - self.target as i64).abs() as f64 / t
        };
        inside + 100.0 * out as f64 / t
    }
}

/// 受け渡しの一行。入れる行では出どころ、出す行では届け先
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PlanLine {
    pub denomination: u32,
    pub count: u32,
    /// 相手のレジ（なければ金庫）
    pub register: Option<u8>,
    /// 金庫から用意した棒金を崩して入れる
    pub rod: bool,
}

/// 一つのレジでの両替（入れる額と出す額は等しい）
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PlanVisit {
    pub register: u8,
    pub put_in: Vec<PlanLine>,
    pub take_out: Vec<PlanLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExchangePlan {
    /// 金庫から用意する棒金（金種, 本数）
    pub rods: Vec<(u32, u32)>,
    /// 金庫から用意するお札（金種, 枚数）
    pub bills: Vec<(u32, u32)>,
    pub visits: Vec<PlanVisit>,
    /// 最後に金庫へ戻すお金（金種, 枚数）。硬貨があればそれが端数
    pub to_safe: Vec<(u32, u32)>,
    /// 段取りのあとも目安の外に残る（レジ, 金種）
    pub unresolved: Vec<(u8, u32)>,
    /// 金庫に用意できないと指定された金種（お札は札、硬貨は棒金）
    pub unavailable: Vec<u32>,
    /// 一万円札がニアフルのレジ（両替ではなく途中集金で片付ける）
    pub pickup: Vec<u8>,
}

impl ExchangePlan {
    /// 金庫へ戻す硬貨のうち、金庫から借りた分を除いたもの（端数）
    pub fn loose(&self) -> Vec<(u32, u32)> {
        self.to_safe
            .iter()
            .filter(|(d, _)| *d < 1_000)
            .filter_map(|&(d, n)| {
                let lent = self.bills.iter().find(|(x, _)| *x == d).map_or(0, |b| b.1);
                (n > lent).then_some((d, n - lent))
            })
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.visits.is_empty() && self.pickup.is_empty()
    }

    /// そのレジの在高の増減（金種, 増減）
    pub fn delta(&self, register: u8) -> Vec<(u32, i64)> {
        let mut out: Vec<(u32, i64)> = Vec::new();
        for v in self.visits.iter().filter(|v| v.register == register) {
            for (l, sign) in v
                .put_in
                .iter()
                .map(|l| (l, 1))
                .chain(v.take_out.iter().map(|l| (l, -1)))
            {
                match out.iter_mut().find(|(d, _)| *d == l.denomination) {
                    Some(e) => e.1 += sign * l.count as i64,
                    None => out.push((l.denomination, sign * l.count as i64)),
                }
            }
        }
        out.retain(|(_, n)| *n != 0);
        out
    }
}

/// 金種ごとの枚数（BANDS の並び）
type Counts = [i64; 9];

fn idx(d: u32) -> usize {
    BANDS
        .iter()
        .position(|b| b.denomination == d)
        .expect("釣銭機の金種")
}

fn counts(c: &Cash) -> Counts {
    let mut out = [0; 9];
    for (d, n) in &c.0 {
        if let Some(i) = BANDS.iter().position(|b| b.denomination == *d) {
            out[i] += *n as i64;
        }
    }
    out
}

const LOOSE_LINE: f64 = 3.0;
const LOOSE_COIN: f64 = 0.5;
const ROD_COST: f64 = 0.1;
const MOVE_LINE: f64 = 0.02;

struct Trial {
    finals: Vec<Counts>,
    rods: [u32; 6],
    cost: f64,
}

/// 金庫から用意できるもの：棒金と、五千円札・千円札（一万円札は金庫から出さない）
pub const SAFE_DENOMS: [u32; 8] = [5_000, 1_000, 500, 100, 50, 10, 5, 1];

/// 段取りを組み立てる。`drawers` は（レジ番号, 在高）、`unavailable` は金庫に用意できない金種（硬貨は棒金、お札は札）
pub fn plan(drawers: &[(u8, Cash)], unavailable: &[u32]) -> ExchangePlan {
    plan_from(drawers, unavailable, None)
}

/// 段取りを組み立てる。`first` のレジ（釣銭管理を開いたレジ＝接客中ではない）から回る
pub fn plan_from(drawers: &[(u8, Cash)], unavailable: &[u32], first: Option<u8>) -> ExchangePlan {
    let start: Vec<Counts> = drawers.iter().map(|(_, c)| counts(c)).collect();
    let mut unavailable: Vec<u32> = unavailable
        .iter()
        .copied()
        .filter(|d| SAFE_DENOMS.contains(d))
        .collect();
    unavailable.sort_unstable_by(|a, b| b.cmp(a));
    unavailable.dedup();
    // 棒金の本数の基準：足りない分から余る分を引いた枚数を棒金で
    let base: Vec<u32> = ROD_COINS
        .iter()
        .map(|&d| {
            let b = band_of(d);
            let i = idx(d);
            let short: i64 = start
                .iter()
                .filter(|c| c[i] < b.low as i64)
                .map(|c| b.target as i64 - c[i])
                .sum();
            let over: i64 = start
                .iter()
                .filter(|c| c[i] > b.high as i64)
                .map(|c| c[i] - b.target as i64)
                .sum();
            ((short - over).max(0) as u32).div_ceil(ROD)
        })
        .collect();
    let choices: Vec<Vec<u32>> = ROD_COINS
        .iter()
        .zip(&base)
        .map(|(d, &k)| {
            if unavailable.contains(d) {
                vec![0]
            } else {
                (k.saturating_sub(1)..=k + 1).collect()
            }
        })
        .collect();
    let mut best: Option<Trial> = None;
    let mut pick = [0usize; 6];
    loop {
        let rods: [u32; 6] = std::array::from_fn(|j| choices[j][pick[j]]);
        let t = trial(&start, rods, &unavailable);
        if best.as_ref().is_none_or(|b| t.cost < b.cost - 1e-9) {
            best = Some(t);
        }
        let mut j = 0;
        while j < 6 {
            pick[j] += 1;
            if pick[j] < choices[j].len() {
                break;
            }
            pick[j] = 0;
            j += 1;
        }
        if j == 6 {
            break;
        }
    }
    let best = best.expect("少なくとも一つの案");
    route(drawers, &start, &best, unavailable, first)
}

fn trial(start: &[Counts], rods: [u32; 6], unavailable: &[u32]) -> Trial {
    let mut f: Vec<Counts> = start.to_vec();
    let mut loose: Counts = [0; 9];
    // 一段目：硬貨ごとに、ニアフルのレジから目安を超える分と棒金を集め、足りないレジから配る
    for (j, &d) in ROD_COINS.iter().enumerate() {
        let i = idx(d);
        let b = band_of(d);
        let mut pool = (rods[j] * ROD) as i64;
        for c in f.iter_mut() {
            if c[i] > b.high as i64 {
                pool += c[i] - b.target as i64;
                c[i] = b.target as i64;
            }
        }
        let tiers = [
            b.low as i64,
            b.target as i64,
            (b.target + b.high) as i64 / 2,
            b.high as i64 + 1,
        ];
        'deal: for cap in tiers {
            loop {
                if pool == 0 {
                    break 'deal;
                }
                // 届けるレジ：その段の上限に届かないうち、もとの在高より減ったレジ（自分のお金を戻す）、
                // すでに受け取っているレジ（届け先を散らさない）、枚数の少ないレジの順
                let next = (0..f.len()).filter(|&r| f[r][i] < cap).min_by_key(|&r| {
                    let order = match f[r][i].cmp(&start[r][i]) {
                        std::cmp::Ordering::Less => 0,
                        std::cmp::Ordering::Greater => 1,
                        std::cmp::Ordering::Equal => 2,
                    };
                    (order, f[r][i])
                });
                let Some(r) = next else { break };
                let room = cap - f[r][i];
                let give = if f[r][i] < start[r][i] {
                    room.min(start[r][i] - f[r][i])
                } else {
                    room
                }
                .min(pool)
                .max(1);
                f[r][i] += give;
                pool -= give;
            }
        }
        loose[i] += pool;
        // 棒金とニアフルの分で足りなければ、余裕のあるレジから融通する（目安まで→中ほどまで→ニアエンプティの手前まで）
        let mid = (b.low + b.target) as i64 / 2;
        for level in [b.target as i64, mid, b.low as i64] {
            for r in 0..f.len() {
                while f[r][i] < b.low as i64
                    || (level > b.low as i64 && f[r][i] < level && start[r][i] < b.low as i64)
                {
                    let Some(dn) = (0..f.len())
                        .filter(|&x| x != r && f[x][i] > level && f[x][i] >= b.low as i64)
                        .max_by_key(|&x| f[x][i])
                    else {
                        break;
                    };
                    let k = (f[dn][i] - level).min(level - f[r][i]);
                    if k <= 0 {
                        break;
                    }
                    f[dn][i] -= k;
                    f[r][i] += k;
                }
            }
        }
    }
    // 二段目：どのレジも硬貨の増減の額が千円の倍数になるよう、硬貨をレジどうし（最後は金庫）で受け渡す
    let n = f.len();
    for r in 0..n {
        let e = residual(&f[r], &start[r]);
        if e == 0 {
            continue;
        }
        let mut options: Vec<(f64, Counts, Option<usize>, bool)> = Vec::new();
        for other in (r + 1..n).map(Some).chain([None]) {
            // r が e 円分を出す
            for set in coin_sets(e, &f[r]) {
                options.push((move_cost(&f, start, r, other, &set), set, other, true));
            }
            // r が 1000 − e 円分を受け取る（金庫は硬貨を出さない）
            if let Some(o) = other {
                for set in coin_sets(1000 - e, &f[o]) {
                    options.push((move_cost(&f, start, o, Some(r), &set), set, Some(o), false));
                }
            }
        }
        let Some((_, set, other, out)) = options.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))
        else {
            continue;
        };
        let (from, to) = if out {
            (r, other)
        } else {
            (other.expect("レジ"), Some(r))
        };
        for i in 0..9 {
            f[from][i] -= set[i];
            match to {
                Some(t) => f[t][i] += set[i],
                None => loose[i] += set[i],
            }
        }
    }
    let mut infeasible = false;
    // 三段目：お札。ニアフル・ニアエンプティのお札を目安に戻し（金庫と受け渡す）、硬貨の増減の額をお札で釣り合わせる
    for r in 0..n {
        for &d in &BILLS {
            let i = idx(d);
            let b = band_of(d);
            // 一万円札のニアフルは途中集金で片付ける（両替でお札を入れると、五千円・千円があふれる）
            let short = f[r][i] < b.low as i64 && !unavailable.contains(&d);
            if d != 10_000 && (f[r][i] > b.high as i64 || short) {
                f[r][i] = b.target as i64;
            }
        }
        let w: i64 = (0..9)
            .map(|i| (f[r][i] - start[r][i]) * BANDS[i].denomination as i64)
            .sum();
        if w % 1000 != 0 {
            infeasible = true;
            continue;
        }
        // 釣り合わせのお札：在高の目安に近い組み合わせを選ぶ
        let steps = w.abs() / 1000;
        let sign: i64 = if w > 0 { -1 } else { 1 };
        let (i10, i5, i1) = (idx(10_000), idx(5_000), idx(1_000));
        // 出すときは一万円札も使える（釣り銭に使わないので減っても困らない）
        let max10 = if sign < 0 {
            (steps / 10).min(f[r][i10])
        } else {
            0
        };
        let pick = (0..=max10)
            .flat_map(|k10| {
                (0..=(steps - 10 * k10) / 5).map(move |k5| (k10, k5, steps - 10 * k10 - 5 * k5))
            })
            .filter(|&(_, k5, k1)| f[r][i5] + sign * k5 >= 0 && f[r][i1] + sign * k1 >= 0)
            .min_by(|a, b| {
                let c = |(k10, k5, k1): (i64, i64, i64)| {
                    band_of(5_000).cost(f[r][i5] + sign * k5)
                        + band_of(1_000).cost(f[r][i1] + sign * k1)
                        + if k10 > 0 { MOVE_LINE } else { 0.0 }
                };
                c(*a).total_cmp(&c(*b))
            });
        match pick {
            Some((k10, k5, k1)) => {
                f[r][i10] += sign * k10;
                f[r][i5] += sign * k5;
                f[r][i1] += sign * k1;
            }
            None => infeasible = true,
        }
    }
    let mut cost = 0.0;
    for (r, c) in f.iter().enumerate() {
        for (i, b) in BANDS
            .iter()
            .enumerate()
            .filter(|(_, b)| b.denomination != 10_000)
        {
            cost += b.cost(c[i]);
            if c[i] != start[r][i] {
                cost += MOVE_LINE;
            }
        }
    }
    let loose_coins: i64 = loose.iter().sum();
    if loose_coins > 0 {
        cost += LOOSE_LINE + LOOSE_COIN * loose_coins as f64;
    }
    cost += ROD_COST * rods.iter().sum::<u32>() as f64;
    if infeasible {
        cost += 1e9;
    }
    // 用意できないお札を金庫から出すことになる案は避ける（レジどうしの受け渡しで足りる案を選ぶ）
    for &d in unavailable.iter().filter(|d| **d >= 1_000) {
        let i = idx(d);
        let net: i64 = (0..n).map(|r| f[r][i] - start[r][i]).sum();
        if net > 0 {
            cost += 1e6 * net as f64;
        }
    }
    Trial {
        finals: f,
        rods,
        cost,
    }
}

/// 硬貨の増減の額の、千円に満たない端（0〜999）
fn residual(f: &Counts, start: &Counts) -> i64 {
    let v: i64 = ROD_COINS
        .iter()
        .map(|&d| (f[idx(d)] - start[idx(d)]) * d as i64)
        .sum();
    v.rem_euclid(1000)
}

/// `amount` 円を `have` の硬貨で組む案（大きい金種から詰める。どの金種から始めるかで幾通りか）
fn coin_sets(amount: i64, have: &Counts) -> Vec<Counts> {
    let mut out: Vec<Counts> = Vec::new();
    for skip in 0..ROD_COINS.len() {
        let mut rest = amount;
        let mut set: Counts = [0; 9];
        for &d in &ROD_COINS[skip..] {
            let i = idx(d);
            let k = (rest / d as i64).min(have[i] - set[i]).max(0);
            set[i] += k;
            rest -= k * d as i64;
        }
        if rest == 0 && !out.contains(&set) {
            out.push(set);
        }
    }
    out
}

fn move_cost(f: &[Counts], start: &[Counts], from: usize, to: Option<usize>, set: &Counts) -> f64 {
    let mut c = 0.0;
    for (i, b) in BANDS.iter().enumerate() {
        if set[i] == 0 {
            continue;
        }
        c += b.cost(f[from][i] - set[i]) - b.cost(f[from][i]);
        if f[from][i] == start[from][i] {
            c += MOVE_LINE;
        }
        match to {
            Some(t) => {
                c += b.cost(f[t][i] + set[i]) - b.cost(f[t][i]);
                if f[t][i] == start[t][i] {
                    c += MOVE_LINE;
                }
            }
            None => c += LOOSE_LINE + LOOSE_COIN * set[i] as f64,
        }
    }
    c
}

/// 決まった増減を、レジを回る順と受け渡しの相手に組み直す
fn route(
    drawers: &[(u8, Cash)],
    start: &[Counts],
    t: &Trial,
    unavailable: Vec<u32>,
    first: Option<u8>,
) -> ExchangePlan {
    let n = drawers.len();
    let ids: Vec<u8> = drawers.iter().map(|(id, _)| *id).collect();
    let delta: Vec<Counts> = (0..n)
        .map(|r| std::array::from_fn(|i| t.finals[r][i] - start[r][i]))
        .collect();
    let mut rods_left: Counts = [0; 9];
    for (j, &d) in ROD_COINS.iter().enumerate() {
        rods_left[idx(d)] = (t.rods[j] * ROD) as i64;
    }
    let mut visits: Vec<PlanVisit> = Vec::new();
    // 手元にある、レジが出したお金：（訪問の番号, 金種の位置, 残り）
    let mut chunks: Vec<(usize, usize, i64)> = Vec::new();
    // 出したお金の届け先：（訪問の番号, 金種の位置, 枚数, 届け先のレジ）
    let mut sent: Vec<(usize, usize, i64, u8)> = Vec::new();
    let mut float: Counts = [0; 9];
    let mut pending: Vec<usize> = (0..n)
        .filter(|&r| delta[r].iter().any(|&x| x != 0))
        .collect();
    let waits: Vec<u32> = ROD_COINS
        .iter()
        .copied()
        .chain(unavailable.iter().copied().filter(|d| *d >= 1_000))
        .collect();
    let missing =
        |chunks: &Vec<(usize, usize, i64)>, rods_left: &Counts, r: usize, d: u32| -> i64 {
            let i = idx(d);
            let have: i64 =
                chunks.iter().filter(|c| c.1 == i).map(|c| c.2).sum::<i64>() + rods_left[i];
            (delta[r][i].max(0) - have).max(0)
        };
    let short = |chunks: &Vec<(usize, usize, i64)>, rods_left: &Counts, r: usize| -> i64 {
        waits
            .iter()
            .map(|&d| missing(chunks, rods_left, r, d))
            .sum()
    };
    // 金庫から一時的に借りて入れる重さ：お札は軽く、硬貨は枚数、用意できない金種は避ける
    let loan = |chunks: &Vec<(usize, usize, i64)>, rods_left: &Counts, r: usize| -> i64 {
        waits
            .iter()
            .map(|&d| {
                let k = missing(chunks, rods_left, r, d);
                if unavailable.contains(&d) {
                    k * 1_000_000
                } else if d >= 1_000 {
                    0
                } else {
                    k
                }
            })
            .sum()
    };
    while !pending.is_empty() {
        // 自動釣銭機は入れた額と同じ額を出す：どのレジも先に入れてから出す。
        // 入れる硬貨が手元にそろうレジから回り、そろわなければ金庫から一時的に借りて入れる（借りた分はあとで金庫へ戻る）
        // 最初は釣銭管理を開いたレジ（店舗メニューを開けた＝接客中ではない）
        let opener = first
            .filter(|_| visits.is_empty())
            .and_then(|id| pending.iter().position(|&r| ids[r] == id));
        let p = opener
            .or_else(|| {
                pending
                    .iter()
                    .position(|&r| short(&chunks, &rods_left, r) == 0)
            })
            .unwrap_or_else(|| {
                (0..pending.len())
                    .min_by_key(|&p| loan(&chunks, &rods_left, pending[p]))
                    .unwrap_or(0)
            });
        let r = pending.remove(p);
        let vi = visits.len();
        let mut visit = PlanVisit {
            register: ids[r],
            put_in: Vec::new(),
            take_out: Vec::new(),
        };
        for (i, b) in BANDS.iter().enumerate() {
            let mut need = delta[r][i].max(0);
            for c in chunks.iter_mut().filter(|c| c.1 == i && c.2 > 0) {
                if need == 0 {
                    break;
                }
                let k = need.min(c.2);
                c.2 -= k;
                need -= k;
                let from = visits[c.0].register;
                sent.push((c.0, i, k, ids[r]));
                add_line(&mut visit.put_in, b.denomination, k, Some(from), false);
            }
            if need > 0 && rods_left[i] > 0 {
                let k = need.min(rods_left[i]);
                rods_left[i] -= k;
                need -= k;
                add_line(&mut visit.put_in, b.denomination, k, None, true);
            }
            if need > 0 {
                float[i] += need;
                add_line(&mut visit.put_in, b.denomination, need, None, false);
            }
        }
        for (i, &x) in delta[r].iter().enumerate() {
            if x < 0 {
                chunks.push((vi, i, -x));
            }
        }
        visits.push(visit);
    }
    // 出した行を届け先ごとに並べる（届け先のない残りは金庫へ）
    let mut to_safe: Counts = [0; 9];
    for &(vi, i, k, dest) in &sent {
        add_line(
            &mut visits[vi].take_out,
            BANDS[i].denomination,
            k,
            Some(dest),
            false,
        );
    }
    for &(vi, i, k) in chunks.iter().filter(|c| c.2 > 0) {
        to_safe[i] += k;
        add_line(
            &mut visits[vi].take_out,
            BANDS[i].denomination,
            k,
            None,
            false,
        );
    }
    for v in &mut visits {
        v.take_out.sort_by_key(|l| {
            (
                std::cmp::Reverse(l.denomination),
                l.register.unwrap_or(u8::MAX),
            )
        });
        merge_lines(&mut v.take_out);
        merge_lines(&mut v.put_in);
    }
    let list = |c: &Counts| -> Vec<(u32, u32)> {
        BANDS
            .iter()
            .enumerate()
            .filter(|(i, _)| c[*i] > 0)
            .map(|(i, b)| (b.denomination, c[i] as u32))
            .collect()
    };
    let ids = &ids;
    let unresolved = (0..n)
        .flat_map(|r| {
            BANDS
                .iter()
                .enumerate()
                .filter(move |(i, b)| {
                    b.denomination != 10_000
                        && b.level(t.finals[r][*i].max(0) as u32) != Level::Normal
                })
                .map(move |(_, b)| (ids[r], b.denomination))
        })
        .collect();
    ExchangePlan {
        rods: ROD_COINS
            .iter()
            .zip(t.rods)
            .filter(|(_, k)| *k > 0)
            .map(|(&d, k)| (d, k))
            .collect(),
        bills: list(&float),
        visits,
        to_safe: list(&to_safe),
        unresolved,
        unavailable,
        pickup: (0..n)
            .filter(|&r| t.finals[r][idx(10_000)] > band_of(10_000).high as i64)
            .map(|r| ids[r])
            .collect(),
    }
}

fn merge_lines(lines: &mut Vec<PlanLine>) {
    let mut out: Vec<PlanLine> = Vec::new();
    for l in lines.drain(..) {
        match out.iter_mut().find(|o| {
            o.denomination == l.denomination && o.register == l.register && o.rod == l.rod
        }) {
            Some(o) => o.count += l.count,
            None => out.push(l),
        }
    }
    *lines = out;
}

fn add_line(lines: &mut Vec<PlanLine>, d: u32, n: i64, register: Option<u8>, rod: bool) {
    lines.push(PlanLine {
        denomination: d,
        count: n as u32,
        register,
        rod,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawer(over: &[(u32, u32)]) -> Cash {
        let mut c = Cash::default();
        for b in BANDS {
            let n = over
                .iter()
                .find(|(d, _)| *d == b.denomination)
                .map_or(b.target, |x| x.1);
            c.add(b.denomination, n);
        }
        c
    }

    fn value(lines: &[PlanLine]) -> u64 {
        lines
            .iter()
            .map(|l| l.denomination as u64 * l.count as u64)
            .sum()
    }

    fn check(drawers: &[(u8, Cash)], p: &ExchangePlan) -> Vec<(u8, Cash)> {
        // 自動釣銭機は入れた額と同じ額を出す：一つひとつの手順で先に入れ、同じ額を出す
        for v in &p.visits {
            assert!(!v.put_in.is_empty(), "出すだけの手順 {p:#?}");
            assert_eq!(
                value(&v.put_in),
                value(&v.take_out),
                "レジ{}の手順 {p:#?}",
                v.register
            );
        }
        for (id, _) in drawers {
            let ins: u64 = p
                .visits
                .iter()
                .filter(|v| v.register == *id)
                .map(|v| value(&v.put_in))
                .sum();
            let outs: u64 = p
                .visits
                .iter()
                .filter(|v| v.register == *id)
                .map(|v| value(&v.take_out))
                .sum();
            assert_eq!(ins, outs, "レジ{id}の入れる額と出す額 {p:#?}");
        }
        // 金庫：出した棒金・お札と戻すお金の額が等しい
        let out: u64 = p
            .rods
            .iter()
            .map(|(d, k)| (*d * ROD * k) as u64)
            .sum::<u64>()
            + p.bills.iter().map(|(d, k)| (*d * k) as u64).sum::<u64>();
        let back: u64 = p.to_safe.iter().map(|(d, k)| (*d * k) as u64).sum();
        assert_eq!(out, back, "{p:#?}");
        drawers
            .iter()
            .map(|(id, c)| {
                let mut f = c.clone();
                for (d, n) in p.delta(*id) {
                    let have = f.of(d) as i64 + n;
                    assert!(have >= 0);
                    f.0.retain(|e| e.0 != d);
                    f.add(d, have as u32);
                }
                (*id, f)
            })
            .collect()
    }

    #[test]
    fn opposite_registers_trade_without_the_safe() {
        let d = vec![
            (1, drawer(&[(100, 140), (5, 4)])),
            (2, drawer(&[(100, 6), (5, 95)])),
        ];
        let p = plan(&d, &[]);
        let after = check(&d, &p);
        assert!(p.unresolved.is_empty(), "{p:#?}");
        assert!(p.loose().is_empty(), "端数なし {p:#?}");
        for (_, c) in &after {
            for b in BANDS {
                assert_eq!(b.level(c.of(b.denomination)), Level::Normal, "{b:?} {c:?}");
            }
        }
    }

    #[test]
    fn the_opener_goes_first() {
        let d = vec![
            (1, drawer(&[(100, 140), (5, 4)])),
            (2, drawer(&[(100, 6), (5, 95)])),
        ];
        for first in [1, 2] {
            let p = plan_from(&d, &[], Some(first));
            check(&d, &p);
            assert_eq!(p.visits[0].register, first, "{p:#?}");
            assert!(p.loose().is_empty(), "端数なし {p:#?}");
        }
    }

    #[test]
    fn short_everywhere_uses_whole_rods() {
        let d = vec![
            (1, drawer(&[(100, 8), (10, 12)])),
            (2, drawer(&[(100, 15)])),
        ];
        let p = plan(&d, &[]);
        check(&d, &p);
        assert!(p.rods.iter().any(|(d, _)| *d == 100), "{p:#?}");
        assert!(p.unresolved.is_empty(), "{p:#?}");
        assert!(p.loose().is_empty(), "端数なし {p:#?}");
    }

    #[test]
    fn unavailable_bills_are_not_taken_from_the_safe() {
        let d = vec![
            (1, drawer(&[(100, 140), (1000, 10)])),
            (2, drawer(&[(100, 6)])),
        ];
        let free = plan(&d, &[]);
        check(&d, &free);
        assert!(free.bills.iter().any(|(d, _)| *d == 1000), "{free:#?}");
        let p = plan(&d, &[1000]);
        check(&d, &p);
        assert!(p.bills.iter().all(|(d, _)| *d != 1000), "{p:#?}");
        assert_eq!(p.unavailable, vec![1000]);
    }

    #[test]
    fn unavailable_rods_are_not_used() {
        let d = vec![
            (1, drawer(&[(100, 8), (10, 12)])),
            (2, drawer(&[(100, 15)])),
        ];
        let p = plan(&d, &[10]);
        check(&d, &p);
        assert!(p.rods.iter().all(|(d, _)| *d != 10), "{p:#?}");
        assert_eq!(p.unavailable, vec![10]);
    }

    #[test]
    fn nothing_to_do_when_all_in_band() {
        let d = vec![(1, drawer(&[])), (2, drawer(&[]))];
        assert!(plan(&d, &[]).is_empty());
    }

    #[test]
    fn many_registers_stay_balanced() {
        let d = vec![
            (1, drawer(&[(100, 130), (5, 3), (1, 7), (1000, 90)])),
            (2, drawer(&[(100, 10), (50, 80), (10, 140)])),
            (3, drawer(&[(500, 2), (10, 5), (5, 90), (5000, 2)])),
            (4, drawer(&[(10_000, 40), (1, 160)])),
        ];
        let p = plan(&d, &[]);
        check(&d, &p);
        eprintln!("{p:#?}");
        assert!(p.unresolved.len() <= 1, "{p:#?}");
        assert_eq!(p.pickup, vec![4]);
    }
}
