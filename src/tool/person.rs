//! Whose account a call of the hosted tool acts for, and whether it may act at all (`docs/api.md`,
//! 「The hosted tool」). One road, taken before any entry touches a mailbox: the session record's holder, never
//! an argument, asked of the receiver, which answers the holder's own owner account and whose words the turn it
//! is answering holds. Nothing of a person is reached on a turn that is not their own, and no supervisor's
//! absence of an account falls back to the deployment's administrator.

use crate::clients::Failure;
use crate::clients::receiver::Receiver;
use crate::settings::Settings;

/// The mail owner key the session's holder `supervisor` acts for: the id of the account agency registers as
/// its owner, and never another's. Refused with the English sentence the caller reads, before anything of a
/// mailbox is touched.
pub async fn owner_key(settings: &Settings, supervisor: &str) -> Result<String, String> {
  if supervisor.trim().is_empty() {
    return Err("the session names no one holding it, so the call has no person to act for".to_owned());
  }

  let asked = |why| format!("the receiver could not be asked: {why}");
  let receiver = Receiver::new(&settings.receiver).map_err(asked)?;
  let acting = receiver.acting_for(supervisor).await.map_err(|why| match why {
    Failure::Refused { .. } => format!("{supervisor} has no account of its own to act as: {why}"),
    other => asked(other),
  })?;

  match acting.personal_turn {
    Some(true) => Ok(acting.account),
    Some(false) => Err(format!(
      "{supervisor} is answering a turn whose words are not all its own person's: a mail entry reads and \
       writes only for the person whose own words the turn answers"
    )),
    None => Err(format!(
      "the receiver said nothing of whose words {supervisor} is answering, so the turn cannot be judged: a \
       mail entry reads and writes only where every word of the turn is its own person's"
    )),
  }
}
