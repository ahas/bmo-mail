//! The account service, as the service declares to it the node service it reads (bmo-web's `docs/accounts.md`,
//! 「Node services」): `PUT /node-services/{key}`, so a person chooses among their own nodes the one it is read on.

use serde::Serialize;
use serde_json::Value;

use super::{Failure, Reach};
use crate::client::segment;
use crate::settings::Upstream;

/// The unit's name in a sentence.
const NAME: &str = "the account service";

/// How a node is asked whether it holds what the service reads there: a command for each shell, exiting 0 where
/// it does and 1 where it does not, and what the person installs where it does not.
#[derive(Serialize)]
pub struct Probe {
  pub powershell: &'static str,
  pub missing: &'static str,
}

/// A service this unit reads on a person's own node.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeServiceDeclaration {
  pub key: &'static str,
  /// The name it is shown by in every language.
  pub label: &'static str,
  pub node_probe: Probe,
}

/// The account service's node-service route.
pub struct AccountService(Reach);

impl AccountService {
  pub fn new(upstream: &Upstream) -> Result<Self, Failure> {
    Reach::of(NAME, upstream).map(Self)
  }

  /// Declares `service`, or declares it again as it stands.
  pub async fn declare(&self, service: &NodeServiceDeclaration) -> Result<(), Failure> {
    let _: Value = self.0.put(&format!("/node-services/{}", segment(service.key)), service).await?;

    Ok(())
  }
}
