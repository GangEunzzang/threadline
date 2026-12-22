use crate::repos::Repos;
use chrono::{Local, NaiveDate, TimeZone};
use tl_core::report::{GroupBy, Period, Prepared, Report};
use tl_core::t;

/// Local midnight at the start of a day written `2026-03-02`.
fn day_start(day: &str) -> Result<i64, String> {
    let date = NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d").map_err(|_| t!("{day} isn't a date. Write it like 2026-03-02.", "{day}은(는) 날짜가 아니에요. 2026-03-02처럼 써 주세요."))?;
    let midnight = date.and_hms_opt(0, 0, 0).ok_or("not a time")?;
    Local.from_local_datetime(&midnight).earliest().map(|d| d.timestamp_millis()).ok_or_else(|| "not a time here".to_string())
}

/// What the notification about a report prepared on schedule says.
pub fn notice(repo: &str, prepared: &Prepared) -> (String, String) {
    let name = std::path::Path::new(repo).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| repo.to_string());
    let title = prepared.markdown.lines().next().unwrap_or_default().trim_start_matches(['#', ' ']).to_string();
    (title, t!("The report for {name} is ready to read and copy. It wasn't sent anywhere.", "{name} 보고서를 읽고 복사할 수 있어요. 어디에도 보내지 않았어요."))
}

impl Repos {
    /// The report for one repository, or with `all` for every repository in the recent list, written with `repo`'s template.
    pub fn report(&self, repo: &str, period: Option<Period>, all: bool, from: Option<&str>, to: Option<&str>) -> Result<Report, String> {
        let app = self.get(repo)?;
        let range = match (from.filter(|d| !d.trim().is_empty()), to.filter(|d| !d.trim().is_empty())) {
            (None, None) => app.report_range(period.unwrap_or_default()),
            (from, to) => {
                let now = chrono::Utc::now().timestamp_millis();
                let from_ms = from.map(day_start).transpose()?.unwrap_or(0);
                let to_ms = to.map(day_start).transpose()?.map_or(now + 1, |start| start + 86_400_000);
                app.report_range(Period::Custom { from_ms, to_ms })
            }
        };
        let mut work = Vec::new();
        if all {
            work.push(app.report_work());
            for info in self.recent().into_iter().filter(|r| r.path != repo && tl_core::remote::split_key(&r.path).is_none()) {
                if let Ok(other) = self.get(&info.path) {
                    work.push(other.report_work());
                }
            }
        }
        let mut report = app.report_over(&work, range);
        let template = app.report_settings().template;
        if matches!(template.group_by, GroupBy::Cycle | GroupBy::Project) {
            let offset_ms = Local.timestamp_millis_opt(report.from_ms).single().map_or(0, |d| i64::from(d.offset().local_minus_utc()) * 1000);
            tl_core::report::regroup(&mut report, &template, offset_ms, &self.linear.places());
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_read_in_local_time_and_a_typo_is_refused() {
        let start = day_start("2026-03-02").expect("a day");
        assert_eq!(Local.timestamp_millis_opt(start).single().map(|d| d.format("%Y-%m-%d %H:%M").to_string()).as_deref(), Some("2026-03-02 00:00"));
        assert!(day_start("March 2").is_err());
        let prepared = Prepared { at_ms: 0, from_ms: 0, to_ms: 0, markdown: "# Work report · Mar 2 – Mar 8\n\n**orders-api**\n".into(), text: String::new() };
        assert_eq!(notice("/work/orders-api", &prepared), ("Work report · Mar 2 – Mar 8".to_string(), "The report for orders-api is ready to read and copy. It wasn't sent anywhere.".to_string()));
    }
}
