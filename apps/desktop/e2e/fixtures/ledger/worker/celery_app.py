from celery import Celery
from celery.schedules import crontab

app = Celery("ledger")

app.conf.beat_schedule = {
    "invoices-overdue": {"task": "worker.tasks.invoices_overdue.mark_overdue", "schedule": crontab(minute=0, hour=6)},
    "payments-reconcile": {"task": "worker.tasks.payments_reconcile.reconcile", "schedule": crontab(minute="*/15")},
}
