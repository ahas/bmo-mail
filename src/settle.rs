//! The deployed settings an earlier release wrote, brought to what this one reads: the tables of peers now found by
//! their slots removed.

use std::path::Path;

use toml_edit::DocumentMut;

/// The tables no release reads any more.
const GONE: [&str; 2] = ["node", "page_tokens"];

/// Settles the settings file `file`; true where it was written, false where it stands settled or does not stand.
pub fn settle(file: &Path) -> Result<bool, String> {
  let text = match std::fs::read_to_string(file) {
    Ok(text) => text,
    Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(false),
    Err(why) => return Err(format!("{} cannot be read: {why}", file.display())),
  };
  let mut document: DocumentMut =
    text.parse().map_err(|why| format!("{} does not parse: {why}", file.display()))?;
  if GONE.iter().filter_map(|table| document.remove(table)).count() == 0 {
    return Ok(false);
  }
  std::fs::write(file, document.to_string())
    .map_err(|why| format!("{} cannot be written: {why}", file.display()))?;
  Ok(true)
}
