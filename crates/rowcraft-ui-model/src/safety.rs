//! Decides which statements the console asks about before running them. It guards against
//! mistakes, not against a determined user: a read-only data source or database user does that.
//!
//! Works on tokens rather than a parsed statement, so vendor syntax the parser does not know is
//! still recognised by its first word.

use sqlparser::{
    dialect::{GenericDialect, dialect_from_str},
    tokenizer::{Token, Tokenizer},
};

/// Starts the error for a statement that was not run because it needs confirming first. The
/// frontend shows the rest of the message and reruns the statement once the user agrees.
pub const CONFIRMATION_REQUIRED: &str = "Confirmation required: ";

/// Statements that only read data or change nothing but the session.
const HARMLESS: [&str; 18] = [
    "select",
    "show",
    "describe",
    "desc",
    "explain",
    "values",
    "table",
    "use",
    "set",
    "begin",
    "start",
    "commit",
    "rollback",
    "savepoint",
    "release",
    "end",
    "pragma",
    "help",
];

/// Why `sql` should be confirmed before it runs, or `None` to just run it. `production` is the
/// name of the data source when it is a production database, where every change is confirmed.
pub fn confirmation(sql: &str, dialect: &str, production: Option<&str>) -> Option<String> {
    // Not SQL: these consoles have their own languages.
    if ["mongo", "redis", "neo4j", "graphql"].contains(&dialect) {
        return None;
    }
    let name = match dialect {
        "pg" => "postgresql",
        "mariadb" => "mysql",
        other => other,
    };
    let rules = dialect_from_str(name).unwrap_or_else(|| Box::new(GenericDialect {}));
    let Ok(tokens) = Tokenizer::new(rules.as_ref(), sql).tokenize() else {
        return production.map(|source| {
            format!("This statement could not be checked, and {source} is a production database.")
        });
    };
    let mut reasons: Vec<String> = Vec::new();
    let mut add = |reason: String| {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    };
    for statement in tokens.split(|token| matches!(token, Token::SemiColon)) {
        let words = words(statement);
        let Some((verb, depth, rest)) = verb(&words) else { continue };
        let has = |word: &str| rest.iter().any(|(w, d)| w == word && *d == depth);
        match verb {
            "delete" if !has("where") => {
                add("DELETE without WHERE removes every row of the table.".into());
            }
            "update" if !has("where") => {
                add("UPDATE without WHERE changes every row of the table.".into());
            }
            "drop" => add("DROP permanently removes the object and its data.".into()),
            "truncate" => add("TRUNCATE removes every row and cannot be rolled back.".into()),
            "alter" if has("drop") => {
                add("ALTER … DROP permanently removes part of the object.".into());
            }
            _ => {}
        }
        let server_setting = verb == "set" && (has("global") || has("persist"));
        if let Some(source) = production.filter(|_| server_setting || !HARMLESS.contains(&verb)) {
            let verb = verb.to_uppercase();
            add(format!("{verb} runs a change on {source}, a production database."));
        }
    }
    (!reasons.is_empty()).then(|| reasons.join("\n"))
}

/// A word and how many parentheses enclose it.
type Word = (String, usize);

/// Unquoted words in lower case.
fn words(tokens: &[Token]) -> Vec<Word> {
    let mut depth = 0usize;
    let mut words = Vec::new();
    for token in tokens {
        match token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            Token::Word(word) if word.quote_style.is_none() => {
                words.push((word.value.to_lowercase(), depth));
            }
            _ => {}
        }
    }
    words
}

/// The word that says what the statement does, its depth, and the words after it. Looks past
/// `EXPLAIN ANALYZE`, which runs the statement, and past the queries of a `WITH` clause.
fn verb(words: &[Word]) -> Option<(&str, usize, &[Word])> {
    const CHANGES: [&str; 5] = ["insert", "update", "delete", "merge", "replace"];
    let (first, depth) = words.first()?;
    let rest = &words[1..];
    match first.as_str() {
        "explain" | "describe" | "desc" if rest.first().is_some_and(|(w, _)| w == "analyze") => {
            verb(&rest[1..])
        }
        "with" => {
            // The main statement, or on PostgreSQL a change inside the clause itself:
            // `WITH gone AS (DELETE …)`.
            let main = rest
                .iter()
                .position(|(w, d)| d == depth && (w == "select" || CHANGES.contains(&w.as_str())));
            let nested = rest.windows(2).position(|pair| {
                pair[1].1 > pair[0].1
                    && ["as", "materialized"].contains(&pair[0].0.as_str())
                    && CHANGES.contains(&pair[1].0.as_str())
            });
            let at = match (nested, main) {
                (Some(nested), _) => nested + 1,
                (None, Some(main)) => main,
                (None, None) => return Some(("select", *depth, rest)),
            };
            Some((rest[at].0.as_str(), rest[at].1, &rest[at + 1..]))
        }
        other => Some((other, *depth, rest)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyday_statements_run_without_asking() {
        for sql in [
            "select * from people",
            "update people set name = 'x' where id = 1",
            "delete from people where id = 1",
            "insert into people values (1)",
            "select 'drop table people' as note -- delete from people",
            "select `delete` from people for update",
            "explain delete from people",
            "create table t (id int)",
            "",
        ] {
            assert_eq!(confirmation(sql, "mysql", None), None, "{sql}");
        }
    }

    #[test]
    fn statements_that_lose_whole_tables_are_confirmed_everywhere() {
        for (sql, word) in [
            ("DELETE FROM people", "DELETE"),
            ("update people set name = (select n from t where t.id = 1)", "UPDATE"),
            ("select 1; drop table people", "DROP"),
            ("/* tidy */ truncate people", "TRUNCATE"),
            ("alter table people drop column name", "ALTER"),
            ("explain analyze delete from people", "DELETE"),
            ("with old as (select 1) delete from people", "DELETE"),
            ("with gone as (delete from people returning *) select * from gone", "DELETE"),
        ] {
            let reason = confirmation(sql, "pg", None).unwrap_or_default();
            assert!(reason.contains(word), "{sql}: {reason}");
        }
    }

    #[test]
    fn production_confirms_every_change_but_no_reads() {
        let ask = |sql| confirmation(sql, "mysql", Some("Shop Prod"));
        for sql in [
            "update people set name = 'x' where id = 1",
            "insert into people values (1)",
            "create index i on people (name)",
            "call cleanup()",
            "set global max_connections = 1",
            "with a as (select 1) update people set x = 1 where id = 1",
        ] {
            assert!(ask(sql).is_some_and(|r| r.contains("Shop Prod")), "{sql}");
        }
        for sql in [
            "select * from people",
            "(select 1) union (select 2)",
            "with a as (select 1) select replace(x, 'a', 'b') from a",
            "show tables",
            "set names utf8mb4",
            "explain select 1",
        ] {
            assert_eq!(ask(sql), None, "{sql}");
        }
        assert!(ask("select 'oops").is_some(), "unreadable text is not waved through");
    }

    #[test]
    fn other_query_languages_are_left_alone() {
        assert_eq!(confirmation("db.people.drop()", "mongo", Some("prod")), None);
        assert_eq!(confirmation("DEL key", "redis", Some("prod")), None);
    }
}
