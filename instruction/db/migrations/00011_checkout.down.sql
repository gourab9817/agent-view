SET LOCAL search_path=agentdb,public;
DO $$ BEGIN
 IF EXISTS(SELECT FROM drafts WHERE hook_tool IS NOT NULL) THEN
   RAISE EXCEPTION 'Cannot remove the checkout gate with intercepted drafts. Restore a compatible backup.';
 END IF;
END $$;
DROP TRIGGER hook_receipt ON events;
DROP FUNCTION hook_receipt();
DROP FUNCTION work(bigint,text,jsonb);
ALTER FUNCTION work_before_checkout(bigint,text,jsonb) RENAME TO work;
ALTER TABLE publications DROP COLUMN hook_call;
ALTER TABLE drafts DROP COLUMN hook_tool;
