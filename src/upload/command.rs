use std::fs;
use std::io::{self, BufRead};
use std::path::Path;

use thiserror::Error;

use super::custom::{self, TokenPlace, UploaderError};
use super::secret::{self, SecretError};
use super::{LITTERBOX, Provider};
use crate::config;

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("upload takes list, import FILE [NAME] or token NAME")]
    Usage,
    #[error("could not read {0}: {1}")]
    Read(String, io::Error),
    #[error(transparent)]
    Uploader(#[from] UploaderError),
    #[error("there is no uploader called {0}; kiekje upload list shows them")]
    Unknown(String),
    #[error("the token is empty")]
    EmptyToken,
    #[error(transparent)]
    Secret(#[from] SecretError),
}

/// Runs `kiekje upload ...` in the calling process and returns the lines to print.
///
/// `list` names every provider and marks the chosen one, `import FILE [NAME]` adds a `.sxcu`
/// uploader and `token NAME` stores a token read from stdin in the keyring.
///
/// # Examples
///
/// ```ignore
/// let lines = command::run(&["list".into()])?;
/// ```
pub fn run(arguments: &[String]) -> Result<Vec<String>, CommandError> {
    let dir = config::uploaders_dir();
    match arguments {
        [list] if list == "list" => Ok(list_lines(&dir)),
        [import, file] if import == "import" => import_file(Path::new(file), None, &dir),
        [import, file, name] if import == "import" => {
            import_file(Path::new(file), Some(name), &dir)
        }
        [token, name] if token == "token" => store_token(name, &dir),
        _ => Err(CommandError::Usage),
    }
}

fn list_lines(dir: &Path) -> Vec<String> {
    let chosen = config::load().upload.provider;
    let mut names = vec![LITTERBOX.to_owned()];
    names.extend(custom::names(dir));
    names
        .into_iter()
        .map(|name| {
            let mark = if name == chosen { "*" } else { " " };
            let host = Provider::resolve(&name, dir)
                .map(|provider| provider.host())
                .unwrap_or_else(|error| error.to_string());
            format!("{mark} {name}\t{host}")
        })
        .collect()
}

fn import_file(
    file: &Path,
    name: Option<&String>,
    dir: &Path,
) -> Result<Vec<String>, CommandError> {
    let text = fs::read_to_string(file)
        .map_err(|error| CommandError::Read(file.display().to_string(), error))?;
    let name = match name {
        Some(name) => name.clone(),
        None => custom::name_from(
            &file
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
    };
    let imported = custom::import(&text, &name, dir, secret::store)?;
    let mut lines = vec![format!(
        "added {} as {}",
        imported.name,
        imported.path.display()
    )];
    match imported.token {
        TokenPlace::None => {}
        TokenPlace::Keyring(header) => {
            lines.push(format!("moved the {header} token to the keyring"));
        }
        TokenPlace::File(header) => lines.push(format!(
            "the {header} token stays in the file, readable by you only; set one with kiekje upload token {}",
            imported.name
        )),
    }
    if !imported.ignored.is_empty() {
        lines.push(format!("ignored {}", imported.ignored.join(", ")));
    }
    Ok(lines)
}

fn store_token(name: &str, dir: &Path) -> Result<Vec<String>, CommandError> {
    if !custom::names(dir).iter().any(|known| known == name) {
        return Err(CommandError::Unknown(name.to_owned()));
    }
    let host = custom::Uploader::load(dir, name)?.host();
    let mut token = String::new();
    io::stdin()
        .lock()
        .read_line(&mut token)
        .map_err(|error| CommandError::Read("stdin".into(), error))?;
    let token = token.trim_end_matches(['\r', '\n']);
    if token.is_empty() {
        return Err(CommandError::EmptyToken);
    }
    secret::store(name, &host, token)?;
    Ok(vec![format!("stored the token for {name} in the keyring")])
}
