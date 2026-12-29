DROP FUNCTION agentdb.ingest(jsonb);
ALTER FUNCTION agentdb.apply_event(jsonb) RENAME TO ingest;
