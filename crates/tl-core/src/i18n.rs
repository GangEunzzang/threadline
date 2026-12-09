use std::sync::atomic::{AtomicBool, Ordering};

static KOREAN: AtomicBool = AtomicBool::new(false);

/// The interface language the app last sent; text the daemon writes for people follows it.
pub fn set_korean(on: bool) {
    KOREAN.store(on, Ordering::Relaxed);
}

thread_local! {
    static SPEAKING: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub fn korean() -> bool {
    SPEAKING.with(|s| s.get()).unwrap_or_else(|| KOREAN.load(Ordering::Relaxed))
}

/// Runs `f` with text on this thread in another client's language (a phone's), whatever the Mac's is.
pub fn speaking<R>(korean: bool, f: impl FnOnce() -> R) -> R {
    let before = SPEAKING.with(|s| s.replace(Some(korean)));
    let out = f();
    SPEAKING.with(|s| s.set(before));
    out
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
        assert_eq!(super::speaking(true, || t!("{n} files", "파일 {n}개")), "파일 2개");
        assert_eq!(t!("{n} files", "파일 {n}개"), "2 files");
    }
}
