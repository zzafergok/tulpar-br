# Deploy Runbook

1. Run CI gate: `just ci`
2. Build container: `just docker-build`
3. Run migrations before starting new pods/containers:
   ```bash
   tulpar-cli migrate
   ```
4. Start API (`tulpar-server`) and background worker (`tulpar-worker`) separately.
5. Verify `/health/live` (200) and `/health/ready` (200 with DB + Redis UP).
