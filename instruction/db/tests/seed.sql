set search_path=agentdb;
insert into tickets(ticket_key) values('ABC-1');
insert into sessions(brand,external_id,cwd,ticket_id) select case when g%2=0 then 'codex' else 'claude_code' end,'s'||g,'/x',1 from generate_series(1,30) g;
insert into agents(session_id,name,execution_since) select id,'main','2020-01-01' from sessions;
insert into tasks(ticket_id,role,title,instructions) select 1,'code','t'||g,'do' from generate_series(1,2000) g;
insert into chains(max_agents) values(4);
insert into tasks(role,title,instructions,chain_id) select 'auto','a'||g,'i',1 from generate_series(1,40) g;
insert into drafts(agent_id,action,destination,body) select id,'jira.comment','ABC-1','hello' from agents where short_no=1;
select approve_draft(1,fingerprint) from drafts where id=1;
