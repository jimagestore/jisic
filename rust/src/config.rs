//! Command line options. Everything else lives in the DB.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};

pub const USAGE: &str = "Usage: jisic [--db <file>] [--port <port>] [--seed <folder>]
  --db    SQLite file (default: data/jisic.db)
  --port  Port on 127.0.0.1 (default: 8080)
  --seed  Create apps from <folder>/<code>.json when the DB has no app yet";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub db_path: PathBuf,
    pub port: u16,
    pub seed: Option<PathBuf>,
}

impl Config {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut config = Self {
            db_path: "data/jisic.db".into(),
            port: 8080,
            seed: None,
        };
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((n, v)) => (n.to_owned(), Some(v.to_owned())),
                None => (arg, None),
            };
            if !matches!(name.as_str(), "--db" | "--port" | "--seed") {
                bail!("Unknown option: {name}\n{USAGE}");
            }
            let value = inline
                .or_else(|| args.next())
                .with_context(|| format!("{name} needs a value\n{USAGE}"))?;
            match name.as_str() {
                "--db" => config.db_path = value.into(),
                "--port" => config.port = value.parse().context("--port must be a number")?,
                _ => config.seed = Some(value.into()),
            }
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Config> {
        Config::parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn defaults_and_options() {
        let c = parse(&[]).unwrap();
        assert_eq!((c.db_path, c.port, c.seed), ("data/jisic.db".into(), 8080, None));
        let c = parse(&["--port", "9000", "--db=x.db", "--seed", "seed/"]).unwrap();
        assert_eq!((c.db_path, c.port, c.seed), ("x.db".into(), 9000, Some("seed/".into())));
        assert!(parse(&["--port"]).is_err());
        assert!(parse(&["--nope", "1"]).is_err());
    }
}
