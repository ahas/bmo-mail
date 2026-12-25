//! The tokens a person's own sign-in lends, as the hosted tool asks them through `common/person-tokens`: a Graph
//! access token for one account (bmo-app-sdk's `docs/slots.md`).

use serde::{Deserialize, Serialize};

use super::slots::PERSON_TOKENS;
use super::{Failure, Reach};
use crate::settings::Upstream;

#[derive(Serialize)]
struct PageTokenAsk<'a> {
  account: u64,
  scopes: &'a [&'a str],
}

/// A person's Graph access token. It is used for the read it was asked for and goes nowhere else, so it is
/// never printed.
#[derive(Deserialize)]
pub struct PageToken {
  pub token: String,
}

/// The page token route of whoever fills the slot.
pub struct PageTokens(Reach);

impl PageTokens {
  pub fn new(upstream: &Upstream) -> Result<Self, Failure> {
    Reach::of(PERSON_TOKENS, upstream).map(Self)
  }

  /// The token lent for `account`, holding one of `scopes`.
  pub async fn page_token(&self, account: &str, scopes: &[&str]) -> Result<PageToken, Failure> {
    let account = account.parse().map_err(|_| {
      Failure::Unreadable(format!("the account {account} is no number {PERSON_TOKENS} takes"))
    })?;

    self.0.post("/page-tokens", &PageTokenAsk { account, scopes }).await
  }
}
