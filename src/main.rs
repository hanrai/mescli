mod arc;
mod lzss;
mod mes;

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context;
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "mescli", about = "Nanpa2 offline ARC/MES tool.")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// List entries in an ARC archive
    List {
        /// Path to the .ARC file
        arc: PathBuf,
        /// Optional glob filter, e.g. `*.MES`（大小写不敏感）
        #[arg(long)]
        filter: Option<String>,
    },
    /// Extract one entry (default: LZSS-decompress to stdout)
    Extract {
        /// Path to the .ARC file
        arc: PathBuf,
        /// Entry name (case-insensitive)
        name: String,
        /// Output path; omit or `-` for stdout
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
        /// Write compressed bytes without LZSS
        #[arg(long)]
        raw: bool,
        /// Fail if decoded size exceeds old-engine 1MiB buffer
        #[arg(long)]
        compat_old: bool,
    },
    /// LZSS-compress a file (greedy; round-trip safe, not bit-identical to original ARC)
    Compress {
        /// Input path; `-` for stdin
        input: PathBuf,
        /// Output path; omit or `-` for stdout
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
        /// Fail if plain size exceeds old-engine 1MiB buffer
        #[arg(long)]
        compat_old: bool,
    },
    /// Decode MES bytes to explorer-compatible text (skeleton opcodes)
    Decode {
        /// `.mes` file, or `.ARC` when ENTRY is given
        path: PathBuf,
        /// ARC entry name; implies LZSS decompress first
        entry: Option<String>,
        /// Output path; omit or `-` for stdout
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(exit_code_for(&err))
        }
    }
}

fn exit_code_for(err: &anyhow::Error) -> u8 {
    // MVP: I/O / not-found → 1，其余格式/逻辑错误 → 2
    if err.downcast_ref::<std::io::Error>().is_some() {
        1
    } else {
        2
    }
}

fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::List { arc, filter } => cmd_list(&arc, filter.as_deref()),
        Commands::Extract {
            arc,
            name,
            output,
            raw,
            compat_old,
        } => cmd_extract(&arc, &name, output.as_deref(), raw, compat_old),
        Commands::Compress {
            input,
            output,
            compat_old,
        } => cmd_compress(&input, output.as_deref(), compat_old),
        Commands::Decode {
            path,
            entry,
            output,
        } => cmd_decode(&path, entry.as_deref(), output.as_deref()),
    }
}

fn cmd_decode(path: &Path, entry: Option<&str>, output: Option<&Path>) -> anyhow::Result<()> {
    let bytes = match entry {
        Some(name) => {
            let entries = arc::read_entries(path)?;
            let e = arc::find_entry(&entries, name).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "entry `{name}` not found (archive has {} entries)",
                        entries.len()
                    ),
                )
            })?;
            let plain = lzss::decode(&arc::read_raw(path, e)?);
            check_old_engine_limit(plain.len(), false)?;
            plain
        }
        None => read_input(path)?,
    };
    let text = mes::print_explorer(&mes::decode_insns(&bytes)?);
    write_output(output, text.as_bytes())
}

fn cmd_list(path: &Path, filter: Option<&str>) -> anyhow::Result<()> {
    let entries = arc::read_entries(path)?;
    let matcher = filter.map(arc::compile_name_filter).transpose()?;

    let shown: Vec<_> = entries
        .iter()
        .filter(|e| matcher.as_ref().is_none_or(|m| m.is_match(&e.name)))
        .collect();

    if filter.is_some() && shown.is_empty() {
        anyhow::bail!(
            "no entries matched filter `{}` (archive has {} entries)",
            filter.unwrap(),
            entries.len()
        );
    }

    for e in &shown {
        // 对齐 elfExplorer：name 12 宽，offset/size 十六进制
        println!(
            "{:<12}  offset=0x{:08X}  size=0x{:08X} ({})",
            e.name, e.offset, e.size, e.size
        );
    }

    eprintln!("# {}/{} entries", shown.len(), entries.len());
    Ok(())
}

fn cmd_extract(
    path: &Path,
    name: &str,
    output: Option<&Path>,
    raw: bool,
    compat_old: bool,
) -> anyhow::Result<()> {
    let entries = arc::read_entries(path)?;
    let entry = arc::find_entry(&entries, name).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("entry `{name}` not found (archive has {} entries)", entries.len()),
        )
    })?;
    let compressed = arc::read_raw(path, entry)?;

    let bytes = if raw {
        compressed
    } else {
        let plain = lzss::decode(&compressed);
        check_old_engine_limit(plain.len(), compat_old)?;
        plain
    };

    write_output(output, &bytes)
}

fn cmd_compress(input: &Path, output: Option<&Path>, compat_old: bool) -> anyhow::Result<()> {
    let plain = read_input(input)?;
    check_old_engine_limit(plain.len(), compat_old)?;
    write_output(output, &lzss::encode(&plain))
}

fn check_old_engine_limit(decoded_len: usize, compat_old: bool) -> anyhow::Result<()> {
    if !lzss::exceeds_old_engine_limit(decoded_len) {
        return Ok(());
    }
    let msg = format!(
        "decoded size {decoded_len} exceeds old-engine 1MiB buffer; may fault on explorer / legacy runtime"
    );
    if compat_old {
        anyhow::bail!("{msg}");
    }
    eprintln!("warning: {msg}");
    Ok(())
}

fn read_input(path: &Path) -> anyhow::Result<Vec<u8>> {
    if path == Path::new("-") {
        let mut buf = Vec::new();
        io::stdin()
            .read_to_end(&mut buf)
            .context("failed to read stdin")?;
        Ok(buf)
    } else {
        std::fs::read(path).with_context(|| format!("failed to read `{}`", path.display()))
    }
}

fn write_output(output: Option<&Path>, bytes: &[u8]) -> anyhow::Result<()> {
    match output {
        None => {
            io::stdout().write_all(bytes)?;
        }
        Some(path) if path == Path::new("-") => {
            io::stdout().write_all(bytes)?;
        }
        Some(path) => {
            std::fs::write(path, bytes)
                .with_context(|| format!("failed to write `{}`", path.display()))?;
        }
    }
    Ok(())
}
