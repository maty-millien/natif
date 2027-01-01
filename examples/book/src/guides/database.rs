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
