# Incident Runbook

- Correlate failed requests using `x-request-id` in HTTP error envelopes (`requestId`) and JSON logs.
- Check PostgreSQL pool saturation & `statement_timeout` logs if `/health/ready` reports `database: "down"`.
- Check Redis connectivity and Apalis dead-letter/retry metrics if welcome/reset emails stall.
- Inspect `outbox_events` where `processed_at IS NULL` to verify transactional event backlog.
