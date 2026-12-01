//! Who offers which server (`docs/mail.md`, 「Mail servers」): the account service's delegation chain, asked through
//! the skeleton's `Chain` for the kind `mail.servers` this service declares. A link's value is the list of the
//! servers it holds, written here alone and in the name of the person changing them, so the chain judges who may
//! change a link and whether a lock above withholds it. Nothing it answers is kept: every list and every write asks
//! again.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use axum::http::StatusCode;
use bmo_app_service::{Answered, Chain, Resolution, Subject, path_of};
use serde_json::{Value, json};

use crate::clients::Reach;
use crate::http::{FORBIDDEN, UPSTREAM_FAILED};
use crate::routes::requests::{Asked, MailFault};
use crate::servers::{PLATFORM, link_writers};
use crate::settings::Settings;

/// The chain's kind.
pub const KIND: &str = "mail.servers";
/// The code the chain refuses a write under a lock above with.
pub const LOCKED: &str = "locked";
/// The unit's name in a sentence.
const NAME: &str = "the account service";
/// The unit this service declares its chain's kinds as.
const DECLARED_BY: &str = "mail";
/// The longest one call of the chain is waited on.
const WAIT: Duration = Duration::from_secs(10);

/// The kind as this service declares it.
fn kind() -> Value {
  json!({
    "key": KIND,
    "description": "The mail servers a link offers the people under it",
    "shape": "json",
    "choices": [],
    "mode": "layered",
    "rules": false,
    "levels": ["platform", "unit"],
    "unitPermission": "manage",
    "personWriter": "heads",
  })
}

/// A link of a person's chain that may offer servers, with the name of its company or unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offering {
  pub link: String,
  /// None for the platform's.
  pub name: Option<String>,
}

/// The account service as the servers ask it, where the settings name one, and the chain last asked with the token
/// its file held then.
pub struct Organisation {
  account_service: Option<Reach>,
  chain: Mutex<Option<(String, Chain)>>,
}

impl std::fmt::Debug for Organisation {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    formatter
      .debug_struct("Organisation")
      .field("named", &self.account_service.is_some())
      .finish()
  }
}

/// The account's id an owner key names, as the chain knows a person; none for a key that names no account.
fn person(owner: &str) -> Option<i64> {
  owner.trim().parse().ok()
}

/// The account service not answering, said in the log and answered 502.
fn unanswered(why: impl std::fmt::Display) -> MailFault {
  eprintln!("mail: the account service did not answer: {why}");

  Asked::new(StatusCode::BAD_GATEWAY, UPSTREAM_FAILED, "the account service did not answer").into()
}

/// The sentence the account service refused with, or `otherwise` where it said none.
fn sentence(answered: &Answered, otherwise: &str) -> String {
  answered.body["error"].as_str().map_or_else(|| otherwise.to_owned(), str::to_owned)
}

/// A refusal of the account service over `link`, as a route answers it.
fn refused(answered: &Answered, link: &str) -> MailFault {
  match answered.status {
    403 => Asked::new(
      StatusCode::FORBIDDEN,
      FORBIDDEN,
      sentence(answered, "the account service refused the change"),
    )
    .who_may(link_writers(link))
    .next("Ask one of them to change the link's servers, or keep a server of your own.")
    .into(),
    409 if answered.body["code"] == LOCKED => {
      Asked::new(StatusCode::CONFLICT, LOCKED, sentence(answered, "a lock above the link withholds it"))
        .into()
    }
    404 => Asked::not_found(sentence(answered, "the link does not stand")).into(),
    status => unanswered(format!("{NAME} answered {status}")),
  }
}

/// The refusal of a link's entry or write for an owner key that names no account of the chain's.
fn no_person(link: &str) -> MailFault {
  Asked::new(
    StatusCode::FORBIDDEN,
    FORBIDDEN,
    "the owner key names no account the delegation chain knows",
  )
  .who_may(link_writers(link))
  .next("Act as a signed-in person of the account service, or keep a server of your own.")
  .into()
}

/// Whether the chain answered that it does not know the kind yet.
fn undeclared(answered: &Answered) -> bool {
  answered.status == 404 && answered.body["code"] == "no-such-kind"
}

/// Declares the kind; a refusal or no answer is the call's failure.
async fn declare(chain: &Chain) -> Result<(), MailFault> {
  chain.declare(&[kind()]).await.map_err(unanswered)
}

/// A call of the chain answered, the kind declared and the call asked once more where the chain did not know it; a
/// refusal over `link` is the route's.
async fn asked<F, A>(chain: &Chain, link: &str, call: F) -> Result<Answered, MailFault>
where
  F: Fn() -> A,
  A: Future<Output = Result<Answered, String>>,
{
  let mut answered = call().await.map_err(unanswered)?;

  if undeclared(&answered) {
    declare(chain).await?;
    answered = call().await.map_err(unanswered)?;
  }

  if answered.ok() { Ok(answered) } else { Err(refused(&answered, link)) }
}

impl Organisation {
  /// The account service the settings name, or none.
  pub fn new(settings: &Settings) -> Self {
    Self {
      account_service: Reach::of(NAME, &settings.account_service).ok(),
      chain: Mutex::new(None),
    }
  }

