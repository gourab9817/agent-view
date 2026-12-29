SET LOCAL search_path=agentdb,public;
DROP TRIGGER inventory ON events;
DROP FUNCTION note_inventory(),work_hints(bigint[]),work(bigint,text,jsonb);
ALTER FUNCTION execute_work(bigint,text,jsonb) RENAME TO work;
