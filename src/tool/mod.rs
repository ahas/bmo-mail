//! The hosted tool (`docs/api.md`, 「The hosted tool」): the service's verbs as entries of one tool of the tool
//! host, protocol 1, a process per call, in this service's own binary. Each entry registers itself beside its
//! own answer and its own schemas with `bmo_mail::tool_entry!`, so adding one changes no file but its own, and
//! the plumbing here knows none of them by name.
//!
//! Every call acts for one person, decided here once before an entry runs: the session record's holder, asked
//! of the receiver for its own account, for whose words the turn it is answering in the calling room holds, and
//! for the standing that account holds on the machine (`person`). An entry takes no argument naming a person,
//! an account or an owner key, and none of its schemas offers one.

pub mod person;
pub mod reading;
pub mod showing;
pub mod writing;

use std::path::Path;

use bmo_app_tool::entry;
pub use bmo_app_tool::entry::{Answer, Entry, Held, Schemas, input_schema_of, schemas_of};
use bmo_app_tool::entry::{failure, refusal};
pub use bmo_app_tool::{DATA_ROOT_VARIABLE, PROTOCOL};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::client::{ClientFailure, MailClient};
use crate::declared;
use crate::relations::{EDITOR, MACHINE_FILES, Relations};
use crate::settings::Settings;

pub use inventory;

/// The namespace every entry of this tool stands under, as its manifest declares it.
pub const NAMESPACE: &str = "bmo";
/// The tool's name, the name its folder and its registration go by.
pub const TOOL: &str = "mail";
/// What an entry is called with: the person it acts for, the service as that person, the arguments the host
/// already checked against the entry's schema, and the moment a day left out is read from.
pub struct Calling {
  settings: Settings,
  person: person::Person,
  arguments: Value,
  now: DateTime<Utc>,
}

impl Calling {
  /// The arguments as the entry's own `ask` shape, refused in the sentence its manual tables.
  pub fn ask<Ask: DeserializeOwned>(&self) -> Result<Ask, String> {
    serde_json::from_value(self.arguments.clone())
      .map_err(|why| format!("The arguments are not the tool's: {why}"))
  }

  /// The mail service, acting for the person this call answers.
  pub fn mail(&self) -> MailClient {
    MailClient::new(format!("http://{}", self.settings.server.listen), &self.settings.server.token)
      .with_key(declared::unit_key(&self.settings, "agency").ok())
      .acting_for(self.person.account.clone())
  }

  /// The deployment's settings, for an entry that reaches past the service.
  pub fn settings(&self) -> &Settings {
    &self.settings
  }

  /// The mail owner key of the person this call acts for.
  pub fn account(&self) -> &str {
    &self.person.account
  }

  /// Whether this call may have a file of the machine it runs on read or written for it: only where the account
  /// service answers that the person it acts for holds `editor` on the machine's files (`docs/api.md`, 「The
  /// hosted tool」). The tool's executable reads and writes with the hands of the machine's owner user, so a path
  /// named in a call is a file of the machine and never one of the person's. An entry taking a path asks here
  /// before it looks whether the path stands there.
  pub async fn may_reach_machine_paths(&self) -> Result<bool, String> {
    Relations::new(&self.settings)
      .holds_relation(&self.person.account, EDITOR, MACHINE_FILES)
      .await
      .map_err(|_| {
        "the account service could not be asked whether this person may reach the machine's files"
          .to_owned()
      })
  }

  /// The moment a day left out is read from.
  pub fn now(&self) -> DateTime<Utc> {
    self.now
  }

  /// The zone the service's words keep time in, or the refusal naming the setting `wording.time_zone` where it
  /// names no zone.
  pub fn zone(&self) -> Result<Tz, String> {
    let named = &self.settings.wording.time_zone;

    named
      .parse()
      .map_err(|_| format!("the setting wording.time_zone names no time zone: {named}"))
  }
}

/// One registered entry.
pub struct Registered(pub &'static dyn Held<Calling>);

inventory::collect!(Registered);

/// The entry this tool answers, beside its own schemas: `bmo_mail::tool_entry!(MailAccounts);`
#[macro_export]
macro_rules! tool_entry {
  ($entry:expr) => {
    $crate::tool::inventory::submit! { $crate::tool::Registered(&$entry) }
  };
}

/// Every entry linked into this binary.
pub fn entries() -> impl Iterator<Item = &'static dyn Held<Calling>> {
  inventory::iter::<Registered>.into_iter().map(|entry| entry.0)
}

/// An entry's full name, as the host and the manifest write it.
pub fn full_name(name: &str) -> String {
  entry::full_name(NAMESPACE, name)
}

/// The entry of this tool the host called `full` for, none where it names another.
pub fn held(full: &str) -> Option<&'static dyn Held<Calling>> {
  entry::held(entries(), NAMESPACE, full)
}

/// The mail service's refusal as the caller reads it: its code and sentence, and who may and what next where
/// it named them.
pub fn refused(fault: ClientFailure) -> String {
  let ClientFailure::Answered {
    status,
    answer: Some(refusal),
    ..
  } = fault
  else {
    return fault.to_string();
  };
  let mut why = format!("the mail service answered {status} {}: {}", refusal.code, refusal.error);

  if let Some(who) = refusal.who_may {
    why.push_str(&format!(" Only {who} may do this."));
  }
  if let Some(next) = refusal.next {
    why.push_str(&format!(" Next: {}.", next.trim_end_matches('.')));
  }

  why
}

/// The tool's answer to one call as the host hands it, with `now` the moment a day left out is read from.
pub async fn answer(input: &str, now: DateTime<Utc>) -> Value {
  let handed = match entry::handed(input) {
    Ok(handed) => handed,
    Err(result) => return result,
  };

  let full = handed.entry.unwrap_or_default();
  let Some(entry) = held(&full) else {
    return failure(&format!("no entry of this tool is named {full}"));
  };
  let Some(data_root) = handed.session.variables.get(DATA_ROOT_VARIABLE) else {
    return failure(&format!("the session record names no data root in {DATA_ROOT_VARIABLE}"));
  };
  let settings = match Settings::deployed(Path::new(data_root)) {
    Ok(settings) => settings,
    Err(why) => return failure(&format!("{why}")),
  };
  let room = receiver_client::calling_room(&handed.session.variables, &handed.session.labels);
  let person = match person::decide(&settings, &handed.session.holder_name, room).await {
    Ok(person) => person,
    Err(why) => return refusal(&why),
  };
  let call = Calling {
    settings,
    person,
    arguments: handed.arguments.unwrap_or_else(|| json!({})),
    now,
  };

  entry::result(entry.answer(call).await)
}
