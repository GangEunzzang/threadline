use std::sync::atomic::{AtomicBool, Ordering};

static KOREAN: AtomicBool = AtomicBool::new(false);

/// The interface language the app last sent; text the daemon writes for people follows it.
pub fn set_korean(on: bool) {
    KOREAN.store(on, Ordering::Relaxed);
}

thread_local! {
    static OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub fn korean() -> bool {
    OVERRIDE.with(|o| o.get()).unwrap_or_else(|| KOREAN.load(Ordering::Relaxed))
}

/// Runs `f` with text in the given language on this thread, whatever the app's language is; for words written to other people, like bot replies.
pub fn in_language<T>(korean: bool, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.with(|o| o.set(self.0));
        }
    }
    let _restore = Restore(OVERRIDE.with(|o| o.replace(Some(korean))));
    f()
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
        assert_eq!(super::in_language(true, || t!("{n} files", "파일 {n}개")), "파일 2개", "one thread can write in another language");
        assert_eq!(t!("{n} files", "파일 {n}개"), "2 files", "and goes back after");
    }
}
