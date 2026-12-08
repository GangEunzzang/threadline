use std::sync::atomic::{AtomicBool, Ordering};

static KOREAN: AtomicBool = AtomicBool::new(false);

/// The interface language the app last sent; text the daemon writes for people follows it.
pub fn set_korean(on: bool) {
    KOREAN.store(on, Ordering::Relaxed);
}

pub fn korean() -> bool {
    KOREAN.load(Ordering::Relaxed)
}

/// `t!("English {n}", "한국어 {n}", n = 3)` formats the text for the current language.
#[macro_export]
macro_rules! t {
    ($en:literal, $ko:literal $(,)?) => {
        if $crate::i18n::korean() { format!($ko) } else { format!($en) }
    };
    ($en:literal, $ko:literal, $($arg:tt)+) => {
        if $crate::i18n::korean() { format!($ko, $($arg)+) } else { format!($en, $($arg)+) }
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn picks_the_language() {
        let n = 2;
        super::set_korean(true);
        assert_eq!(t!("{n} files", "파일 {n}개"), "파일 2개");
        super::set_korean(false);
        assert_eq!(t!("{} files", "파일 {}개", n), "2 files");
    }
}
