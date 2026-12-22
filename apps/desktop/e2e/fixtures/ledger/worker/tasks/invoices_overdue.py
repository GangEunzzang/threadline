from worker.celery_app import app


@app.task(name="worker.tasks.invoices_overdue.mark_overdue")
def mark_overdue() -> int:
    """Marks unpaid invoices past their due date."""
    return 0
