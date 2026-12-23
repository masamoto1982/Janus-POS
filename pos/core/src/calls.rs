use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CallKind {
    /// お客様が呼び鈴を押した
    CustomerHelp,
    /// 出金ボックスに釣り銭が残っている
    ChangeLeft,
}

impl CallKind {
    /// 呼び出し画面の「用件：〇〇」に出す短い用件
    pub fn topic(self) -> &'static str {
        match self {
            CallKind::CustomerHelp => "呼び出し",
            CallKind::ChangeLeft => "釣銭忘れ",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CallKind::CustomerHelp => "お呼び出し",
            CallKind::ChangeLeft => "釣銭忘れ",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Call {
    pub id: u32,
    pub register: u8,
    pub kind: CallKind,
    pub label: &'static str,
    /// 用件（[`CallKind::topic`]）
    pub topic: &'static str,
    pub created_at: u64,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ResolvedCall {
    pub id: u32,
    pub register: u8,
    pub label: &'static str,
    pub created_at: u64,
    pub resolved_at: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Calls {
    pub(crate) next_id: u32,
    pub open: Vec<Call>,
    pub history: Vec<ResolvedCall>,
    pub raised: u64,
}

impl Calls {
    pub fn raise(
        &mut self,
        register: u8,
        kind: CallKind,
        now: u64,
        detail: impl Into<String>,
    ) -> bool {
        if self
            .open
            .iter()
            .any(|c| c.register == register && c.kind == kind)
        {
            return false;
        }
        self.next_id += 1;
        let detail = detail.into();
        self.open.push(Call {
            id: self.next_id,
            register,
            kind,
            label: kind.label(),
            topic: kind.topic(),
            created_at: now,
            detail,
        });
        self.raised += 1;
        true
    }

    pub fn resolve(&mut self, register: u8, kind: CallKind, now: u64) {
        while let Some(i) = self
            .open
            .iter()
            .position(|c| c.register == register && c.kind == kind)
        {
            let c = self.open.remove(i);
            self.history.push(ResolvedCall {
                id: c.id,
                register: c.register,
                label: c.label,
                created_at: c.created_at,
                resolved_at: now,
            });
            if self.history.len() > 30 {
                self.history.remove(0);
            }
        }
    }

    pub fn for_register(&self, register: u8) -> Vec<Call> {
        self.open
            .iter()
            .filter(|c| c.register == register)
            .cloned()
            .collect()
    }

    pub fn is_open(&self, register: u8, kind: CallKind) -> bool {
        self.open
            .iter()
            .any(|c| c.register == register && c.kind == kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_are_independent_per_register_and_kind() {
        let mut c = Calls::default();
        assert!(c.raise(2, CallKind::ChangeLeft, 0, ""));
        assert!(c.raise(1, CallKind::CustomerHelp, 1, ""));
        assert!(
            !c.raise(2, CallKind::ChangeLeft, 2, ""),
            "duplicate is not raised twice"
        );
        c.resolve(1, CallKind::CustomerHelp, 3);
        assert!(c.is_open(2, CallKind::ChangeLeft));
        assert!(!c.is_open(1, CallKind::CustomerHelp));
    }
}
