SET LOCAL search_path=agentdb,public;
DO $$ BEGIN
 IF EXISTS(SELECT FROM drafts WHERE delivery IS NOT NULL) OR EXISTS(SELECT FROM rules WHERE kind='checkout') THEN
   RAISE EXCEPTION 'Preserve the review history and restore a compatible backup.';
 END IF;
END $$;
DROP FUNCTION work(bigint,text,jsonb);
ALTER FUNCTION work_before_review(bigint,text,jsonb) RENAME TO work;
DROP FUNCTION review_delivery(bigint,text,jsonb);
DROP FUNCTION work_page(bigint[],jsonb);
ALTER FUNCTION page_before_review(bigint[],jsonb) RENAME TO work_page;
DROP TRIGGER checkout_seen ON events;
DROP FUNCTION checkout_seen();
DROP TABLE checkout_evidence;
ALTER TABLE drafts DROP COLUMN delivery, DROP COLUMN delivery_at;
