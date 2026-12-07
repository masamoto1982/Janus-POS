//! 試作：電子錠のロッカー（user 2026-12-07）
use janus_pos_core::calls::CallKind;
use janus_pos_core::store::{Command, RegisterView, Store};
use serde_json::{json, Value};

const TOBACCO: &str = "4900000000127";
const STAMP85: &str = "4900000000189";

fn run(s: &mut Store, v: Value) -> Result<Option<String>, String> {
    let cmd: Command = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"));
    s.dispatch(cmd).map(|o| o.message)
}

fn ok(s: &mut Store, v: Value) {
    if let Err(e) = run(s, v.clone()) {
        panic!("{v} failed: {e}");
    }
}

fn reg(s: &Store, id: u8) -> RegisterView {
    s.snapshot()
        .registers
        .into_iter()
        .find(|r| r.id == id)
        .unwrap()
}

fn stock(s: &Store, slot: u8) -> u32 {
    s.snapshot()
        .locker
        .iter()
        .find(|l| l.no == slot)
        .unwrap()
        .stock
}

#[test]
fn tobacco_opens_after_id_and_customer_scans_it() {
    let mut s = Store::new(1, 2, 3);
    ok(
        &mut s,
        json!({"type":"locker_select","register":1,"side":"floor","slot":1}),
    );
    assert_eq!(reg(&s, 1).locker.ask, Some(1));
    // 扉はまだ閉まっている
    assert!(run(&mut s, json!({"type":"locker_take","slot":1})).is_err());
    // 未成年の身分証では開かない
    let e = run(
        &mut s,
        json!({"type":"read_id","register":1,"side":"floor","birth":"20100101","today":"2026-12-07"}),
    );
    let e = e.unwrap_err();
    assert!(e.contains("販売できません"), "{e}");
    ok(
        &mut s,
        json!({"type":"read_id","register":1,"side":"floor","birth":"19900101","today":"2026-12-07"}),
    );
    assert_eq!(reg(&s, 1).locker.open, Some(1));
    ok(&mut s, json!({"type":"locker_take","slot":1}));
    assert_eq!(stock(&s, 1), 19);
    assert_eq!(reg(&s, 1).locker.hand, vec![TOBACCO]);
    ok(&mut s, json!({"type":"locker_close","slot":1}));
    // 読み取るまでお会計に進めない
    assert!(run(
        &mut s,
        json!({"type":"checkout","register":1,"side":"floor"})
    )
    .is_err());
    ok(
        &mut s,
        json!({"type":"scan","register":1,"side":"floor","code":TOBACCO}),
    );
    let v = reg(&s, 1);
    assert!(v.locker.hand.is_empty());
    // 身分証で年確は済んでいるので、たばこの明細に年確のフラグは立たない
    assert!(v
        .floor
        .lines
        .iter()
        .all(|l| l.age_checked || l.age.is_none()));
    ok(
        &mut s,
        json!({"type":"checkout","register":1,"side":"floor"}),
    );
    assert!(s
        .snapshot()
        .calls
        .iter()
        .all(|c| c.kind != CallKind::AgeCheck));
}

#[test]
fn stamp_opens_at_once() {
    let mut s = Store::new(1, 2, 3);
    ok(
        &mut s,
        json!({"type":"locker_select","register":1,"side":"floor","slot":3}),
    );
    assert_eq!(reg(&s, 1).locker.open, Some(3));
    ok(&mut s, json!({"type":"locker_take","slot":3}));
    ok(
        &mut s,
        json!({"type":"scan","register":1,"side":"floor","code":STAMP85}),
    );
    assert!(reg(&s, 1).locker.hand.is_empty());
}

#[test]
fn no_id_is_approved_by_staff_on_the_handheld() {
    let mut s = Store::new(1, 2, 3);
    ok(
        &mut s,
        json!({"type":"locker_select","register":1,"side":"floor","slot":1}),
    );
    ok(
        &mut s,
        json!({"type":"locker_no_id","register":1,"side":"floor"}),
    );
    assert!(reg(&s, 1).locker.remote);
    assert!(s
        .snapshot()
        .calls
        .iter()
        .any(|c| c.kind == CallKind::AgeCheck));
    ok(
        &mut s,
        json!({"type":"locker_approve","register":1,"ok":true}),
    );
    assert_eq!(reg(&s, 1).locker.open, Some(1));
    assert!(s
        .snapshot()
        .calls
        .iter()
        .all(|c| c.kind != CallKind::AgeCheck));
}

#[test]
fn another_register_cannot_use_an_open_slot() {
    let mut s = Store::new(1, 2, 3);
    ok(
        &mut s,
        json!({"type":"locker_select","register":1,"side":"floor","slot":3}),
    );
    assert!(run(
        &mut s,
        json!({"type":"locker_select","register":2,"side":"floor","slot":3})
    )
    .is_err());
}
