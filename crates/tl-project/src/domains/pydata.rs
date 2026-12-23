//! Python's data model, background work and outside calls: SQLAlchemy, SQLModel and Django models; Celery and other
//! task queues, schedulers and consumers; HTTP clients and message queues.

use super::text::*;
use super::{dir_of, file_name, Found, Sources};
use std::collections::HashMap;
use tl_core::domains::{CallKind, ExternalCall, Job, JobKind, Relation, RelationKind, Table};

/// Each class of a file: its name, the bases it lists, its line, and its body.
pub(crate) fn classes(text: &str) -> Vec<(&str, &str, u32, &str)> {
    let starts = line_starts(text);
    let mut out = Vec::new();
    for (n, start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(text.len());
        let line = &text[*start..end];
        let indent = line.len() - line.trim_start().len();
        let Some(rest) = line.trim_start().strip_prefix("class ") else { continue };
        let name = ident(rest);
        if name.is_empty() {
            continue;
        }
        let open = start + indent + 6 + name.len();
        let (bases, head_end) = match text[open..].starts_with('(').then(|| balanced(text, open)).flatten() {
            Some((inner, close)) => (inner, close),
            None => ("", open),
        };
        let body_start = text[head_end..].find('\n').map(|i| head_end + i + 1).unwrap_or(text.len());
        let mut body_end = body_start;
        for (m, s) in starts.iter().enumerate().skip(n + 1).filter(|(_, s)| **s >= body_start) {
            let e = starts.get(m + 1).copied().unwrap_or(text.len());
            let l = &text[*s..e];
            if !l.trim().is_empty() && l.len() - l.trim_start().len() <= indent {
                break;
            }
            body_end = e;
        }
        out.push((name, bases, n as u32 + 1, &text[body_start..body_end]));
    }
    out
}

fn first_target(inner: &str) -> Option<String> {
    let first = split_top(inner, b',').into_iter().next()?;
    if first.contains('=') && !first.starts_with(['"', '\'']) {
        return None;
    }
    let name = str_lit(first).unwrap_or_else(|| first.to_string());
    let name = last_ident(&name).to_string();
    (!name.is_empty()).then_some(name)
}

fn push(relations: &mut Vec<Relation>, to: String, kind: RelationKind) {
    if !to.is_empty() && !relations.iter().any(|r| r.to == to) {
        relations.push(Relation { to, kind });
    }
}

