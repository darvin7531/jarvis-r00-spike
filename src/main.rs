use rusqlite::{params, Connection, Result};

fn migrate(db: &Connection) -> Result<()> {
    if db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))? == 0 {
        db.execute_batch("BEGIN; CREATE TABLE tasks (id INTEGER PRIMARY KEY, body TEXT NOT NULL); PRAGMA user_version = 1; COMMIT;")?;
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
struct Proposal {
    tool: String,
    input: String,
}

struct MockProvider;

impl MockProvider {
    fn propose(&self, tool: &str, input: &str) -> Proposal {
        Proposal { tool: tool.into(), input: input.into() }
    }
}

fn allowed(proposal: &Proposal) -> bool {
    proposal.tool == "echo"
}

#[derive(Default)]
struct MockExecutor {
    calls: Vec<Proposal>,
}

impl MockExecutor {
    fn execute(&mut self, proposal: Proposal) -> String {
        let result = proposal.input.clone();
        self.calls.push(proposal);
        result
    }
}

fn mock_flow(provider: &MockProvider, executor: &mut MockExecutor, tool: &str, input: &str) -> std::result::Result<String, &'static str> {
    let proposal = provider.propose(tool, input);
    if !allowed(&proposal) {
        return Err("denied");
    }
    Ok(executor.execute(proposal))
}

fn main() -> Result<()> {
    let result = mock_flow(&MockProvider, &mut MockExecutor::default(), "echo", "synthetic tool result").unwrap();
    println!("{result}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn file_migration_persistence_rollback_and_fts5() -> Result<()> {
        let path = std::env::temp_dir().join(format!("r00-{}-{}.sqlite", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        {
            let mut db = Connection::open(&path)?;
            migrate(&db)?;
            migrate(&db)?;
            assert_eq!(db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?, 1);
            db.execute("INSERT INTO tasks (body) VALUES (?1)", params!["synthetic persisted"])?;
            {
                let tx = db.transaction()?;
                tx.execute("INSERT INTO tasks (body) VALUES (?1)", params!["rolled back"])?;
                tx.rollback()?;
            }
            db.execute_batch("CREATE VIRTUAL TABLE search USING fts5(body); INSERT INTO search (body) VALUES ('synthetic searchable');")?;
            let matches: i64 = db.query_row("SELECT count(*) FROM search WHERE search MATCH 'searchable'", [], |row| row.get(0))?;
            assert_eq!(matches, 1, "FTS5 must be available and searchable");
            db.close().map_err(|(_, e)| e)?;
        }
        {
            let db = Connection::open(&path)?;
            migrate(&db)?;
            let bodies: Vec<String> = db.prepare("SELECT body FROM tasks ORDER BY id")?
                .query_map([], |row| row.get(0))?.collect::<Result<_>>()?;
            assert_eq!(bodies, vec!["synthetic persisted"]);
            let matches: i64 = db.query_row("SELECT count(*) FROM search WHERE search MATCH 'searchable'", [], |row| row.get(0))?;
            assert_eq!(matches, 1);
            db.close().map_err(|(_, e)| e)?;
        }
        std::fs::remove_file(path).unwrap();
        Ok(())
    }

    #[test]
    fn mock_provider_policy_executor_flow() {
        let provider = MockProvider;
        let mut executor = MockExecutor::default();
        assert_eq!(provider.propose("echo", "hello"), Proposal { tool: "echo".into(), input: "hello".into() });
        assert_eq!(mock_flow(&provider, &mut executor, "echo", "hello"), Ok("hello".into()));
        assert_eq!(executor.calls, vec![Proposal { tool: "echo".into(), input: "hello".into() }]);
        assert_eq!(mock_flow(&provider, &mut executor, "delete", "not allowed"), Err("denied"));
        assert_eq!(executor.calls, vec![Proposal { tool: "echo".into(), input: "hello".into() }], "denied proposal must never reach executor");
    }
}