  /// Whether the settings name an account service.
  pub fn named(&self) -> bool {
    self.account_service.is_some()
  }

  /// The chain asked with the token as its file holds it now; none where the settings name no account service.
  fn chain(&self) -> Result<Option<Chain>, MailFault> {
    let Some(account_service) = &self.account_service else {
      return Ok(None);
    };
    let token = account_service.token().map_err(unanswered)?;
    let mut held = self.chain.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some((asked_with, chain)) = held.as_ref()
      && *asked_with == token
    {
      return Ok(Some(chain.clone()));
    }

    // The chain is asked over the road the base gives the account service's address.
    let chain =
      Chain::new(account_service.address(), &token, DECLARED_BY, WAIT).with_road(bmo_app_transport::apply);

    *held = Some((token, chain.clone()));
    Ok(Some(chain))
  }

  /// The chain, refused where the settings name no account service.
  fn named_chain(&self) -> Result<Chain, MailFault> {
    self.chain()?.ok_or_else(|| {
      Asked::not_ready("the settings name no account service, so no server of a link stands").into()
    })
  }

  /// Declares the kind, as the service stands; a failure is said in the log and the next read declares again.
  pub async fn declare(&self) {
    match self.chain() {
      Ok(Some(chain)) => {
        if let Err(why) = chain.declare(&[kind()]).await {
          eprintln!("mail: the account service did not take the kind {KIND}: {why}");
        }
      }
      Ok(None) => {}
      Err(_) => {
        eprintln!("mail: the account service's token does not read, so the kind {KIND} is not declared")
      }
    }
  }

  /// The links that offer an owner servers, their organisation's first — the company's and then each unit's
  /// down to their own, cut at the link whose lock cuts the chain — then the platform's. A person the account
  /// service does not know reaches the platform's alone, and a service that names no account service none.
  pub async fn offering(&self, owner: &str) -> Result<Vec<Offering>, MailFault> {
    let Some(chain) = self.chain()? else {
      return Ok(Vec::new());
    };
    let platform_alone = || {
      vec![Offering {
        link: PLATFORM.to_owned(),
        name: None,
      }]
    };
    let Some(person) = person(owner) else {
      return Ok(platform_alone());
    };
    let resolve = || chain.resolve(KIND, Subject::Person(person));
    let mut resolved = resolve().await.map_err(unanswered)?;

    if resolved == Resolution::Undeclared {
      declare(&chain).await?;
      resolved = resolve().await.map_err(unanswered)?;
    }

    let resolved = match resolved {
      Resolution::Resolved(resolved) => resolved,
      Resolution::Nothing => return Ok(platform_alone()),
      Resolution::Undeclared => return Err(unanswered(format!("{NAME} does not hold the kind {KIND}"))),
    };
    let names = unit_names(&chain, person).await?;
    let path = path_of(&resolved);
    let cut = resolved["lockedBy"]
      .as_str()
      .and_then(|lock| path.iter().position(|link| link == lock))
      .map_or(path.len(), |at| at + 1);
    let read = &path[..cut];
    let units = read.iter().filter(|link| link.starts_with("unit:")).map(|link| Offering {
      link: link.clone(),
      name: names.get(link).cloned(),
    });
    let platform = read.iter().filter(|link| *link == PLATFORM).map(|link| Offering {
      link: link.clone(),
      name: None,
    });

    Ok(units.chain(platform).collect())
  }

  /// Whether the owner may change a link's servers now; a refusal where they may not read its entry.
  pub async fn writable(&self, link: &str, owner: &str) -> Result<bool, MailFault> {
    let chain = self.named_chain()?;
    let person = person(owner).ok_or_else(|| no_person(link))?;
    let entry = asked(&chain, link, || chain.entry(KIND, link, person)).await?;

    Ok(entry.body["writable"].as_bool().unwrap_or(false))
  }

  /// Writes the list of a link's servers in the owner's name.
  pub async fn write(&self, link: &str, owner: &str, ids: &[i64]) -> Result<(), MailFault> {
    let chain = self.named_chain()?;
    let person = person(owner).ok_or_else(|| no_person(link))?;

    asked(&chain, link, || chain.write_value(KIND, link, person, json!(ids)))
      .await
      .map(drop)
  }
}

/// The names of the units on a person's path, by their links, as the account service answers the person's unit;
/// none where the person stands in no unit.
async fn unit_names(chain: &Chain, person: i64) -> Result<HashMap<String, String>, MailFault> {
  let answered = chain.read(&format!("/users/{person}/unit"), None).await.map_err(unanswered)?;

  if answered.status == 404 {
    return Ok(HashMap::new());
  }

  if !answered.ok() {
    return Err(unanswered(format!("{NAME} answered {}", answered.status)));
  }

  Ok(
    answered.body["path"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|unit| {
        let id = crate::clients::account_id(&unit["id"])?;
        let name = unit["name"].as_str()?;

        Some((format!("unit:{id}"), name.to_owned()))
      })
      .collect(),
  )
}