fn alchemy_relations(entity: &str, body: &str) -> Vec<Relation> {
    let mut out = Vec::new();
    for marker in ["relationship(", "Relationship("] {
        for at in words(body, marker) {
            let Some((inner, _)) = balanced(body, at + marker.len() - 1) else { continue };
            let line_start = body[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
            let line = &body[line_start..at];
            let annotated = line.split_once(':').map(|(_, a)| a.trim().trim_end_matches('=').trim()).filter(|a| !a.is_empty());
            let many = line.contains("list[") || line.contains("List[") || inner.contains("uselist=True");
            let target = first_target(inner).or_else(|| annotated.map(|a| last_ident(a.trim_end_matches([']', '"', '\'', ' '])).to_string())).filter(|t| camel(t));
            let kind = if inner.contains("secondary=") || inner.contains("link_model=") { RelationKind::ManyToMany } else if many { RelationKind::HasMany } else { RelationKind::BelongsTo };
            if let Some(t) = target.filter(|t| t != entity || !many) {
                push(&mut out, t, kind);
            }
        }
    }
    for at in words(body, "ForeignKey(") {
        let Some((inner, _)) = balanced(body, at + 10) else { continue };
        let Some(target) = split_top(inner, b',').first().and_then(|f| str_lit(f)) else { continue };
        let mut parts: Vec<&str> = target.split('.').collect();
        parts.pop();
        if let Some(table) = parts.last().filter(|_| !out.iter().any(|r: &Relation| snake(&r.to) == *parts.last().unwrap_or(&"") || plural(&snake(&r.to)) == *parts.last().unwrap_or(&""))) {
            push(&mut out, table.to_string(), RelationKind::BelongsTo);
        }
    }
    out
}

fn django_relations(entity: &str, body: &str) -> Vec<Relation> {
    let mut out = Vec::new();
    for (marker, kind) in [("ForeignKey(", RelationKind::BelongsTo), ("OneToOneField(", RelationKind::HasOne), ("ManyToManyField(", RelationKind::ManyToMany)] {
        for at in words(body, marker) {
            let Some((inner, _)) = balanced(body, at + marker.len() - 1) else { continue };
            let first = split_top(inner, b',').into_iter().next().unwrap_or(inner);
            let first = kwarg(&[first], "to").unwrap_or(first);
            let target = str_lit(first).unwrap_or_else(|| first.to_string());
            let target = if target == "self" { entity.to_string() } else { last_ident(&target).to_string() };
            if camel(&target) {
                push(&mut out, target, kind);
            } else if target == "AUTH_USER_MODEL" {
                push(&mut out, "User".to_string(), kind);
            }
        }
    }
    out
}

/// Declarative bases that name their tables after the class (`def __tablename__(cls)`), with how each does it, and
/// every class below them.
fn named_by_base(src: &Sources) -> HashMap<String, fn(&str) -> String> {
    let texts: Vec<&str> = src.of(&["py"]).filter(|(rel, text)| !super::test_code(rel, text)).map(|(_, text)| text).collect();
    let mut out: HashMap<String, fn(&str) -> String> = HashMap::new();
    for text in texts.iter().filter(|t| t.contains("def __tablename__")) {
        for (name, _, _, body) in classes(text) {
            if let Some(at) = body.find("def __tablename__") {
                let rule = clip(&body[at..], 300);
                out.insert(name.to_string(), if rule.contains("re.sub") || rule.contains("snake") || rule.contains("underscore") { snake } else { str::to_lowercase });
            }
        }
    }
    let below: Vec<(&str, &str)> = if out.is_empty() { Vec::new() } else { texts.iter().filter(|t| t.contains("class ")).flat_map(|t| classes(t).into_iter().map(|(name, bases, _, _)| (name, bases))).collect() };
    for _ in 0..4 {
        for (name, bases) in &below {
            if let Some(rule) = bases.split(',').find_map(|b| out.get(last_ident(b)).copied()) {
                out.entry(name.to_string()).or_insert(rule);
            }
        }
    }
    out
}

fn tables(rel: &str, text: &str, auto: &HashMap<String, fn(&str) -> String>, out: &mut Found) {
    let django = text.contains("django.db");
    let flask = !django && text.contains(".Model)");
    let own = !auto.is_empty() && text.contains("olumn(");
    let alchemy = text.contains("__tablename__") || text.contains("table=True") || flask || own;
    if !django && !alchemy && !text.contains("Table(") {
        return;
    }
    let all = classes(text);
    let mut models: Vec<&str> = Vec::new();
    if django {
        for (name, bases, _, _) in &all {
            let based = |b: &str| {
                let last = last_ident(b);
                models.contains(&last) || (last.ends_with("Model") && last != "Model")
            };
            if bases.contains("models.Model") || bases.trim() == "Model" || bases.split(',').any(based) {
                models.push(name);
            }
        }
    }
    for (name, bases, line, body) in all {
        if name == "Meta" {
            continue;
        }
        let tablename = body.lines().map(str::trim).find_map(|l| l.strip_prefix("__tablename__").map(|r| r.trim_start_matches([' ', ':', 's', 't', 'r', '=']))).and_then(str_lit);
        let sqlmodel = bases.contains("table=True");
        let based = |b: &str| b.trim().ends_with("db.Model") || b.trim().ends_with("database.Model");
        let mapped = body.contains("olumn(") && !body.contains("__abstract__") && !body.contains("def __tablename__");
        let tablename = tablename
            .or_else(|| (own && mapped).then(|| bases.split(',').find_map(|b| auto.get(last_ident(b)))).flatten().map(|rule| rule(name)))
            .or_else(|| (flask && mapped && bases.split(',').any(based)).then(|| snake(name)));
        if tablename.is_some() || sqlmodel {
            out.frameworks.insert(if sqlmodel { "SQLModel" } else { "SQLAlchemy" });
            let columns = if sqlmodel { body.lines().filter(|l| l.trim().split_once(':').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(is_ident)) && !l.contains("Relationship(")).count() } else { body.matches("mapped_column(").count() + words(body, "Column(").count() };
            out.tables.push(Table { name: tablename.unwrap_or_else(|| name.to_lowercase()), entity: name.to_string(), file: rel.to_string(), line, columns: columns as u32, relations: alchemy_relations(name, body) });
            continue;
        }
        if models.contains(&name) && !body.contains("abstract = True") && !body.contains("abstract=True") {
            let app = match file_name(rel) {
                "models.py" => file_name(dir_of(rel)),
                _ => file_name(dir_of(dir_of(rel))),
            };
            let named = body.lines().map(str::trim).find_map(|l| l.strip_prefix("db_table").map(|r| r.trim_start_matches([' ', '=']))).and_then(str_lit);
            let columns = body.lines().filter(|l| l.contains("= models.") && l.contains('(')).count();
            out.frameworks.insert("Django ORM");
            out.tables.push(Table { name: named.unwrap_or_else(|| format!("{}_{}", app.to_lowercase(), name.to_lowercase())), entity: name.to_string(), file: rel.to_string(), line, columns: columns as u32, relations: django_relations(name, body) });
        }
    }
    if text.contains("Table(") && text.contains("Column(") {
        let starts = line_starts(text);
        for at in words(text, "Table(") {
            let Some((inner, _)) = balanced(text, at + 5) else { continue };
            let args = split_top(inner, b',');
            let line_start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
            let var = ident(text[line_start..at].trim_start());
            let (Some(name), true, false) = (args.first().and_then(|a| str_lit(a)), inner.contains("Column("), var.is_empty()) else { continue };
            let mut relations = Vec::new();
            for fk in words(inner, "ForeignKey(") {
                if let Some(t) = balanced(inner, fk + 10).and_then(|(i, _)| split_top(i, b',').first().and_then(|f| str_lit(f))).and_then(|t| t.rsplit_once('.').map(|(table, _)| table.rsplit('.').next().unwrap_or(table).to_string())) {
                    push(&mut relations, t, RelationKind::BelongsTo);
                }
            }
            out.frameworks.insert("SQLAlchemy");
            out.tables.push(Table { name, entity: var.to_string(), file: rel.to_string(), line: line_at(&starts, at), columns: words(inner, "Column(").count() as u32, relations });
        }
    }
}

