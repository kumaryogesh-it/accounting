-- 0001_initial_schema.sql
-- Core extensions and shared database utility functions.

CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- Automatically updates the `updated_at` column on row modification.
CREATE OR REPLACE FUNCTION trigger_set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Prevents modification or deletion of immutable records (e.g., audit_logs, posted journals).
CREATE OR REPLACE FUNCTION trigger_prevent_mutation()
RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'Records in % are immutable and cannot be %d', TG_TABLE_NAME, TG_OP;
END;
$$ LANGUAGE plpgsql;
