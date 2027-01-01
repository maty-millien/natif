# Database

A SQLite database, in a file on the device. Use it for many rows, or to search and sort them. For a few values, [saved](values.md) is enough.

```rust
use natif::*;
use serde::Deserialize;

#[derive(Clone, PartialEq, Deserialize)]
struct Note {
    id: u64,
    text: String,
}

fn notes() -> Database {
    database(
        "notes",
        [
            "create table notes (id integer primary key, text text not null)",
            "alter table notes add column done integer not null default 0",
        ],
    )
}

async fn add(texts: [&str; 2]) -> Result<(), DatabaseError> {
    notes()
        .transaction(async |db| {
            for text in texts {
                let sql = "insert into notes (text) values (?)";
                db.run(sql, [text]).await?;
            }
            Ok(())
        })
        .await
}

#[page("/shopping-notes")]
fn shopping() -> impl View {
    let sql = "select id, text from notes where done = ? order by id limit 100";
    let open = notes().live::<Note>(sql, [false]);
    let fill = || {
        spawn(async {
            if let Err(error) = add(["Milk", "Bread"]).await {
                log_error(error);
            }
        })
    };
    screen("Notes").content((
        button("Add milk and bread", fill),
        open.list(|notes| notes, |note| note.id, |note| text(note.text)),
    ))
}
```

| Need | Code |
|---|---|
| Open a database | `database("notes", [version_1, version_2])`, anywhere in the app |
| Show rows that stay up to date | `db.live::<Note>(sql, params)`, with the settings of a [query](data.md) |
| Read once | `db.query::<Note>(sql, params).await` gives a `Vec<Note>` |
| Write | `db.run(sql, params).await` gives `rows`, the number of changed rows, and `last_id` |
| Do everything or nothing | `db.transaction(async \|db\| ...).await` |

## Values in the SQL

Write `?` in the SQL and give the value in `params`. Values are sent apart from the SQL, so a text typed by a user can never become SQL. Never build the SQL with `format!`.

- `params` is `()`, a list such as `["a", "b"]`, or up to 12 values of different types, such as `("a", 1, true)`.
- Rows are read by column name into a struct, in order into a tuple, or into one value such as `u64`. A list or a struct inside a row is read from JSON text.

## Change the tables

Add a text at the end of the list, and never change a text already published. Each one runs once, in order.

- If one fails, its changes are undone, the older ones stay, and every call gives the error.
- If a newer version of the app made the file, every call gives an error and the data stays.

## Live queries

A live query runs again when this app changes a table it reads. It reads all its rows again, and a very long list can freeze the page, so end it with a `limit`.

## Transactions

- Inside a transaction, only use the `db` it gives. If the code returns an error or the page closes, its changes are undone.
- The work is done away from the screen, one call at a time. Many changes are faster in one transaction.
- A `run` outside a transaction finishes even if its page closes.

## On each system

| System | Engine | Where the file is |
|---|---|---|
| **iPhone** | The one of the system | `Library/Application Support/natif`, in the app's folder |
| **Android** | Added to the app, about 750 KB per type of processor once compressed | `databases`, in the app's folder |
| **Web** | The official one, about 520 KB once compressed, loaded at the first use | The private files of the browser |

- On the web, it needs HTTPS or `localhost`, and does not work in some private windows. The browser can erase the data if the disk is full, or if the user clears the site.
- Several tabs use the same database in turn. A tab waits up to 5 seconds, then gives an error. A live query does not see the changes made in another tab.
- The file is not encrypted. Keep login tokens in [secret](values.md).