/// The function a decorator sits on.
fn function_below(text: &str, from: usize) -> Option<&str> {
    text[from..].lines().skip(1).take(12).find_map(|l| l.trim_start().strip_prefix("async def ").or_else(|| l.trim_start().strip_prefix("def ")).map(ident))
}

fn short(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    one.chars().take(60).collect()
}

/// Jobs of a file, each with the function it decorates so a schedule can find it later.
fn jobs(rel: &str, text: &str, out: &mut Vec<(Job, String)>) {
    if !text.contains('@') && !text.contains("add_job(") && !text.contains("Consumer(") {
        return;
    }
    let celery = text.contains("celery");
    let starts = line_starts(text);
    for (n, start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(text.len());
        let raw = &text[*start..end];
        let line = raw.trim();
        let offset = start + (raw.len() - raw.trim_start().len());
        if let Some(decorator) = line.strip_prefix('@') {
            let target = decorator.split('(').next().unwrap_or_default().trim();
            let last = target.rsplit('.').next().unwrap_or(target);
            let kind = match last {
                "task" if target.contains('.') || celery => JobKind::Task,
                "shared_task" | "actor" | "db_task" | "background_task" => JobKind::Task,
                "periodic_task" | "db_periodic_task" | "scheduled_job" | "repeat_every" | "cron" | "scheduled" => JobKind::Cron,
                "subscriber" | "kafka_listener" | "consumer" | "on_message" => JobKind::Consumer,
                _ => continue,
            };
            let args = decorator.find('(').and_then(|open| balanced(text, offset + 1 + open)).map(|(inner, _)| inner).unwrap_or_default();
            let parts = split_top(args, b',');
            let Some(function) = function_below(text, offset) else { continue };
            let named = kwarg(&parts, "name").map(|n| str_lit(n).unwrap_or_else(|| last_ident(n).to_string()));
            let schedule = match kind {
                JobKind::Cron => Some(short(args)).filter(|s| !s.is_empty()),
                JobKind::Consumer => strings(args).into_iter().next(),
                JobKind::Task => None,
            };
            out.push((Job { name: named.unwrap_or_else(|| function.to_string()), kind, schedule, file: rel.to_string(), line: n as u32 + 1 }, function.to_string()));
            continue;
        }
        if let Some(at) = line.find(".add_job(")
            && let Some((inner, _)) = balanced(text, offset + at + 8)
        {
            let args = split_top(inner, b',');
            if let Some(name) = args.first().map(|a| last_ident(a).to_string()).filter(|n| !n.is_empty()) {
                out.push((Job { name: name.clone(), kind: JobKind::Cron, schedule: Some(short(&args[1..].join(", "))).filter(|s| !s.is_empty()), file: rel.to_string(), line: n as u32 + 1 }, name));
            }
        }
        for marker in ["KafkaConsumer(", "AIOKafkaConsumer("] {
            if let Some(at) = line.find(marker)
                && let Some((inner, _)) = balanced(text, offset + at + marker.len() - 1)
                && let Some(topic) = split_top(inner, b',').first().and_then(|a| str_lit(a))
            {
                out.push((Job { name: topic.clone(), kind: JobKind::Consumer, schedule: Some(topic), file: rel.to_string(), line: n as u32 + 1 }, String::new()));
            }
        }
    }
}

