DROP FUNCTION agentdb.work(bigint,text,jsonb);
ALTER FUNCTION agentdb.run_work(bigint,text,jsonb) RENAME TO work;
