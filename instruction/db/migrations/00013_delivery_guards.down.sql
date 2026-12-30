SET LOCAL search_path=agentdb,public;
DROP TRIGGER reset_review ON sessions;
DROP FUNCTION reset_review();
DROP FUNCTION work(bigint,text,jsonb);
ALTER FUNCTION work_before_delivery_guards(bigint,text,jsonb) RENAME TO work;
