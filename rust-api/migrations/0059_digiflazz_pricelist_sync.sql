CREATE TABLE provider_pricelist_sync (
    provider TEXT PRIMARY KEY CHECK (provider = 'digiflazz'),
    enabled BOOLEAN NOT NULL DEFAULT false,
    interval_minutes INTEGER NOT NULL DEFAULT 30 CHECK (interval_minutes IN (15, 30, 60)),
    last_attempt_at TIMESTAMPTZ,
    last_success_at TIMESTAMPTZ,
    next_run_at TIMESTAMPTZ,
    last_error TEXT,
    cooldown_until TIMESTAMPTZ,
    lease_token UUID,
    lease_until TIMESTAMPTZ,
    CHECK ((lease_token IS NULL) = (lease_until IS NULL)),
    CHECK (enabled OR next_run_at IS NULL)
);
INSERT INTO provider_pricelist_sync(provider) VALUES ('digiflazz');
