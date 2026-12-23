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

/// Whether the last sound of `text` is a final consonant, and whether that consonant is ㄹ. Closing quotes and a trailing parenthesis are skipped.
fn final_of(text: &str) -> (bool, bool) {
    let mut rest = text;
    loop {
        let Some(c) = rest.chars().next_back() else { return (false, false) };
        if matches!(c, '”' | '’' | '"' | '\'' | '`' | '」' | '』' | '»' | '*' | '_' | ' ' | '\u{a0}') {
            rest = &rest[..rest.len() - c.len_utf8()];
            continue;
        }
        let open = match c {
            ')' => '(',
            ']' => '[',
            _ => break,
        };
        match rest.rfind(open) {
            Some(at) if at > 0 => rest = &rest[..at],
            _ => break,
        }
    }
    let Some(c) = rest.chars().next_back() else { return (false, false) };
    if ('가'..='힣').contains(&c) {
        let jong = (c as u32 - 0xAC00) % 28;
        return (jong != 0, jong == 8);
    }
    if let Some(d) = c.to_digit(10) {
        return (matches!(d, 0 | 1 | 3 | 6 | 7 | 8), matches!(d, 1 | 7 | 8));
    }
    if !c.is_ascii_alphabetic() {
        return (false, false);
    }
    let word: String = rest.chars().rev().take_while(char::is_ascii_alphabetic).collect::<Vec<_>>().into_iter().rev().collect();
    let upper = word.chars().all(|c| c.is_ascii_uppercase());
    let w = word.to_ascii_lowercase();
    let last = w.chars().next_back().unwrap_or(' ');
    let before = w.chars().rev().nth(1).unwrap_or(' ');
    if word.len() == 1 || (word.len() <= 5 && upper) {
        return (matches!(last, 'l' | 'm' | 'n' | 'r'), matches!(last, 'l' | 'r'));
    }
    match last {
        'l' => (true, true),
        'm' | 'n' => (true, false),
        _ if w.ends_with("ng") || w.ends_with("ck") => (true, false),
        'e' if !upper && matches!(before, 'l' | 'm' | 'n') && w.len() > 3 => (true, before == 'l'),
        'k' | 'p' | 't' if matches!(before, 'a' | 'e' | 'i' | 'o' | 'u') => (true, false),
        _ => (false, false),
    }
}

const MARKERS: &[(&str, &str, &str)] = &[("이(가)", "이", "가"), ("가(이)", "이", "가"), ("을(를)", "을", "를"), ("를(을)", "을", "를"), ("은(는)", "은", "는"), ("는(은)", "은", "는"), ("과(와)", "과", "와"), ("와(과)", "과", "와"), ("(으)로", "으로", "로"), ("(이)", "이", "")];

/// `text` with every Korean particle written as `이(가)`, `을(를)`, `은(는)`, `와(과)`, `(으)로` or `(이)` resolved from the word before it.
pub fn josa(text: String) -> String {
    if !text.contains('(') {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    'scan: while !rest.is_empty() {
        for (marker, with, without) in MARKERS {
            if let Some(after) = rest.strip_prefix(marker) {
                let (fin, rieul) = final_of(&out);
                out.push_str(if (*marker == "(으)로" && fin && !rieul) || (*marker != "(으)로" && fin) { with } else { without });
                rest = after;
                continue 'scan;
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// `t!("English {n}", "한국어 {n}", n = 3)` formats the text for the current language. In the Korean text a particle that depends on the word before it is written as a marker (`{name}이(가)`).
#[macro_export]
macro_rules! t {
    ($en:literal, $ko:literal $(,)?) => {
        if $crate::i18n::korean() { $crate::i18n::josa(format!($ko)) } else { format!($en) }
    };
    ($en:literal, $ko:literal, $($arg:tt)+) => {
        if $crate::i18n::korean() { $crate::i18n::josa(format!($ko, $($arg)+)) } else { format!($en, $($arg)+) }
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn particles_follow_the_word_before_them() {
        let j = |s: &str| super::josa(s.to_string());
        assert_eq!(j("문서이(가) 규칙이(가) 지도을(를) 결정은(는)"), "문서가 규칙이 지도를 결정은");
        assert_eq!(j("세션와(과) 지도와(과) 서울(으)로 부산(으)로 지도(으)로"), "세션과 지도와 서울로 부산으로 지도로");
        assert_eq!(j("v3(으)로 v2(으)로 v7(으)로 FEAT-12은(는) FEAT-10을(를)"), "v3으로 v2로 v7로 FEAT-12는 FEAT-10을");
        assert_eq!(j("CLAUDE.md와(과) AGENTS.md이(가)"), "CLAUDE.md와 AGENTS.md가");
        assert_eq!(j("package.json은(는) index.html을(를) main(으)로 index.html(으)로"), "package.json은 index.html을 main으로 index.html로");
        assert_eq!(j("PR을(를) API을(를) Threadline이(가) Notion와(과) Codex은(는) Slack을(를) GitHub을(를) README이(가)"), "PR을 API를 Threadline이 Notion과 Codex는 Slack을 GitHub를 README가");
        assert_eq!(j("“배송 조회”이(가) `pytest`이(가) node(pid 4120)이(가) MySQL(3306)을(를)"), "“배송 조회”가 `pytest`가 node(pid 4120)가 MySQL(3306)을");
        assert_eq!(j("“초안”(이)라고, “메모”(이)라고"), "“초안”이라고, “메모”라고");
        assert_eq!(j("파일 (3개)"), "파일 (3개)");
        let (name, port) = ("node", 8010);
        assert_eq!(super::in_language(true, || t!("{name} holds {port}", "{name}이(가) {port}번 포트를 쓰고 있어요")), "node가 8010번 포트를 쓰고 있어요");
        assert_eq!(super::in_language(true, || t!("{} is gone", "{}은(는) 없어요", "main")), "main은 없어요");
    }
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