/// `"task": "x.y.z", "schedule": crontab(hour=3)` entries of a Celery beat schedule.
fn beat(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for marker in ["\"task\":", "'task':"] {
        for (at, _) in text.match_indices(marker) {
            let rest = &text[at + marker.len()..];
            let task = rest.split([',', '\n', '}']).next().unwrap_or_default().trim();
            let task = str_lit(task).unwrap_or_else(|| last_ident(task).to_string());
            let window = clip(rest, 400);
            let Some(sched) = window.find("\"schedule\":").or_else(|| window.find("'schedule':")).map(|i| &window[i + 11..]) else { continue };
            let value = split_top(sched.split('}').next().unwrap_or(sched), b',').into_iter().next().unwrap_or_default();
            if !task.is_empty() && !value.is_empty() {
                out.push((task, short(value)));
            }
        }
    }
    out
}

const HTTP: &[(&str, &str)] = &[("requests.", "requests"), ("httpx.", "httpx"), ("aiohttp.ClientSession(", "aiohttp"), ("urllib.request.urlopen(", "urllib"), ("urllib3.", "urllib3")];
const HTTP_CALLS: &[&str] = &["get(", "post(", "put(", "patch(", "delete(", "request(", "Session(", "AsyncClient(", "Client(", "stream(", "PoolManager(", "head("];

