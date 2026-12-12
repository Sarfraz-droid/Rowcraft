import type { Catalog } from "../api";
import { databaseProfile } from "../database-profile";
export function QueryHelp({ dialect, catalog, schema, onInsert }: {dialect: string; catalog: Catalog | null; schema: string; onInsert(query: string): void}) {
  const profile = databaseProfile(dialect);
  const object = catalog?.schemas.find(item => item.name === schema)?.tables[0]?.name;
  const examples = [profile.starter.trim()];
  if (object && dialect === "mongo") examples.push(`db.getCollection(${JSON.stringify(object)}).find({}).limit(10)`, `db.getCollection(${JSON.stringify(object)}).countDocuments({})`);
  if (dialect === "redis") examples.push("INFO keyspace", "DBSIZE");
  if (dialect === "neo4j") examples.push("MATCH (a)-[r]->(b) RETURN a, r, b LIMIT 25;");
  const help = dialect === "redis" ? "Run native Redis commands. SCAN returns a cursor. Repeat with that cursor until it returns 0. COUNT is a hint."
    : dialect === "mongo" ? "Use MongoDB shell commands and pipelines. This console does not run arbitrary JavaScript. Choose the database in the toolbar."
    : dialect === "graphql" ? "Use a GraphQL document or a JSON request with query, variables, and operationName. Write any required arguments explicitly."
    : `Write ${profile.language} queries. Select a statement to run it on its own.`;

  return <details className="console-query-help" onKeyDown={event => {
    if (event.key !== "Escape" || !event.currentTarget.open) return;
    event.currentTarget.open = false;
    event.currentTarget.querySelector("summary")?.focus();
  }}>
    <summary title={`${profile.language} examples and help`}>Examples</summary>
    <div className="query-examples">
      <p>{help}</p>
      {examples.map(query => <div key={query}>
        <pre>{query}</pre>
        <button type="button" className="btn ghost" onClick={event => {
          event.currentTarget.closest("details")?.removeAttribute("open");
          onInsert(query);
        }}>Insert example</button>
      </div>)}
    </div>
  </details>;
}
