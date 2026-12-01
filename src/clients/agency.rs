//! Agency, as the hosted tool asks it (`docs/mail.md`, 「A person's sent mail, read on their own machine」):
//! the node an account chose among agency's records of its nodes.

use serde::Deserialize;
use serde_json::Value;

use super::{Failure, Reach, account_id};
use crate::settings::Upstream;

/// The unit's name in a sentence.
const NAME: &str = "agency";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersonNodeRecord {
  owner_account: Value,
  node: String,
  #[serde(default)]
  own: bool,
  #[serde(default)]
  default: bool,
}

#[derive(Deserialize)]
struct Items<T> {
  items: Vec<T>,
}

/// Agency's control routes the tool reads.
pub struct Agency(Reach);

impl Agency {
  pub fn new(upstream: &Upstream, http: reqwest::Client) -> Result<Self, Failure> {
    Reach::of(NAME, upstream, http).map(Self)
  }

  /// The node `account` chose, its id compared as written out: the record it marks `default`, else the record
  /// of its `own` machine; none where it holds neither. Whether the node is co-owned plays no part, since the
  /// choice is the account's own.
  pub async fn chosen_node(&self, account: &str) -> Result<Option<String>, Failure> {
    let records: Items<PersonNodeRecord> = self.0.get("/person-nodes").await?;
    let (chosen, own): (Vec<_>, Vec<_>) = records
      .items
      .into_iter()
      .filter(|record| account_id(&record.owner_account).as_deref() == Some(account))
      .filter(|record| record.default || record.own)
      .partition(|record| record.default);

    Ok(chosen.into_iter().chain(own).next().map(|record| record.node))
  }
}
