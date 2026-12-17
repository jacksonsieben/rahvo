//! The commands of `rahvo-api` besides serving: backups and keys (spec 02,
//! "Security"). Without arguments it serves.

use std::{fs, io, path::PathBuf};

use crate::{
    backup::{self, Identity, Recipient},
    vault::MasterKey,
};

pub const USAGE: &str = "\
rahvo-api                                  Serve Rahvo

Backups. These need no database and no configuration:
rahvo-api backup-keygen                    Make a key pair: the private key goes to
                                           the output, the public one to the terminal
rahvo-api backup-encrypt <public key or its file>
                                           Encrypt the input to the output
rahvo-api backup-decrypt <private key file>
                                           Decrypt the input to the output

Keys of the bank connections. These read the server's configuration:
rahvo-api rotate-master-key <new key file> Use a new RAHVO_SECRET_KEY_FILE
rahvo-api rotate-data-key                  Encrypt every session again with a new key
rahvo-api forget-data-key                  When the master key is lost: every bank has
                                           to be connected again
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Serve,
    Help,
    BackupKeygen,
    /// With the public key itself, or its file.
    BackupEncrypt(String),
    BackupDecrypt(PathBuf),
    /// With the file of the new key.
    RotateMasterKey(PathBuf),
    RotateDataKey,
    ForgetDataKey,
}

impl Command {
    /// Reads the arguments after the program's name.
    pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let arguments: Vec<String> = arguments.into_iter().collect();
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match arguments.as_slice() {
            [] => Ok(Self::Serve),
            ["help" | "--help" | "-h"] => Ok(Self::Help),
            ["backup-keygen"] => Ok(Self::BackupKeygen),
            ["backup-encrypt", key] => Ok(Self::BackupEncrypt((*key).to_owned())),
            ["backup-decrypt", file] => Ok(Self::BackupDecrypt(file.into())),
            ["rotate-master-key", file] => Ok(Self::RotateMasterKey(file.into())),
            ["rotate-data-key"] => Ok(Self::RotateDataKey),
            ["forget-data-key"] => Ok(Self::ForgetDataKey),
            _ => Err(format!("not a command of Rahvo. These are:\n\n{USAGE}")),
        }
    }
}

/// Makes a key pair for backups.
pub fn backup_keygen() -> Result<(), String> {
    let pair = backup::generate().map_err(|error| error.to_string())?;
    println!("# Rahvo backup key: private. Keep it off the server.");
    println!("# Public key: {}", pair.public);
    println!("{}", pair.private);
    eprintln!("Public key, for the server:\n{}", pair.public);
    Ok(())
}

pub fn backup_encrypt(public_key: &str) -> Result<(), String> {
    let text = if public_key.starts_with(backup::PUBLIC_PREFIX) {
        public_key.to_owned()
    } else {
        fs::read_to_string(public_key)
            .map_err(|error| format!("cannot read {public_key}: {error}"))?
    };
    let recipient = Recipient::parse(text.trim()).map_err(|error| error.to_string())?;
    backup::encrypt(&recipient, io::stdin().lock(), io::stdout().lock())
        .map_err(|error| format!("the backup was not encrypted: {error}"))
}

pub fn backup_decrypt(key_file: &PathBuf) -> Result<(), String> {
    let text = fs::read_to_string(key_file)
        .map_err(|error| format!("cannot read {}: {error}", key_file.display()))?;
    let identity =
        Identity::parse(&text).map_err(|error| format!("{}: {error}", key_file.display()))?;
    backup::decrypt(&identity, io::stdin().lock(), io::stdout().lock())
        .map_err(|error| error.to_string())
}

pub fn read_master_key(file: &PathBuf) -> Result<MasterKey, String> {
    let text = fs::read_to_string(file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    MasterKey::parse(&text).map_err(|error| format!("{}: {error}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Command, String> {
        Command::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn without_arguments_it_serves() {
        assert_eq!(parse(""), Ok(Command::Serve));
    }

    #[test]
    fn every_command_in_the_help_is_one() {
        let named: Vec<&str> = USAGE
            .lines()
            .filter_map(|line| line.strip_prefix("rahvo-api "))
            .filter_map(|rest| rest.split_whitespace().next())
            .filter(|name| name.contains('-'))
            .collect();
        assert_eq!(named.len(), 6, "{named:?}");
        for name in named {
            assert!(
                parse(name).is_ok() || parse(&format!("{name} file")).is_ok(),
                "{name}"
            );
        }
    }

    #[test]
    fn a_typo_does_not_serve() {
        for line in ["backup", "rotate-data-key now", "backup-encrypt", "--serve"] {
            assert!(parse(line).unwrap_err().contains("backup-keygen"), "{line}");
        }
    }
}
