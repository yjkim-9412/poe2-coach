//! The desktop app and CLI each own one locale. A scoped override pins the
//! language for synchronous work (including tests) without changing other threads.
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ko,
    En,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);
thread_local! {
    static OVERRIDE: Cell<Option<Lang>> = const { Cell::new(None) };
}

impl Lang {
    pub fn activate(self) {
        ENGLISH.store(self == Self::En, Ordering::Release);
    }

    pub fn current() -> Self {
        OVERRIDE.get().unwrap_or_else(|| {
            if ENGLISH.load(Ordering::Acquire) {
                Self::En
            } else {
                Self::Ko
            }
        })
    }

    pub fn with<T>(self, f: impl FnOnce() -> T) -> T {
        struct Reset(Option<Lang>);
        impl Drop for Reset {
            fn drop(&mut self) {
                OVERRIDE.set(self.0);
            }
        }
        let _reset = Reset(OVERRIDE.replace(Some(self)));
        f()
    }

    pub fn pick<T>(self, ko: T, en: T) -> T {
        match self {
            Self::Ko => ko,
            Self::En => en,
        }
    }

    pub fn display<'a>(self, custom: Option<&'a str>, official: &'a str) -> &'a str {
        custom
            .filter(|s| self == Self::Ko || !s.chars().any(|c| ('가'..='힣').contains(&c)))
            .unwrap_or(official)
    }
}

#[macro_export]
macro_rules! tr {
    ($ko:expr, $en:expr) => {
        $crate::Lang::current().pick($ko, $en)
    };
}

// Literal formats keep interpolation checked at compile time in both languages.
#[macro_export]
macro_rules! tr_format {
    ($ko:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::Lang::current() {
            $crate::Lang::Ko => format!($ko $(, $arg)*),
            $crate::Lang::En => format!($en $(, $arg)*),
        }
    };
}

#[macro_export]
macro_rules! tr_count {
    ($n:expr, $ko:literal, $one:literal, $other:literal $(, $arg:expr)* $(,)?) => {
        match $crate::Lang::current() {
            $crate::Lang::Ko => format!($ko $(, $arg)*),
            $crate::Lang::En if $n == 1 => format!($one $(, $arg)*),
            $crate::Lang::En => format!($other $(, $arg)*),
        }
    };
}
