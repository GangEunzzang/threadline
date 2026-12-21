from fastapi import FastAPI

from api.auth.login import router as auth_router
from api.customers.staff import router as staff_customer_router
from api.invoices.customer import router as customer_invoice_router
from api.invoices.staff import router as staff_invoice_router
from api.notifications.staff import router as staff_notification_router
from api.payment_methods.customer import router as customer_payment_method_router
from api.payments.staff import router as staff_payment_router
from api.payments.webhook import router as payment_webhook_router
from api.reports.staff import router as staff_report_router
from core.config import settings


def setup_routers(app: FastAPI) -> None:
    app.include_router(auth_router, prefix=settings.API_PREFIX)
    app.include_router(staff_invoice_router, prefix=settings.API_PREFIX)
    app.include_router(customer_invoice_router, prefix=settings.API_PREFIX)
    app.include_router(staff_customer_router, prefix=settings.API_PREFIX)
    app.include_router(staff_payment_router, prefix=settings.API_PREFIX)
    app.include_router(customer_payment_method_router, prefix=settings.API_PREFIX)
    app.include_router(staff_notification_router, prefix=settings.API_PREFIX)
    app.include_router(staff_report_router, prefix=settings.API_PREFIX)
    app.include_router(payment_webhook_router)
