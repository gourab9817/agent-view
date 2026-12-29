SET LOCAL search_path=agentdb,public;
DROP FUNCTION work(bigint,text,jsonb),work_review(agents,bigint,text,jsonb),advance_run(tasks),work_limits(),issue(text,text);
DROP VIEW work_tasks,work_criteria;
DROP INDEX work_queue,handoff_once;
ALTER TABLE rules DROP COLUMN owner_no;
ALTER TABLE tasks DROP COLUMN released_by,DROP CONSTRAINT tasks_max_attempts_check;
ALTER TABLE results DROP COLUMN pr_link;
ALTER TABLE tickets DROP COLUMN accepted_at;
ALTER TABLE chains DROP CONSTRAINT chains_check;
