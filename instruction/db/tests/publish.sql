insert into agentdb.publications(draft_id,agent_id) select 1,(select id from agentdb.agents where short_no=1) on conflict do nothing;
