SET LOCAL search_path=agentdb,public;
DROP FUNCTION work_page(bigint[],jsonb);
DROP VIEW activity,collisions;
DROP TRIGGER observe_work ON events;
DROP FUNCTION observe_work();
