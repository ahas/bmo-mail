//! The settling of the deployed settings an earlier release wrote.

use bmo_mail::settle::settle;

use crate::support::scratch;

#[test]
fn the_retired_tables_are_taken_out_and_the_rest_stands_as_written() {
  let file = scratch("settle", "retired").join("settings.local.toml");
  std::fs::write(
    &file,
    "# kept\n[agency]\naddress = \"a\"\n\n[node]\naddress = \"n\"\n\n[page_tokens]\naddress = \"p\"\n",
  )
  .expect("the settings are written");

  assert_eq!(settle(&file), Ok(true));
  assert_eq!(
    std::fs::read_to_string(&file).expect("they read"),
    "# kept\n[agency]\naddress = \"a\"\n"
  );
  assert_eq!(settle(&file), Ok(false));
}
