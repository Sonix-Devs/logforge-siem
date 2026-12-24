# Troubleshooting

Exit codes help narrow things down: 2 is bad input, 3 is something not found, 4 is a broken audit chain, 5 is storage or file trouble, and 6 is a line or file that could not be parsed.

## The build fails

If it complains about `pkg-config`, X11, XKB or Wayland on Linux, install the headers listed in [INSTALLATION.md](INSTALLATION.md). On a server you can skip the desktop window:

```bash
cargo build --release --package logforge-cli --no-default-features --bin logforge
```

A missing `cc` or `link.exe` means you need a C compiler, because SQLite is built from source.

## The `logforge` command is not found

`cargo install` puts it in `~/.cargo/bin`. Add that folder to your `PATH`.

## The window will not open

Over SSH or on a server there is no display. Use `logforge tui` instead. The terminal UI needs a real terminal, so in scripts use `logforge tui --frames 3` or ordinary commands. A build without the desktop feature also refuses a bare `logforge`.

## macOS blocks the download

The app is not signed. Check the checksum, then run `xattr -dr com.apple.quarantine LogForge-SIEM.app`.

## Database is locked

Another program has held the file for more than five seconds. Close other writers, including SQLite browsers. Keep the database on a local disk, since network shares do not work well with it. You can point anywhere with `--db` or `LOGFORGE_DB`.

## Nothing opens after `rule add` failed

A rule with a bad query was saved, and it now stops the program from starting. Close LogForge and disable the rule directly. This needs Python. The default Linux path is `~/.local/share/logforge-siem/logforge.db`.

```bash
DB=/path/to/logforge.db
python3 -c 'import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print(c.execute("SELECT id,name,enabled FROM rules").fetchall())' "$DB"
python3 -c 'import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute("UPDATE rules SET enabled=0 WHERE id=?",(int(sys.argv[2]),)); c.commit()' "$DB" 9
```

Replace `9` with the broken rule's ID. Then import a corrected rule with the same name using `rule import`.

## A search or window hangs

You probably pasted a non-breaking space into a query. Press Ctrl+C, or kill the process from another terminal, and retype the spaces.

## "Invalid query"

* `AND`, `OR` and `NOT` must be upper case.
* Put IPv6 addresses in quotes.
* Use `demo:true`, not `is_demo`.
* Times look like `-15m`, `-2h`, `now` or `2026-06-01T12:00:00Z`. A date on its own is rejected.

More in [QUERY_LANGUAGE.md](QUERY_LANGUAGE.md).

## Lines end up as malformed

First see which parser was picked:

```bash
logforge source test mylog.log
```

Plain text that matches no format falls back to JSON, so every line fails. Choose the right one with `--parser`. To see why a single line fails:

```bash
logforge schema parser test "paste the line here" --parser rfc5424
```

JSON lines must be one object per line. Epoch timestamps must be 10 digits (seconds) or 13 (milliseconds).

## Times look wrong

A line without a timestamp gets the time of the ingest. So does a `key=value` line with a timestamp that cannot be read. Syslog lines have no year, so the year is taken from the file's modification date.

## Integrity or audit problems

`storage check` and `doctor` exit 0 even when something is wrong, so read what they print. For a script, use `logforge audit verify`, which exits 4 on failure.

If the chain is broken, stop other processes, keep a copy of the database, and restore your last good backup with `logforge backup restore`. You will lose everything written since that backup.

## Settings will not import

Start from a file made by `config export`, since `config import` expects every section. A listener address must be a loopback IP with a port, such as `127.0.0.1:5514`, not `localhost`. `config set` handles only `theme`, `drop_policy`, `queue_capacity`, `text_scale_percent`, `default_timezone` and `reduced_motion`.

## A command says it needs an option

`source add` needs `--location`, and `rule add` needs `--query`. `--description` needs a value if you give it.

## Deleted more, or less, than expected

`source remove` deletes that source's events without asking. `demo clear` leaves some demo items, listed in [USAGE.md](USAGE.md). `case task --complete` takes a task ID, and ignores the case ID you type.

## Where the error file is

Running bare `logforge`, or redirecting error output, writes `last-error.txt` in the default data folder, even if you used `--db`.
