//! Writes every entry of the hosted tool's input and output schemas into its folder as the types state them:
//! `<entry>.json`, and `<entry>.output.json` where the entry answers an object.

fn main() -> std::io::Result<()> {
  let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("tools")
    .join(bmo_mail::tool::TOOL);

  std::fs::create_dir_all(&folder)?;

  for entry in bmo_mail::tool::entries() {
    let schemas = entry.schemas();

    std::fs::write(folder.join(format!("{}.json", entry.name())), schemas.input)?;

    if let Some(output) = schemas.output {
      std::fs::write(folder.join(format!("{}.output.json", entry.name())), output)?;
    }
  }

  Ok(())
}
