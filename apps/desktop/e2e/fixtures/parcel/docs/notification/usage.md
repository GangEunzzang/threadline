# Sending messages

Every message goes through the outbox in `app/notification/outbox.py`. A worker picks up waiting rows and sends them, so a request never waits for a provider.

## Send

Call `NotificationService.send(to, text)`.
