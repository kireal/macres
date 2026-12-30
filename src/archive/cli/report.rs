//! A week can have 10,080 minute buckets per host. Format one row at a time
//! into the final response, retaining just the numeric Swarm totals. Nothing
//! reaches stdout until every query has succeeded in the same read transaction.
use super::{HOSTS, Options, host_entry, output, rows, summary, values};
use rusqlite::{Connection, Result};
use serde_json::json;
use std::fmt::Write;

pub(super) fn render(
    db: &Connection,
    opt: &Options,
    now: i64,
    writer: bool,
) -> Result<(i32, String)> {
    let end = opt.until.unwrap_or(now);
    let start = end - opt.since;
    let window = json!({"start_ms":start,"end_ms":end,"seconds":opt.since/1000});
    let mut totals = summary::History::report(opt.json);
    let mut text = String::new();
    let mut empty = true;
    if opt.json {
        // Only write the fixed structure here. serde_json escapes all row data.
        write!(
            text,
            r#"{{"as_of_ms":{now},"bucket_seconds":{},"command":"report","hosts":["#,
            opt.width / 1000
        )
        .unwrap();
    }
    let mut load = db.prepare(include_str!("../load.sql"))?;
    let mut guests = db.prepare("SELECT 1 FROM sessions WHERE host=?1 AND nested LIMIT 1")?;
    for current in rows(db, HOSTS, [])? {
        let id = current["id"].as_i64().unwrap_or_default();
        let name = current["name"].as_str().unwrap_or_default();
        if opt
            .host
            .as_ref()
            .is_some_and(|f| !super::super::matches_host(f, id, name))
        {
            continue;
        }
        let mut buckets = values(&mut load, (id, start, end, opt.width, true))?.peekable();
        if buckets.peek().is_none() {
            continue;
        }
        let host = host_entry(&current, id, name, current["nested"] == 1, opt.private);
        if opt.json {
            if !empty {
                text.push(',');
            }
            text.push_str(r#"{"buckets":["#);
        } else {
            output::host_heading(&mut text, &host);
        }
        empty = false;
        // A machine can change roles between sessions in the same bucket.
        // Only those hosts need a second scan excluding guest measurements.
        let has_guests = guests.exists([id])?;
        let mut rescan_physical = false;
        for (i, row) in buckets.enumerate() {
            let mut row = row?;
            if has_guests {
                rescan_physical |= row["all_nested"] == 0;
            } else {
                totals.add_bucket(&row, i == 0);
            }
            if opt.json {
                let fields = row.as_object_mut().unwrap();
                fields.remove("all_nested");
                fields.remove("any_nested");
                if i != 0 {
                    text.push(',');
                }
                write!(text, "{row}").unwrap();
            } else {
                output::load_line(&mut text, &row);
            }
        }
        if opt.json {
            text.push(']');
            for (key, value) in host.as_object().unwrap() {
                write!(text, ",{}:{value}", json!(key)).unwrap();
            }
            text.push('}');
        }
        if rescan_physical {
            let standalone = values(&mut load, (id, start, end, opt.width, false))?;
            for (i, row) in standalone.enumerate() {
                totals.add_bucket(&row?, i == 0);
            }
        }
    }
    let swarm = totals.total();
    if opt.json {
        write!(
            text,
            r#"],"schema_version":1,"swarm":{swarm},"swarm_buckets":["#
        )
        .unwrap();
        for (i, row) in totals.buckets().enumerate() {
            if i != 0 {
                text.push(',');
            }
            write!(text, "{row}").unwrap();
        }
        write!(text, r#"],"window":{window},"writer_active":{writer}}}"#).unwrap();
    } else if empty {
        text = "No recorded observations match this query.".to_owned();
    } else {
        let header = json!({"command":"report", "as_of_ms":now,"window":window,"swarm":swarm});
        text.insert_str(0, &output::human(&header));
    }
    Ok((if empty { 2 } else { 0 }, text))
}
