\set n :client_id + 1
select agentdb.record_event(gen_random_uuid(),(select id from agentdb.agents where short_no=:n),'tool',(array['working','waiting'])[1+(random()*1)::int]::agentdb.execution_state,'{"cmd":"npm test"}',clock_timestamp());
