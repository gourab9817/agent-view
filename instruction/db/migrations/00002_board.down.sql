SET LOCAL search_path = agentdb, public;
DROP VIEW cards;
DROP FUNCTION delete_session(uuid), save_lines(bigint,bigint,bigint,jsonb,text,boolean), ingest(jsonb), ticket_for(text);
DROP INDEX active_request;
ALTER TABLE requests DROP COLUMN due_at, DROP COLUMN notified_at;
ALTER TABLE agents DROP COLUMN origin;
ALTER TABLE sessions DROP COLUMN last_signal, DROP COLUMN ticket_manual;
