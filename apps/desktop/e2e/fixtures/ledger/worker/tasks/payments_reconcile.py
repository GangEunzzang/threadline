from worker.celery_app import app


@app.task(bind=True, max_retries=3)
def reconcile(self) -> int:
    return 0
