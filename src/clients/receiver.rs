//! The receiver, as the hosted tool asks it: the account a supervisor acts as, which is the account agency
//! registers as that supervisor's owner and never another's (the receiver's `docs/api.md`, 「Supervisors」).

use serde::Deserialize;
use serde_json::Value;

use super::{Failure, Reach, account_id};
use crate::settings::Upstream;

/// The unit's name in a sentence.
const NAME: &str = "the receiver";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Acting {
  account: Value,
}

/// The receiver's supervisor routes.
pub struct Receiver(Reach);

impl Receiver {
  pub fn new(upstream: &Upstream, http: reqwest::Client) -> Result<Self, Failure> {
    Reach::of(NAME, upstream, http).map(Self)
  }

  /// The account `supervisor` acts as: its own owner account, never another's. Refused where the receiver
  /// knows no supervisor of that name, or where agency registers that supervisor under an organisation unit or
  /// no owner at all.
  pub async fn acting_account(&self, supervisor: &str) -> Result<String, Failure> {
    let acting: Acting = self.0.get_queried("/acting-account", &[("supervisor", supervisor)]).await?;

    account_id(&acting.account)
      .ok_or_else(|| Failure::Unreadable(format!("{NAME} answered no account for supervisor {supervisor}")))
  }
}
