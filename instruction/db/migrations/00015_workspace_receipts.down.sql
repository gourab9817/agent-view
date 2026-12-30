SET LOCAL search_path=agentdb,public;
DO $$ BEGIN
 IF EXISTS(SELECT FROM conversation_turns WHERE native_turn IS NOT NULL AND state='running')
 THEN RAISE EXCEPTION 'Resolve active native turns before downgrade.'; END IF;
END $$;
DROP FUNCTION work(bigint,text,jsonb);
ALTER FUNCTION work_before_receipts(bigint,text,jsonb) RENAME TO work;
DROP TRIGGER workspace_receipt ON events;
DROP TRIGGER remember_pickup ON conversation_turns;
DROP FUNCTION workspace_receipt(),remember_pickup();
ALTER TABLE conversation_turns DROP COLUMN native_turn,DROP COLUMN native_at;
