use rusqlite::{params, Connection, Result};

fn migrate(db: &Connection) -> Result<()> {
    if db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))? == 0 {
        db.execute_batch("BEGIN; CREATE TABLE tasks (id INTEGER PRIMARY KEY, body TEXT NOT NULL); PRAGMA user_version = 1; COMMIT;")?;
    }
    Ok(())
}

fn mock_flow(tool: &str) -> std::result::Result<&'static str, &'static str> {
    // The mock provider proposes the supplied tool; only this tool is allowed.
    match tool {
        "echo" => Ok("synthetic tool result"),
        _ => Err("denied"),
    }
}

fn main() -> Result<()> {
    let db = Connection::open_in_memory()?;
    migrate(&db)?;
    db.execute("INSERT INTO tasks (body) VALUES (?1)", params!["synthetic"])?;
    let body: String = db.query_row("SELECT body FROM tasks WHERE id = 1", [], |row| row.get(0))?;
    println!("{body}: {}", mock_flow("echo").unwrap());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_and_roundtrip() -> Result<()> {
        let db = Connection::open_in_memory()?;
        migrate(&db)?;
        migrate(&db)?;
        db.execute("INSERT INTO tasks (body) VALUES (?1)", params!["synthetic"])?;
        let body: String = db.query_row("SELECT body FROM tasks WHERE id = 1", [], |row| row.get(0))?;
        assert_eq!(body, "synthetic");
        assert_eq!(db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?, 1);
        Ok(())
    }

    #[test]
    fn mock_provider_tool_flow() {
        assert_eq!(mock_flow("echo"), Ok("synthetic tool result"));
        assert_eq!(mock_flow("unknown"), Err("denied"));
    }
}
