//! The receiver, as the hosted tool asks it: the account a supervisor acts as, which is the account agency
//! registers as that supervisor's owner and never another's, and whose words the turn it is answering holds
//! (the receiver's `docs/api.md`, 「Supervisors」); and the node a person chose to read a service on, the same
//! choice a chat service reads its accounts by (the receiver's `docs/api.md`, 「The chat services」).

use serde::Deserialize;
use serde_json::Value;

use super::{Failure, Reach, account_id};
use crate::client::segment;
use crate::settings::Upstream;

/// The unit's name in a sentence.
const NAME: &str = "the receiver";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Told {
  account: Value,
  personal_turn: Option<bool>,
  administrator: Option<bool>,
}

/// A person's account on a service as the receiver answers it: the way it is read, and the node it is read on.
#[derive(Deserialize)]
struct SetAccount {
  mode: String,
  node: Option<String>,
}

/// The account a supervisor stands for, whose words the turn it is answering holds, and what standing that
/// account holds on the web unit.
pub struct Acting {
  /// The account's id written out: the owner key it gives this service.
  pub account: String,
  /// Whether every word of the turn the supervisor is answering is that person's own. `None` where the
  /// receiver answered no such thing, which stands for false: nothing is personal until it is said.
  pub personal_turn: Option<bool>,
  /// Whether the web unit answers that account as the platform administrator's own. A receiver saying nothing
  /// stands for false: no standing is held until it is said.
  pub administrator: bool,
}

/// The receiver's supervisor routes.
pub struct Receiver(Reach);

impl Receiver {
  pub fn new(upstream: &Upstream) -> Result<Self, Failure> {
    Reach::of(NAME, upstream).map(Self)
  }

  /// What `supervisor` is to act as: its own owner account, never another's, beside the reading of the turn it
  /// is answering. Refused where the receiver knows no supervisor of that name, or where agency registers that
  /// supervisor under an organisation unit or no owner at all.
  pub async fn acting_for(&self, supervisor: &str) -> Result<Acting, Failure> {
    let told: Told = self.0.get_queried("/acting-account", &[("supervisor", supervisor)]).await?;

    Ok(Acting {
      account: account_id(&told.account).ok_or_else(|| {
        Failure::Unreadable(format!("{NAME} answered no account for supervisor {supervisor}"))
      })?,
      personal_turn: told.personal_turn,
      administrator: told.administrator.unwrap_or(false),
    })
  }

  /// The node `account` chose to read the service `via` on, as their messenger accounts are chosen; none where
  /// they chose none, which the receiver answers 404.
  pub async fn chosen_node(&self, account: &str, via: &str) -> Result<Option<String>, Failure> {
    let path = format!("/chat/accounts/{}", segment(account));

    match self.0.get_queried::<SetAccount>(&path, &[("via", via)]).await {
      Ok(set) if set.mode == "node" => Ok(set.node.filter(|node| !node.is_empty())),
      Ok(_) => Ok(None),
      Err(Failure::Refused { status: 404, .. }) => Ok(None),
      Err(why) => Err(why),
    }
  }
}
