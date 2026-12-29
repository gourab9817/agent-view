-- Every line must end in "t". Run after the four pgbench files.
set search_path=agentdb;
select '10,500 events stored by 30 agents', count(*)=10500 and count(distinct agent_id)=30 from events;
select '2,000 tasks claimed once', count(*)=2000 and max(attempts)=1 from tasks where role='code' and state='claimed';
select 'never more than 4 on the chain', count(*)=4 from tasks where chain_id=1 and state='claimed';
select 'one publication', count(*)=1 from publications;
do $$ begin insert into publications(draft_id,agent_id) select 1,id from agents limit 1; raise exception 'NOT REFUSED'; exception when unique_violation then null; end $$;
do $$ begin update drafts set body='x' where id=1; raise exception 'NOT REFUSED'; exception when raise_exception then if sqlerrm='NOT REFUSED' then raise; end if; end $$;
insert into repositories(path,name) values('/r','r'); insert into acceptance_criteria(ticket_id,position,body) values(1,1,'c');
select record_code_version(1,'main','v1') >= 0;
insert into results(agent_id,criterion_id,verdict,repository_id,branch,code_version,summary) select id,1,'pass',1,'main','v1','ok' from agents where short_no=2;
select 'pass on current code counts', met from criteria_status;
select 'new code outdates it', record_code_version(1,'main','v2')=1;
select 'old pass no longer counts', not met from criteria_status;
insert into tasks(role,title,instructions) values('ring','a','i'),('ring','b','i');
insert into task_dependencies select min(id),max(id) from tasks where role='ring';
do $$ begin insert into task_dependencies select max(id),min(id) from tasks where role='ring'; raise exception 'NOT REFUSED'; exception when raise_exception then if sqlerrm='NOT REFUSED' then raise; end if; end $$;
insert into drafts(agent_id,action,destination,body) select id,'slack.message','#x','hi' from agents where short_no=6; update agents set execution='disconnected' where short_no=6;
select 'a closed session keeps its draft', board_column='waiting_for_checkout' from board where short_no=6;
insert into transcript_entries select (select id from agents where short_no=4),g,'assistant','{}','x',now() from generate_series(1,5) g;
select 'context version', save_context_version((select id from agents where short_no=4),'before_compaction') = 'A4.v1';
select 'stop everything', stop_chains() = 1;
select 'nothing claimable after stop', count(*)=0 from claim_task((select id from agents where short_no=9),'auto');
insert into tasks(role,title,instructions) values('slow','s','i');
select 'slow task claimed', count(*)=1 from claim_task((select id from agents where short_no=7),'slow');
update tasks set lease_until=now()+interval '1 minute' where role='slow';
select record_event(gen_random_uuid(),(select id from agents where short_no=7),'tool','working','{}',clock_timestamp());
select 'activity renews the hold', lease_until > now()+interval '29 minutes' from tasks where role='slow';
update tasks set lease_until=now()-interval '1 second' where role='slow';
select 'a silent agent loses it', count(*)=1 from claim_task((select id from agents where short_no=8),'slow');
select 'and cannot close it later', finish_task((select id from tasks where role='slow'),(select id from agents where short_no=7),true) is null;
-- Sleep: a task held by a sleeping agent stays with it.
insert into chains(max_agents,max_minutes,started_at) values(4,120,now()-interval '9 hours');
insert into tasks(role,title,instructions) values('nap','n','i');
insert into tasks(role,title,instructions,chain_id) select 'nap2','n','i',max(id) from chains;
select 'nap task claimed', count(*)=1 from claim_task((select id from agents where short_no=10),'nap');
update tasks set lease_until=now()-interval '7 hours 45 minutes' where role='nap';   -- 8 hours asleep, 15 minutes left
select 'before the fix it would be taken', lease_until < now() from tasks where role='nap';
select 'run looks out of time', count(*)=0 from claim_task((select id from agents where short_no=11),'nap2');
select 'sleep moves the hold', record_sleep(now()-interval '8 hours', now()) >= 1;
select 'the same sleep counts once', record_sleep((select started_at from sleeps),now()) = 0;
select 'nobody can take it after waking', count(*)=0 from claim_task((select id from agents where short_no=12),'nap');
select 'run time excludes sleep', count(*)=1 from claim_task((select id from agents where short_no=11),'nap2');
-- Tasks say what they need and what they must leave.
insert into tasks(role,title,instructions,produces) values('build','b','i','{summary,tests}');
insert into tasks(role,title,instructions,needs) values('check','c','i','{tests}');
insert into task_dependencies select (select id from tasks where role='check'),(select id from tasks where role='build');
select 'build claimed', count(*)=1 from claim_task((select id from agents where short_no=13),'build');
insert into results(agent_id,task_id,summary) select (select id from agents where short_no=13),id,'built' from tasks where role='build';
do $$ begin perform finish_task((select id from tasks where role='build'),(select id from agents where short_no=13),true); raise exception 'NOT REFUSED'; exception when raise_exception then if sqlerrm not like '%must still produce: tests' then raise; end if; end $$;
update tasks set state='done' where role='build';   -- force it, to test the next line alone
select 'a task without what it needs is not handed out', count(*)=0 from claim_task((select id from agents where short_no=14),'check');
select 'and says what is missing', missing_needs='{tests}' from task_status where task_id=(select id from tasks where role='check');
update tasks set state='claimed' where role='build';
insert into results(agent_id,task_id,summary,tests) select (select id from agents where short_no=13),id,'tested','[{"name":"t","ok":true}]' from tasks where role='build';
select 'complete work can be closed', finish_task((select id from tasks where role='build'),(select id from agents where short_no=13),true)='done';
select 'then the next task is free', count(*)=1 from claim_task((select id from agents where short_no=14),'check');
-- An agent that stops says why.
do $$ begin perform park_task((select id from tasks where role='check'),(select id from agents where short_no=14),'no access','','tried twice'); raise exception 'NOT REFUSED'; exception when check_violation then null; end $$;
select 'parked with a reason', park_task((select id from tasks where role='check'),(select id from agents where short_no=14),'no access','a test login','two accounts');
select 'its card asks for you', board_column='waiting_for_response' from board where short_no=14;
select 'no agent takes a parked task', count(*)=0 from claim_task((select id from agents where short_no=15),'check');
select 'you resume it', resume_task((select id from tasks where role='check'));
select 'and it can be taken', count(*)=1 from claim_task((select id from agents where short_no=15),'check');
-- Commits and pushes wait, and the code is part of the approval.
select 'commit, push and merge wait', count(*)=3 from rules where action in ('git.commit','git.push','github.pr_merge') and decision='ask';
do $$ begin insert into drafts(agent_id,action,destination,body) select id,'git.commit','/r main','git commit -m x' from agents where short_no=20; raise exception 'NOT REFUSED'; exception when check_violation then null; end $$;
insert into drafts(agent_id,action,destination,body,code_version) select id,'git.commit','/r main','git commit -m x','abc+1' from agents where short_no=20;
select 'commit approved', approve_draft(id,fingerprint) from drafts where action='git.commit';
update drafts set code_version='abc+2' where action='git.commit';
select 'one edited file cancels it', state='held' and approved_print is null from drafts where action='git.commit';
-- Finished, not seen yet.
update agents set execution='finished',execution_since=now()-interval '1 minute' where short_no=30;
select 'finished and not seen', not_seen from board where short_no=30;
update agents set seen_at=now() where short_no=30;
select 'opening it clears that', not not_seen from board where short_no=30;
insert into requests(agent_id,kind,source,detail) select id,'question','text','{"text":"Paused for your review."}' from agents where short_no=29;
select 'a question in plain text shows', board_column='waiting_for_response' from board where short_no=29;
do $$ begin insert into sessions(brand,external_id,cwd,background_id) values('claude_code','bg1','/x','9f2'); raise exception 'NOT REFUSED'; exception when check_violation then null; end $$;
