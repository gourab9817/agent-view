SET LOCAL search_path=agentdb,public;
DO $$ BEGIN
 IF EXISTS(SELECT FROM conversations) OR EXISTS(SELECT FROM procedures WHERE NOT builtin)
 THEN RAISE EXCEPTION 'Restore a pre-workspace backup to avoid losing conversations or procedures.'; END IF;
END $$;
DROP FUNCTION work(bigint,text,jsonb);
ALTER FUNCTION work_before_workspace(bigint,text,jsonb) RENAME TO work;
DROP FUNCTION conversation_agent(bigint,text,jsonb), conversation_page(jsonb);
DROP TRIGGER pause_conversation ON sessions;
DROP FUNCTION pause_conversation();
DROP TABLE conversation_turns, conversations, procedures;
