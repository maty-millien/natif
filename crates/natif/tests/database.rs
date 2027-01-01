use natif::test::App;
use natif::*;
use serde::{Deserialize, Serialize};

const FIRST: &str = "
    create table folders (id integer primary key, name text not null);
    create table notes (
        id integer primary key,
        text text not null,
        done integer not null default 0,
        folder integer references folders (id) on delete cascade
    );
    create view open_notes as select * from notes where not done;
    insert into folders (name) values ('Home');
";
const SECOND: &str = "alter table notes add column stars real; update notes set stars = 1.5";

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Note {
    id: u64,
    text: String,
    done: bool,
}

fn base() -> Database {
    database("notes", [FIRST])
}

fn add(text: &'static str) -> impl Fn() {
    move || {
        spawn(async move {
            let sql = "insert into notes (text, folder) values (?, ?)";
            base().run(sql, (text, 1)).await.unwrap();
        })
    }
}

fn notes() -> impl View {
    let log = state(String::new());
    let all = base().live::<Note>("select id, text, done from open_notes order by id", ());
    let folders = base().live::<String>("select name from folders", ());
    let count = base().live::<u64>("select count(*) from notes where text like ?", ["a%"]);
    let add_two = move |fails: bool| {
        move || {
            spawn(async move {
                let result = base()
                    .transaction(async |base| {
                        let sql = "insert into notes (text) values (?)";
                        let first = base.run(sql, ["a3"]).await?;
                        let known = "select text from notes where id = ?";
                        let known = base.query::<String>(known, [first.last_id]).await?;
                        assert_eq!((first.rows, known), (1, vec!["a3".to_string()]));
                        base.run(if fails { "insert into nowhere" } else { sql }, ["a4"])
                            .await
                    })
                    .await;
                log.set(result.map_or_else(|error| error.to_string(), |_| "sent".into()));
            })
        }
    };
    screen("Notes").content((
        button("Add a1", add("a1")),
        button("Add quote", add("x'); drop table notes; --")),
        button("Two", add_two(false)),
        button("Two with an error", add_two(true)),
        button("Empty the folder", || {
            spawn(async {
                base().run("delete from folders", ()).await.unwrap();
            })
        }),
        text(move || log.get()),
        text(move || match count.state() {
            Ready(count) => format!("{count:?} with a"),
            other => format!("{other:?}"),
        }),
        folders.show(|names| text(format!("folders {names:?}"))),
        all.list(|notes| notes, |note| note.id, |note| text(note.text)),
    ))
}

