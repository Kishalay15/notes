use notey_core::vault::Draft;
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};

fn main() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let mut arg = || {
        args.next()
            .ok_or_else(|| io::Error::other("Missing argument"))
    };
    let root = arg()?;
    let command = arg()?;
    let mut d = Draft::open(Path::new(&root), "CLI")?;
    let rows = match command.as_str() {
        "list" => d.list()?,
        "search" => d.search(&arg()?)?,
        "trash" => d.trash()?,
        "move-to-trash" | "restore" => {
            d.set_trashed(&arg()?, command == "move-to-trash")?;
            return Ok(());
        }
        "delete-forever" => {
            d.delete_forever(&arg()?)?;
            return Ok(());
        }
        "empty-trash" => {
            println!("{}", d.empty_trash()?);
            return Ok(());
        }
        "new" | "edit" => {
            let id = if command == "edit" {
                Some(arg()?)
            } else {
                None
            };
            let title = arg()?;
            let text = arg()?;
            d.select(id.as_deref())?;
            d.save_note(&d.id().to_owned(), &title, &text)?;
            println!("{}", d.id());
            return Ok(());
        }
        "import" => {
            let path = arg()?;
            let report = d.import_path(&path, std::path::Path::new(&path))?;
            println!("{report:?}");
            if !report.errors.is_empty() {
                return Err(io::Error::other("Some records failed"));
            }
            return Ok(());
        }
        "export" | "zip" => {
            let data = if command == "zip" {
                d.export_zip()?
            } else {
                d.select(Some(&arg()?))?;
                d.body.into_bytes()
            };
            let mut out = fs::File::create_new(arg()?)?;
            out.write_all(&data)?;
            return out.sync_all();
        }
        "export-note" => {
            let (filename, body) = d.export_note_markdown(&arg()?)?;
            let mut out = fs::File::create_new(arg()?)?;
            out.write_all(body.as_bytes())?;
            out.sync_all()?;
            println!("{filename}");
            return Ok(());
        }
        _ => {
            return Err(io::Error::other(
                "Use list, search, new, edit, trash, move-to-trash, restore, delete-forever, empty-trash, import, export, export-note or zip",
            ));
        }
    };
    for row in rows {
        println!("{}\t{}\t{}", row.id, row.title, row.excerpt);
    }
    Ok(())
}
