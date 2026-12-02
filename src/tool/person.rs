//! Whose account a call of the hosted tool acts for, and what that account may reach (`docs/api.md`,
//! 「The hosted tool」). One road, taken before any entry touches a mailbox: the session record's holder, never
//! an argument, asked of the receiver, which answers the holder's own owner account, whose words the turn it is
//! answering holds, and whether that account is the platform administrator's own. Nothing of a person is reached
//! on a turn that is not their own, and no supervisor's absence of an account falls back to the deployment's
//! administrator.

use crate::clients::Failure;
use crate::clients::receiver::Receiver;
use crate::settings::Settings;

/// The person one call acts for, as the receiver stated them.
pub struct Person {
  /// The mail owner key of their account: the id the receiver answered, never another's.
  pub account: String,
  /// Whether the web unit answers that account as the platform administrator's own — the one standing under
  /// which a file of the machine the call runs on may be read or written (`Self::may_reach_machine_paths`).
  /// The receiver's answer alone sets it: no argument names it, and one it does not answer stands for false.
  pub administrator: bool,
}

impl Person {
  /// Whether this call may have a file of the machine it runs on read or written — the one road by which an
  /// entry taking a path reaches it (`docs/api.md`, 「The hosted tool」).
  ///
  /// The tool's executable is started by the tool host and reads and writes with the host's own hands, which
  /// are those of the machine's owner user, while every account but the platform administrator's works within
  /// an isolation home of its own and may reach nothing else of the machine (bmo-agency's
  /// `docs/account-isolation.md`). A path named in a call is therefore a file of the machine and never one of
  /// the person's, so it is read or written for an account the receiver answers as the platform
  /// administrator's own alone. An entry taking a path asks here before it looks whether the path stands there.
  pub fn may_reach_machine_paths(&self) -> bool {
    self.administrator
  }
}

/// The person the session's holder `supervisor` acts for: the account agency registers as its owner, and never
/// another's. Refused with the English sentence the caller reads, before anything of a mailbox is touched.
pub async fn decide(settings: &Settings, supervisor: &str) -> Result<Person, String> {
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
    Some(true) => Ok(Person {
      account: acting.account,
      administrator: acting.administrator,
    }),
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