#[test]
fn a_live_query_follows_its_tables() {
    let app = App::launch(notes);
    app.expect("[0] with a");
    app.expect("folders [\"Home\"]");
    app.expect("Nothing here yet");
    app.tap("Add a1");
    app.expect("a1");
    app.expect("[1] with a");
    app.tap("Add quote");
    app.expect("x'); drop table notes; --");

    app.tap("Two with an error");
    app.expect("incomplete input, in: insert into nowhere");
    app.expect("[1] with a");
    app.tap("Two");
    app.expect("sent");
    app.expect("a4");
    app.expect("[3] with a");

    app.tap("Empty the folder");
    app.expect("folders []");
    app.expect_none("a1");
    app.expect("[2] with a");
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Color {
    Red,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Everything {
    whole: i64,
    real: f64,
    even: f64,
    text: String,
    missing: Option<String>,
    yes: bool,
    bytes: Bytes,
    color: Color,
    list: Vec<u8>,
}

async fn work() -> Result<String, DatabaseError> {
    let base = base();
    let sql = "select ? as whole, ? as real, ? as even, ? as text, ? as missing, ? as yes, ? as bytes, ? as color, ? as list";
    let params = (
        i64::MAX,
        0.1,
        2.0,
        "é '",
        None::<String>,
        true,
        Bytes(vec![0, 255]),
        "Red",
        "[1, 2]",
    );
    let all: Vec<Everything> = base.query(sql, params).await?;
    let expected = Everything {
        whole: i64::MAX,
        real: 0.1,
        even: 2.0,
        text: "é '".into(),
        missing: None,
        yes: true,
        bytes: Bytes(vec![0, 255]),
        color: Color::Red,
        list: vec![1, 2],
    };
    assert_eq!(all, [expected]);
    let pairs: Vec<(u8, String)> = base.query("select 1, 'a'", ()).await?;
    assert_eq!(pairs, [(1, "a".to_string())]);

    let mut errors = vec![];
    for sql in [
        "select nope from notes",
        "select ?",
        "select 1; select 2",
        "begin",
        " ",
    ] {
        errors.push(base.query::<u8>(sql, ()).await.unwrap_err().to_string());
    }
    errors.push(
        base.query::<Note>("select 1 as id", ())
            .await
            .unwrap_err()
            .to_string(),
    );
    errors.push(
        base.run("insert into notes (folder) values (9)", ())
            .await
            .unwrap_err()
            .to_string(),
    );
    let nested = base
        .transaction(async |_| base.run("delete from notes", ()).await)
        .await;
    errors.push(nested.unwrap_err().to_string());
    Ok(errors.join("\n"))
}

#[test]
fn values_keep_their_type_and_errors_are_readable() {
    let app = App::launch(|| {
        let result = state(String::new());
        spawn(async move { result.set(work().await.unwrap()) });
        text(result)
    });
    app.wait(0);
    let errors = app.texts().join("\n");
    let errors: Vec<&str> = errors.lines().collect();
    let expected = [
        "no such column: nope, in: select nope from notes",
        "the SQL needs 1 values, but 0 were given, in: select ?",
        "write one SQL statement at a time",
        "BEGIN, COMMIT, ROLLBACK and ATTACH are not allowed: use transaction",
        "the SQL is empty",
        "a row could not be read: missing field `text`. Its columns are id",
        "NOT NULL constraint failed: notes.text, in: insert into notes (folder) values (9)",
        "inside a transaction, use the run and query of the transaction",
    ];
    assert_eq!(errors, expected);
}

fn versions<const COUNT: usize>(migrations: [&'static str; COUNT]) -> impl View {
    let base = database("notes", migrations);
    let result = state(String::new());
    spawn(async move {
        let _ = base
            .run("insert into notes (text) values ('kept')", ())
            .await;
        let rows = base
            .query::<(String, Option<f64>)>("select text, null from notes", ())
            .await;
        result.set(format!("{rows:?}"));
    });
    let stars = base.live::<Option<f64>>("select stars from notes", ());
    screen("Versions").content((
        text(result),
        stars.show(|stars| text(format!("stars {stars:?}"))),
    ))
}

#[test]
fn a_new_version_keeps_the_data_and_a_wrong_one_changes_nothing() {
    let app = App::launch(|| versions([FIRST]));
    app.expect("Ok([(\"kept\", None)])");
    app.expect("no such column: stars, in: select stars from notes");

    let app = app.update(|| {
        versions([
            FIRST,
            SECOND,
            "delete from notes; alter table nope rename to x",
        ])
    });
    app.expect(
        "migration 3 of notes failed: no such table: nope, in: delete from notes; alter table nope rename to x",
    );

    let app = app.update(|| versions([FIRST, SECOND]));
    app.expect("Ok([(\"kept\", None), (\"kept\", None)])");
    app.expect("stars [Some(1.5), None]");

    let app = app.update(|| versions([FIRST]));
    app.expect("notes is at version 2, but this app only knows 1. A newer app made it");
}

#[page("/edit")]
fn edit() -> impl View {
    spawn(async {
        let _ = base()
            .transaction(async |base| {
                base.run("insert into notes (text) values ('lost')", ())
                    .await?;
                sleep(1000).await;
                Ok::<_, DatabaseError>(())
            })
            .await;
    });
    button("Save and leave", || {
        add("saved")();
        back();
    })
}

#[test]
fn a_closed_page_ends_its_transaction_and_keeps_its_changes() {
    let app = App::launch(|| {
        let all = base().live::<String>("select text from notes", ());
        screen("All").content((
            all.show(|texts| text(format!("{texts:?}"))),
            button("Edit", || go(edit())),
        ))
    });
    app.tap("Edit");
    app.wait(10);
    app.tap("Save and leave");
    app.expect("[\"saved\"]");
}

#[cfg(feature = "live")]
#[test]
fn new_code_keeps_the_data_and_runs_the_queries_again() {
    let app = App::launch(notes);
    app.tap("Add a1");
    app.expect("a1");
    natif_core::restart(|| {
        let base = database("notes", [FIRST, SECOND]);
        let all = base.live::<(String, f64)>("select text, stars from notes", ());
        screen("Notes").content(all.show(|notes| text(format!("{notes:?}"))))
    });
    app.expect("[(\"a1\", 1.5)]");
}
