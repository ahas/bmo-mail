//! The services the hosted tool reaches by a slot (bmo-app-sdk's `docs/slots.md`), never by their names: whoever the
//! account service lists as filling one, called under the unit's own key.

use bmo_app_attach::{Account, Slots};

use super::{Failure, Reach};
use crate::declared;
use crate::settings::{Settings, Upstream};

/// The slot of the machines and what runs on them.
pub const MACHINES: &str = "agency/machines";
/// The slot of the tokens a person's own sign-in lends.
pub const PERSON_TOKENS: &str = "common/person-tokens";

/// Where the first filler of `slot` by name is reached, with the key it is called under; none where nothing fills
/// it, or the settings name no account service to say who does.
pub async fn filler(settings: &Settings, slot: &'static str) -> Result<Option<Upstream>, Failure> {
  if settings.account_service.address.is_empty() {
    return Ok(None);
  }

  let account_service = Reach::of("the account service", &settings.account_service)?;
  let key = declared::own_key(settings).map_err(Failure::Unconfigured)?;
  let account = Account::new(account_service.address(), &account_service.token()?, &key);
  let filler = Slots::new(account)
    .first(slot)
    .await
    .map_err(|why| Failure::Unreached(format!("who fills {slot} could not be read: {why}")))?;

  Ok(filler.map(|filler| Upstream {
    address: filler.address,
    token: key,
    token_file: None,
  }))
}
