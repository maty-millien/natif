# Files

An app has its own folder of files. Paths are relative, such as `"notes/first.txt"`, and missing folders are created.

```rust
use natif::*;

fn save(is_saved: State<bool>) {
    spawn(async move {
        match write_text("notes/first.txt", "Hello").await {
            Ok(()) => is_saved.set(true),
            Err(error) => alert("Not saved", error.to_string()),
        }
    });
}
```

| Need | Code |
|---|---|
| Read | `read_text(path)`, or `read_file(path)` for `Bytes` |
| Write | `write_text(path, text)`, `write_file(path, bytes)` |
| Organize | `list_files(folder)`, `move_file(from, to)`, `delete_file(path)` |
| Choose a file of the device | `choose_file(&["application/pdf"], \|result\| ...)`, or `choose_files` for several. An empty list accepts every kind |
| Keep a chosen file or a photo | `keep_file(file, "photos/cat.jpg")` |
| Show, send or share a file of the app | `app_file(path)`, for example `image(app_file("photos/cat.jpg"))` |

- Except for `choose_file`, `choose_files` and `app_file`, these functions need `.await`, and their result can be a `FileError`.
- In `list_files`, the name of a folder ends with `/`. `list_files("")` lists the main folder.
- `delete_file` on a folder also deletes what it contains.
- A chosen file has a `name()`, a `kind()` and a `size()`, which can be unknown. Keep it in the app if you need it after the app closes.
