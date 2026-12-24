use super::*;

#[derive(Debug, Clone)]
pub struct TailReadResult {
    pub lines: Vec<String>,
    pub new_offset: u64,
    pub rotated: bool,
    pub file_mtime: Option<DateTime<Utc>>,
}

pub fn read_file_from_offset(path: &Path, saved_offset: u64) -> Result<TailReadResult> {
    let mut file = File::open(path).map_err(|e| LogforgeError::io(path, &e))?;
    let meta = file.metadata().map_err(|e| LogforgeError::io(path, &e))?;
    let file_len = meta.len();
    let file_mtime = meta.modified().ok().map(DateTime::<Utc>::from);

    let (start_offset, rotated) = if file_len < saved_offset {
        (0, true)
    } else {
        (saved_offset, false)
    };

    file.seek(SeekFrom::Start(start_offset))
        .map_err(|e| LogforgeError::io(path, &e))?;

    let mut reader = BufReader::new(file);
    let mut cursor = start_offset;
    let mut lines = Vec::new();
    let mut buf = String::new();

    loop {
        buf.clear();
        let n = reader
            .read_line(&mut buf)
            .map_err(|e| LogforgeError::io(path, &e))?;
        if n == 0 {
            break;
        }
        cursor += n as u64;
        let clean = buf.trim_end_matches(['\r', '\n']).to_string();
        if !clean.is_empty() {
            lines.push(clean);
        }
    }

    Ok(TailReadResult {
        lines,
        new_offset: cursor,
        rotated,
        file_mtime,
    })
}

pub fn expand_directory_glob(dir: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
    let full_pattern = dir.join(pattern);
    let pat_str = full_pattern.to_string_lossy();
    let entries = glob::glob(&pat_str).map_err(|e| {
        LogforgeError::validation(
            "source.glob_pattern",
            format!("invalid glob '{pattern}': {e}"),
            "Use standard wildcards such as '*.log' or '**/*.json'.",
        )
    })?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        if entry.is_file() {
            files.push(entry);
        }
    }
    files.sort();
    Ok(files)
}