fn calls(rel: &str, text: &str, out: &mut Found) {
    if !["requests", "httpx", "aiohttp", "urllib", "boto3", "Kafka", "pika"].iter().any(|w| text.contains(w)) {
        return;
    }
    let lines: Vec<&str> = text.lines().collect();
    // A client made on one line names its host where it is used, a few lines down in the same block.
    let host = |n: usize| {
        let indent = |l: &str| l.len() - l.trim_start().len();
        host_in(lines[n]).or_else(|| lines[n + 1..].iter().take(12).take_while(|l| l.trim().is_empty() || indent(l) >= indent(lines[n])).find_map(|l| host_in(l)))
    };
    for (n, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.starts_with('#') || t.starts_with("import ") || t.starts_with("from ") {
            continue;
        }
        let at = n as u32 + 1;
        for (marker, via) in HTTP {
            if let Some(i) = t.find(marker)
                && (marker.ends_with('(') || HTTP_CALLS.iter().any(|c| t[i + marker.len()..].starts_with(c)))
                && !t[..i].ends_with(|c: char| is_ident(c) || c == '.')
            {
                out.call(ExternalCall { kind: CallKind::Http, via: via.to_string(), target: host(n), file: rel.to_string(), line: at });
            }
        }
        for marker in ["boto3.client(", "boto3.resource("] {
            if let Some(i) = t.find(marker) {
                let service = strings(&t[i..]).into_iter().next().unwrap_or_default();
                let queue = ["sqs", "sns", "kinesis", "events", "eventbridge"].contains(&service.as_str());
                out.call(ExternalCall { kind: if queue { CallKind::Queue } else { CallKind::Http }, via: format!("boto3 {service}").trim().to_string(), target: None, file: rel.to_string(), line: at });
            }
        }
        for (marker, via) in [("KafkaProducer(", "kafka"), ("pika.BlockingConnection(", "rabbitmq"), ("pika.SelectConnection(", "rabbitmq")] {
            if t.contains(marker) {
                out.call(ExternalCall { kind: CallKind::Queue, via: via.to_string(), target: None, file: rel.to_string(), line: at });
            }
        }
    }
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    let mut found_jobs: Vec<(Job, String)> = Vec::new();
    let mut schedules: Vec<(String, String)> = Vec::new();
    let auto = named_by_base(src);
    for (rel, text) in src.of(&["py"]) {
        if super::test_code(rel, text) {
            continue;
        }
        tables(rel, text, &auto, out);
        jobs(rel, text, &mut found_jobs);
        calls(rel, text, out);
        if text.contains("schedule") && text.contains("task") {
            schedules.extend(beat(text));
        }
    }
    if found_jobs.iter().any(|(j, _)| j.kind == JobKind::Task) {
        out.frameworks.insert("Celery");
    }
    for (mut job, function) in found_jobs {
        if let Some((_, when)) = schedules.iter().find(|(task, _)| *task == job.name || task.rsplit('.').next() == Some(function.as_str()) && !function.is_empty()) {
            job.kind = JobKind::Cron;
            job.schedule = Some(when.clone());
        }
        out.jobs.push(job);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;
    use tl_core::domains::{CallKind, JobKind, Relation, RelationKind};

    #[test]
    fn sqlalchemy_sqlmodel_and_django_models_become_tables() {
        let found = scan(&[
            ("requirements.txt", "sqlalchemy\nsqlmodel\ndjango\n"),
            (
                "app/orders/entity.py",
                "class OrderEntity(Base):\n    \"\"\"Orders.\"\"\"\n\n    __tablename__ = \"orders\"\n\n    id: Mapped[int] = mapped_column(primary_key=True)\n    customer_id: Mapped[int] = mapped_column(ForeignKey(\"customers.id\"))\n    lines: Mapped[list[\"OrderLineEntity\"]] = relationship(back_populates=\"order\")\n    customer = relationship(\"CustomerEntity\")\n\n\nclass OrderLineEntity(Base):\n    __tablename__: str = \"order_lines\"\n    order_id = Column(Integer, ForeignKey(\"orders.id\"))\n",
            ),
            ("app/heroes.py", "class Hero(SQLModel, table=True):\n    id: int | None = Field(default=None, primary_key=True)\n    team_id: int | None = Field(default=None, foreign_key=\"team.id\")\n    team: Optional[\"Team\"] = Relationship(back_populates=\"heroes\")\n"),
            ("app/legacy.py", "audit = Table(\n    \"audit_log\",\n    metadata,\n    Column(\"id\", Integer, primary_key=True),\n    Column(\"order_id\", ForeignKey(\"orders.id\")),\n)\n"),
            (
                "shop/models.py",
                "from django.db import models\n\nclass Base(models.Model):\n    class Meta:\n        abstract = True\n\nclass Product(Base):\n    name = models.CharField(max_length=80)\n    category = models.ForeignKey(\"catalog.Category\", on_delete=models.CASCADE)\n    tags = models.ManyToManyField(Tag)\n\n    class Meta:\n        db_table = \"products\"\n\nclass Tag(models.Model):\n    label = models.CharField(max_length=20)\n",
            ),
        ]);
        let t = |entity: &str| found.tables.iter().find(|t| t.entity == entity).unwrap_or_else(|| panic!("{entity} in {:?}", found.tables)).clone();
        let rel = |to: &str, kind| Relation { to: to.to_string(), kind };
        assert_eq!((t("OrderEntity").name, t("OrderEntity").line, t("OrderEntity").columns), ("orders".to_string(), 1, 2));
        assert_eq!(t("OrderEntity").relations, vec![rel("OrderLineEntity", RelationKind::HasMany), rel("CustomerEntity", RelationKind::BelongsTo), rel("customers", RelationKind::BelongsTo)]);
        assert_eq!((t("OrderLineEntity").name, t("OrderLineEntity").relations), ("order_lines".to_string(), vec![rel("orders", RelationKind::BelongsTo)]));
        assert_eq!((t("Hero").name, t("Hero").columns, t("Hero").relations), ("hero".to_string(), 2, vec![rel("Team", RelationKind::BelongsTo)]));
        assert_eq!((t("audit").name, t("audit").columns, t("audit").relations), ("audit_log".to_string(), 2, vec![rel("orders", RelationKind::BelongsTo)]));
        assert_eq!((t("Product").name, t("Product").columns), ("products".to_string(), 3));
        assert_eq!(t("Product").relations, vec![rel("Category", RelationKind::BelongsTo), rel("Tag", RelationKind::ManyToMany)]);
        assert_eq!(t("Tag").name, "shop_tag");
        assert!(found.tables.iter().all(|t| t.entity != "Base" && t.entity != "Meta"));
        assert_eq!(found.frameworks, vec!["Django ORM", "SQLAlchemy", "SQLModel"]);
    }

    #[test]
    fn celery_tasks_schedules_consumers_and_outside_calls() {
        let found = scan(&[
            ("requirements.txt", "celery\nfastapi\n"),
            ("worker/tasks/mail.py", "from worker.celery_app import app\n\n@app.task(bind=True, name=MAIL_POLL, max_retries=0)\ndef poll_mail(self):\n    requests.get(\"https://api.mail.example/v1/status\")\n\n\n@shared_task\ndef send_digest():\n    ...\n"),
            ("worker/celery_app.py", "app.conf.beat_schedule = {\n    \"poll\": {\"task\": MAIL_POLL, \"schedule\": crontab(minute=\"*/5\")},\n    \"digest\": {\n        \"task\": \"worker.tasks.mail.send_digest\",\n        \"schedule\": 3600.0,\n    },\n}\n"),
            ("app/events.py", "consumer = KafkaConsumer(\"orders.created\", bootstrap_servers=servers)\nsqs = boto3.client(\"sqs\")\nasync with httpx.AsyncClient() as client:\n    pass\n"),
        ]);
        let rows: Vec<(String, JobKind, Option<String>, u32)> = found.jobs.iter().map(|j| (j.name.clone(), j.kind, j.schedule.clone(), j.line)).collect();
        assert_eq!(
            rows,
            vec![
                ("orders.created".to_string(), JobKind::Consumer, Some("orders.created".to_string()), 1),
                ("MAIL_POLL".to_string(), JobKind::Cron, Some("crontab(minute=\"*/5\")".to_string()), 3),
                ("send_digest".to_string(), JobKind::Cron, Some("3600.0".to_string()), 8),
            ]
        );
        let calls: Vec<(CallKind, String, Option<String>, String)> = found.calls.iter().map(|c| (c.kind, c.via.clone(), c.target.clone(), c.file.clone())).collect();
        assert_eq!(
            calls,
            vec![
                (CallKind::Queue, "boto3 sqs".to_string(), None, "app/events.py".to_string()),
                (CallKind::Http, "httpx".to_string(), None, "app/events.py".to_string()),
                (CallKind::Http, "requests".to_string(), Some("api.mail.example".to_string()), "worker/tasks/mail.py".to_string()),
            ]
        );
    }
}
