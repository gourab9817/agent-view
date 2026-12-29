//! Checked PostgreSQL commands. The service never accepts a remote database URL.
use acb_core::Result;
use serde_json::Value;
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::time::Duration;

#[derive(Clone)]
pub struct Store(PgPool);
impl Store {
    pub fn local(port: u16, password: &str) -> Self {
        let options = PgConnectOptions::new_without_pgpass()
            .host("127.0.0.1")
            .port(port)
            .database("acb")
            .username("acb")
            .password(password)
            .ssl_mode(PgSslMode::Disable);
        Self(
            PgPoolOptions::new()
                .max_connections(16)
                .acquire_timeout(Duration::from_secs(2))
                .connect_lazy_with(options),
        )
    }
    pub async fn migrate(&self) -> Result<()> {
        sqlx::migrate!("../../db/migrations").run(&self.0).await?;
        Ok(())
    }
    pub async fn ready(&self) -> bool {
        sqlx::query!("SELECT 1 AS ok")
            .fetch_one(&self.0)
            .await
            .is_ok()
    }
    pub async fn record(&self, e: &Value) -> Result<Value> {
        Ok(
            sqlx::query_scalar!(r#"SELECT agentdb.ingest($1) AS "v!""#, e)
                .fetch_one(&self.0)
                .await?,
        )
    }
    pub async fn cards(&self) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar!(
            r#"SELECT to_jsonb(c) AS "v!" FROM agentdb.cards c ORDER BY since,no"#
        )
        .fetch_all(&self.0)
        .await?)
    }
    pub async fn events(&self, no: i64, before: i64) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar!(r#"SELECT jsonb_build_object('id',e.id,'at',e.occurred_at,'type',e.type,'detail',e.payload) AS "v!"
 FROM agentdb.events e JOIN agentdb.agents a ON a.id=e.agent_id WHERE a.short_no=$1 AND e.id<$2 ORDER BY e.id DESC LIMIT 100"#,no,before).fetch_all(&self.0).await?)
    }
    pub async fn versions(&self, no: i64) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar!(r#"SELECT to_jsonb(v)||jsonb_build_object('name','A'||a.short_no||'.v'||v.version_no) AS "v!"
 FROM agentdb.context_versions v JOIN agentdb.agents a ON a.id=v.agent_id WHERE a.short_no=$1 ORDER BY version_no DESC"#,no).fetch_all(&self.0).await?)
    }
    pub async fn snapshot(
        &self,
        no: i64,
        offset: i64,
        end: i64,
        lines: &Value,
        why: Option<&str>,
        complete: bool,
    ) -> Result<()> {
        sqlx::query!(
            "SELECT agentdb.save_lines($1,$2,$3,$4,$5,$6)",
            no,
            offset,
            end,
            lines,
            why,
            complete
        )
        .fetch_one(&self.0)
        .await?;
        Ok(())
    }
    pub async fn seen(&self, no: i64) -> Result<bool> {
        Ok(sqlx::query!(
            "UPDATE agentdb.agents SET seen_at=now() WHERE short_no=$1",
            no
        )
        .execute(&self.0)
        .await?
        .rows_affected()
            > 0)
    }
    pub async fn ticket(&self, sid: &str, key: &str) -> Result<bool> {
        Ok(sqlx::query!("UPDATE agentdb.sessions SET ticket_id=agentdb.ticket_for($2),ticket_manual=true WHERE id=$1::text::uuid",sid,key).execute(&self.0).await?.rows_affected()>0)
    }
    pub async fn delete(&self, sid: &str) -> Result<bool> {
        Ok(sqlx::query_scalar!(
            r#"SELECT agentdb.delete_session($1::text::uuid) AS "ok!""#,
            sid
        )
        .fetch_one(&self.0)
        .await?)
    }
    pub async fn answer(&self, id: i64, decision: &str, answer: &Value) -> Result<bool> {
        let mut tx = self.0.begin().await?;
        let row=sqlx::query!(r#"UPDATE agentdb.requests SET outcome=$2,answered_at=now(),answered_in='board',answer=$3
 WHERE id=$1 AND outcome IS NULL AND ((source='text' AND $2='dismissed') OR
 (source='signal' AND $2 IN ('allowed','denied') AND due_at>clock_timestamp())) RETURNING agent_id::text AS "agent!""#,id,decision,answer)
 .fetch_optional(&mut *tx).await?;
        let Some(row) = row else { return Ok(false) };
        sqlx::query!("UPDATE agentdb.agents SET execution=(CASE WHEN $2='dismissed' THEN 'finished' ELSE 'working' END)::agentdb.execution_state,execution_since=now() WHERE id=$1::text::uuid AND execution='waiting'",row.agent,decision).execute(&mut *tx).await?;
        sqlx::query!("INSERT INTO agentdb.events(event_key,agent_id,type,payload,occurred_at) VALUES(gen_random_uuid(),$1::text::uuid,'request.'||$2,$3,now())",row.agent,decision,answer).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(true)
    }
    pub async fn expire(&self, all: bool) -> Result<bool> {
        Ok(sqlx::query!("UPDATE agentdb.requests SET outcome='expired',answered_at=now(),answered_in='terminal' WHERE outcome IS NULL AND due_at IS NOT NULL AND ($1 OR due_at<=now())",all).execute(&self.0).await?.rows_affected()>0)
    }
    pub async fn notifications(&self, seconds: i32) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar!(r#"UPDATE agentdb.requests r SET notified_at=now() FROM agentdb.agents a JOIN agentdb.sessions s ON s.id=a.session_id
 WHERE r.agent_id=a.id AND r.outcome IS NULL AND r.notified_at IS NULL AND r.asked_at<=now()-make_interval(secs=>$1::int)
 RETURNING jsonb_build_object('agent',a.short_no,'cwd',s.cwd,'detail',r.detail) AS "v!""#,seconds).fetch_all(&self.0).await?)
    }
    pub async fn sessions(&self) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar!(r#"SELECT jsonb_build_object('id',id,'session',external_id,'brand',brand,'kind',kind,'pid',pid,'birth',(extract(epoch from pid_started_at)*1000000)::bigint,'tty',tty,'term',terminal_app,'cwd',cwd,'background',background_id) AS "v!" FROM agentdb.sessions WHERE ended_at IS NULL"#).fetch_all(&self.0).await?)
    }
    pub async fn gone(&self, id: &str, pid: i32) -> Result<bool> {
        let mut tx = self.0.begin().await?;
        let n=sqlx::query!("UPDATE agentdb.sessions SET ended_at=now(),end_reason='Process exited' WHERE id=$1::text::uuid AND pid=$2 AND ended_at IS NULL AND kind='terminal'",id,pid).execute(&mut *tx).await?.rows_affected();
        if n == 0 {
            return Ok(false);
        }
        sqlx::query!("UPDATE agentdb.agents SET execution='disconnected',execution_since=now(),stalled_reason='Process exited' WHERE session_id=$1::text::uuid AND execution NOT IN ('finished','failed','stopped')",id).execute(&mut *tx).await?;
        sqlx::query!("UPDATE agentdb.requests SET outcome='expired',answered_at=now() WHERE agent_id IN (SELECT id FROM agentdb.agents WHERE session_id=$1::text::uuid) AND outcome IS NULL",id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(true)
    }
    pub async fn sleep(&self, from: f64, to: f64) -> Result<()> {
        sqlx::query!(
            "SELECT agentdb.record_sleep(to_timestamp($1),to_timestamp($2))",
            from,
            to
        )
        .fetch_one(&self.0)
        .await?;
        Ok(())
    }

    pub async fn work(&self, caller: Option<i64>, op: &str, input: &Value) -> Result<Value> {
        Ok(sqlx::query_scalar!(
            r#"SELECT agentdb.work($1,$2,$3) AS "reply!""#,
            caller,
            op,
            input
        )
        .fetch_one(&self.0)
        .await?)
    }
    pub async fn work_page(&self, visible: &[i64], query: &Value) -> Result<Value> {
        Ok(sqlx::query_scalar!(
            r#"SELECT agentdb.work_page($1,$2) AS "page!""#,
            visible,
            query
        )
        .fetch_one(&self.0)
        .await?)
    }
    pub async fn hints(&self, visible: &[i64]) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar!(
            r#"SELECT h AS "hint!" FROM agentdb.work_hints($1) h"#,
            visible
        )
        .fetch_all(&self.0)
        .await?)
    }
    pub async fn roots(&self) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar!(r#"SELECT jsonb_build_object('no',a.short_no,'pid',s.pid,'birth',(extract(epoch FROM s.pid_started_at)*1000000)::bigint,'brand',s.brand,'cwd',s.cwd,'root',r.path,'branch',s.branch,'ticket',s.ticket_id) AS "row!"
        FROM agentdb.sessions s JOIN agentdb.agents a ON a.session_id=s.id LEFT JOIN agentdb.repositories r ON r.id=s.repository_id
        WHERE a.parent_agent_id IS NULL AND s.ended_at IS NULL"#).fetch_all(&self.0).await?)
    }
    pub async fn limits(&self) -> Result<i32> {
        Ok(
            sqlx::query_scalar!(r#"SELECT agentdb.work_limits() AS "n!""#)
                .fetch_one(&self.0)
                .await?,
        )
    }
}
