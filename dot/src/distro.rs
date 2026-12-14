use std::fmt;
use std::fs;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distro {
    Arch,
    Ubuntu,
}

impl fmt::Display for Distro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Distro::Arch => f.write_str("arch"),
            Distro::Ubuntu => f.write_str("ubuntu"),
        }
    }
}

impl Distro {
    pub fn detect() -> Result<Self> {
        let contents = fs::read_to_string("/etc/os-release")
            .context("cannot detect OS (/etc/os-release not readable)")?;
        Self::parse_os_release(&contents)
    }

    pub fn parse_os_release(contents: &str) -> Result<Self> {
        let mut id = String::new();
        let mut id_like = String::new();

        for line in contents.lines() {
            let line = line.trim();
            if let Some(val) = line.strip_prefix("ID=") {
                id = unquote(val);
            } else if let Some(val) = line.strip_prefix("ID_LIKE=") {
                id_like = unquote(val);
            }
        }

        match id.as_str() {
            "arch" | "endeavouros" | "cachyos" => Ok(Distro::Arch),
            "ubuntu" | "debian" | "pop" => Ok(Distro::Ubuntu),
            _ => {
                if id_like.split_whitespace().any(|t| t == "arch") {
                    Ok(Distro::Arch)
                } else if id_like
                    .split_whitespace()
                    .any(|t| t == "ubuntu" || t == "debian")
                {
                    Ok(Distro::Ubuntu)
                } else {
                    bail!("unsupported distro: ID='{id}', ID_LIKE='{id_like}'")
                }
            }
        }
    }
}

fn unquote(raw: &str) -> String {
    raw.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_distros() {
        let cases = [
            ("ubuntu 24.04", "ID=ubuntu\nID_LIKE=debian\n", Distro::Ubuntu),
            ("debian", "ID=\"debian\"\n", Distro::Ubuntu),
            ("pop os", "ID=pop\nID_LIKE=\"ubuntu debian\"\n", Distro::Ubuntu),
            ("arch linux", "ID=arch\n", Distro::Arch),
            ("endeavouros", "ID=\"endeavouros\"\nID_LIKE=arch\n", Distro::Arch),
            ("arch derivative", "ID=garuda\nID_LIKE=arch\n", Distro::Arch),
        ];

        for (name, input, expected) in cases {
            assert_eq!(
                Distro::parse_os_release(input).unwrap(),
                expected,
                "case: {name}"
            );
        }
    }

    #[test]
    fn rejects_unsupported_distros() {
        let cases = [
            ("fedora", "ID=fedora\n"),
            ("alpine", "ID=alpine\n"),
            ("empty", ""),
        ];

        for (name, input) in cases {
            assert!(Distro::parse_os_release(input).is_err(), "case: {name}");
        }
    }
}
