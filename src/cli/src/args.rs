use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Csv,
}

#[derive(Debug, Parser)]
#[command(
    name = "logforge",
    version,
    about = "Local-first SIEM in one SQLite file: desktop GUI, terminal UI, and scriptable CLI"
)]
pub struct Cli {
    #[arg(long, env = "LOGFORGE_DB", global = true)]
    pub db: Option<PathBuf>,

    #[arg(long, default_value = "table", global = true)]
    pub format: OutputFormat,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    Gui,
    Tui {
        #[arg(long)]
        monochrome: bool,
        #[arg(long, help = "render this many frames without a terminal, then exit")]
        frames: Option<u32>,
    },
    Source {
        #[command(subcommand)]
        action: SourceCmd,
    },
    Ingest {
        #[command(subcommand)]
        action: IngestCmd,
    },
    Search {
        query: String,
        #[arg(long, allow_hyphen_values = true)]
        from: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        to: Option<String>,
        #[arg(long, default_value = "UTC")]
        tz: String,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Query {
        #[command(subcommand)]
        action: QueryCmd,
    },
    Schema {
        #[command(subcommand)]
        action: SchemaCmd,
    },
    Rule {
        #[command(subcommand)]
        action: RuleCmd,
    },
    Alert {
        #[command(subcommand)]
        action: AlertCmd,
    },
    Case {
        #[command(subcommand)]
        action: CaseCmd,
    },
    Dashboard {
        #[command(subcommand)]
        action: DashboardCmd,
    },
    Retention {
        #[command(subcommand)]
        action: RetentionCmd,
    },
    Storage {
        #[command(subcommand)]
        action: StorageCmd,
    },
    Notifier {
        #[command(subcommand)]
        action: NotifierCmd,
    },
    Audit {
        #[command(subcommand)]
        action: AuditCmd,
    },
    Config {
        #[command(subcommand)]
        action: ConfigCmd,
    },
    Backup {
        #[command(subcommand)]
        action: BackupCmd,
    },
    Demo {
        #[command(subcommand)]
        action: DemoCmd,
    },
    Doctor,
    Version,
    Completions {
        shell: Shell,
    },
    Manpage,
}

#[derive(Debug, Subcommand)]
pub enum SourceCmd {
    Add {
        name: String,
        #[arg(long, default_value = "file_batch")]
        kind: String,
        #[arg(long)]
        location: String,
        #[arg(long)]
        glob: Option<String>,
        #[arg(long, default_value = "json_lines")]
        parser: String,
        #[arg(long, default_value = "UTC")]
        tz: String,
        #[arg(long, default_value_t = 50_000)]
        rate_limit: u32,
        #[arg(long, default_value = "default")]
        group: String,
    },
    List,
    Show {
        id: i64,
    },
    Enable {
        id: i64,
    },
    Disable {
        id: i64,
    },
    Remove {
        id: i64,
    },
    Test {
        file: PathBuf,
        #[arg(long)]
        parser: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum IngestCmd {
    File {
        path: PathBuf,
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        parser: Option<String>,
        #[arg(long)]
        resume: bool,
    },
    Dir {
        path: PathBuf,
        #[arg(long, default_value = "*.log")]
        glob: String,
        #[arg(long)]
        parser: Option<String>,
    },
    Status,
}

#[derive(Debug, Subcommand)]
pub enum QueryCmd {
    Save {
        name: String,
        query: String,
        #[arg(long, default_value = "")]
        description: String,
    },
    List,
    Run {
        name: String,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Delete {
        name: String,
    },
    Export {
        file: PathBuf,
    },
    Import {
        file: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
pub enum SchemaCmd {
    Parser {
        #[command(subcommand)]
        action: SchemaParserCmd,
    },
}

#[derive(Debug, Subcommand)]
pub enum SchemaParserCmd {
    List,
    Show {
        name: String,
    },
    Test {
        line: String,
        #[arg(long)]
        parser: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum RuleCmd {
    Add {
        name: String,
        #[arg(long)]
        query: String,
        #[arg(long, default_value = "high")]
        severity: String,
        #[arg(long, default_value_t = 5)]
        threshold: u32,
        #[arg(long, default_value_t = 120)]
        window: i64,
        #[arg(long)]
        key: Option<String>,
        #[arg(long, default_value = "")]
        description: String,
    },
    Edit {
        id: i64,
        #[arg(long)]
        threshold: Option<u32>,
        #[arg(long)]
        window: Option<i64>,
        #[arg(long)]
        severity: Option<String>,
    },
    Test {
        id: i64,
        #[arg(long, default_value_t = 5000)]
        limit: usize,
    },
    Enable {
        id: i64,
    },
    Disable {
        id: i64,
    },
    List,
    Export {
        file: PathBuf,
    },
    Import {
        file: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    History {
        id: i64,
    },
}

#[derive(Debug, Subcommand)]
pub enum AlertCmd {
    List {
        #[arg(long)]
        status: Option<String>,
    },
    Show {
        id: i64,
    },
    Ack {
        ids: Vec<i64>,
    },
    Close {
        ids: Vec<i64>,
        #[arg(long, default_value = "resolved")]
        reason: String,
    },
    Assign {
        id: i64,
        #[arg(long)]
        to: String,
    },
    Note {
        id: i64,
        #[arg(long)]
        text: String,
    },
    LinkCase {
        alert_id: i64,
        #[arg(long)]
        case_id: i64,
    },
}

#[derive(Debug, Subcommand)]
pub enum CaseCmd {
    Create {
        title: String,
        #[arg(long, default_value = "high")]
        severity: String,
        #[arg(long)]
        owner: Option<String>,
    },
    List,
    Show {
        id: i64,
    },
    Note {
        id: i64,
        #[arg(long)]
        text: String,
    },
    Task {
        id: i64,
        #[arg(long)]
        add: Option<String>,
        #[arg(long)]
        complete: Option<i64>,
    },
    Export {
        id: i64,
        #[arg(long, default_value = "markdown")]
        report_format: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DashboardCmd {
    List,
    Show {
        name: String,
    },
    Export {
        name: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum RetentionCmd {
    Set {
        #[arg(long, default_value = "default")]
        group: String,
        #[arg(long)]
        max_age_days: Option<u32>,
        #[arg(long)]
        max_events: Option<u64>,
        #[arg(long)]
        max_bytes: Option<u64>,
    },
    Show,
    Run {
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum StorageCmd {
    Show,
    Vacuum,
    Check,
}

#[derive(Debug, Subcommand)]
pub enum NotifierCmd {
    Run {
        #[arg(long)]
        once: bool,
    },
    Install,
    Uninstall,
    Status,
}

#[derive(Debug, Subcommand)]
pub enum AuditCmd {
    Verify,
    Show {
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
}

#[derive(Debug, Subcommand)]
pub enum ConfigCmd {
    Get { key: String },
    Set { key: String, value: String },
    List,
    Export { file: PathBuf },
    Import { file: PathBuf },
    Theme { choice: String },
    /// Icon colours: monochrome (default) or colourful per category.
    Icons {
        #[command(subcommand)]
        cmd: IconCmd,
    },
}

#[derive(Debug, Subcommand)]
pub enum IconCmd {
    /// Switch between monochrome and colourful icons.
    Mode { mode: String },
    /// Give one navigation category its own colour, e.g. `icons set alerts #FF6B6B`.
    Set { category: String, hex: String },
    /// Drop every per-category colour and return to the defaults.
    Reset,
    /// Print the active mode and every category colour.
    Show,
}

#[derive(Debug, Subcommand)]
pub enum BackupCmd {
    Create { path: PathBuf },
    Restore { path: PathBuf },
}

#[derive(Debug, Subcommand)]
pub enum DemoCmd {
    Load,
    Clear,
}
