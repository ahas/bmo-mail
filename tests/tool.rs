//! The hosted tool's reading entries (`docs/api.md`, 「The hosted tool」), called as the tool host calls it.
//!
//! Whose account a call acts for is the standing rule under every one of them: the session record's holder,
//! asked of the receiver for its own account and for whose words the turn it is answering holds. These tests
//! hold every entry to that one road, and to refusing before anything of a mailbox is touched where the turn is
//! not that person's own, where the receiver says nothing of the turn, and where the holder stands for no
//! account. Two people stand in a scratch store behind the service's own routes, so an entry is seen to answer
//! its own person alone and to name nothing of the other's, and a third holds no mail account at all. No mail
//! is sent and no mail server of anyone's is reached.
//!
//! The manifest, the schemas and the entries the executable answers are held to one another here too, so an
//! entry registered, declared or written down alone is a failing test.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use bmo_mail::tool::{answer, entries, entry_faults, full_name, held};
use chrono::{DateTime, TimeZone, Utc};
use serde_json::{Value, json};

use crate::accounts::{keep_account, scratch, service};

const TOKEN: &str = "test-token";
const RECEIVER_TOKEN: &str = "receiver-test-token";

/// The two people of the scratch store, by the account their supervisors act as.
const FIRST: &str = "60";
const SECOND: &str = "61";
/// The person who holds no mail account of their own, named by the supervisor standing for them.
const NO_MAIL: &str = "u62";

/// 09:30 on 2026-11-20 in Asia/Seoul, the settings' own zone: the moment a day left out is read from, and the
/// `at` of every message these stand-ins answer.
const MORNING: i64 = 1_795_134_600_000;

/// The bodies a message read whole holds here: a text, a text and its HTML together, and HTML alone.
const TEXT: &str = "the plan for the week";
const HTML: &str = "<p>the plan for the week</p>";
const ONLY_HTML: &str = "<p>the plan, holding no text</p>";

/// What the receiver answers as `personalTurn`, where it answers it at all.
#[derive(Clone, Copy)]
enum Turn {
  /// Every word of the turn is the acting person's own.
  Own,
  /// The turn holds another's words beside them.
  Mixed,
  /// The receiver says nothing of the turn, which stands for no turn of one person's.
  Unasked,
}

/// What the stand-ins were asked, in the order they were asked.
#[derive(Debug, Default)]
struct Asked {
  /// Each supervisor name the receiver was asked to act as, with the token it was asked with.
  acting: Vec<(String, String)>,
  /// Each call the stand-in mail service saw: its method, path and query, and the owner key and role it carried.
  service: Vec<(String, String, String)>,
}

type Shared = Arc<Mutex<Asked>>;

fn bearer(headers: &HeaderMap) -> String {
  headers
    .get("authorization")
    .and_then(|value| value.to_str().ok())
    .and_then(|value| value.strip_prefix("Bearer "))
    .unwrap_or_default()
    .to_owned()
}

fn refused(status: StatusCode, code: &str) -> Response {
  (status, axum::Json(json!({ "code": code, "error": format!("{code} by the stand-in") }))).into_response()
}

/// The receiver's acting-account route: the account each supervisor acts as, and what it says of the turn that
/// supervisor is answering. Of the three people only the record's holder can name, and the supervisors standing
/// for none are refused as the receiver refuses them.
async fn acting_account(
  State((asked, turn)): State<(Shared, Turn)>,
  headers: HeaderMap,
  Query(query): Query<Vec<(String, String)>>,
) -> Response {
  if bearer(&headers) != RECEIVER_TOKEN {
    return refused(StatusCode::UNAUTHORIZED, "unauthorized");
  }
  let supervisor = query
    .iter()
    .find(|(name, _)| name == "supervisor")
    .map(|(_, value)| value.clone())
    .unwrap_or_default();

  asked
    .lock()
    .expect("the record opens")
    .acting
    .push((supervisor.clone(), bearer(&headers)));

  let account = match supervisor.as_str() {
    "u60" | "u61" | "u62" => supervisor.trim_start_matches('u').to_owned(),
    // The platform's own BMO: registered, with no owner account of its own.
    "bmo" => return refused(StatusCode::CONFLICT, "no-owner-account"),
    // A supervisor agency files under an organisation unit instead of an account.
    "unit-12" => return refused(StatusCode::CONFLICT, "units-supervisor"),
    _ => return refused(StatusCode::NOT_FOUND, "unknown-supervisor"),
  };
  let mut answer = json!({ "supervisor": supervisor, "account": account, "administrator": false });

  match turn {
    Turn::Own => answer["personalTurn"] = json!(true),
    Turn::Mixed => answer["personalTurn"] = json!(false),
    Turn::Unasked => {}
  }

  axum::Json(answer).into_response()
}

/// The mail service as the entries reach it: whose key a call carried, and what the owner behind it holds.
async fn mailboxes(State(asked): State<Shared>, request: Request) -> Response {
  let uri = request.uri().clone();
  let path = uri.path().to_owned();
  let owner = header(&request, "owner-key");
  let line = format!(
    "{} {path}{}",
    request.method(),
    uri.query().map_or(String::new(), |query| format!("?{query}"))
  );

  asked.lock().expect("the record opens").service.push((
    line,
    owner.clone(),
    header(&request, "owner-role"),
  ));

  // A name holding nothing, and a name standing under another owner: the answers the routes themselves give.
  if path.contains("/gone") {
    return refused(StatusCode::NOT_FOUND, "not-found");
  }
  if path.contains("not-yours") {
    return (
      StatusCode::FORBIDDEN,
      axum::Json(json!({
        "code": "forbidden", "error": "the account stands under another owner",
        "whoMay": "the account's owner", "next": "ask the owner to add the account",
      })),
    )
      .into_response();
  }

  let named = format!("box-{owner}");
  let body = if path.ends_with("/folders") {
    json!({ "items": [folder(&named)], "more": false })
  } else if path.ends_with("/labels") {
    json!({ "items": [label()], "more": false })
  } else if path.ends_with("/messages") {
    json!({ "items": [message(&named, "m1", true)], "more": true })
  } else if path.contains("/threads/") {
    json!({ "id": "t1", "accountName": named, "subject": "Weekly plan", "messages": [
      holding(&named, "m1", Some(TEXT), Some(HTML)),
      holding(&named, "m2", None, Some(ONLY_HTML)),
    ] })
  } else if let Some(id) = path.split("/messages/").nth(1) {
    // A message read whole, holding the bodies its id says it holds.
    json!(match id {
      "both" => holding(&named, id, Some(TEXT), Some(HTML)),
      "html" => holding(&named, id, None, Some(HTML)),
      _ => holding(&named, id, Some(TEXT), None),
    })
  } else {
    json!({ "items": [account(&named)], "more": false })
  };

  axum::Json(body).into_response()
}

/// The header a call carried, empty where it carried none.
fn header(request: &Request, name: &str) -> String {
  request
    .headers()
    .get(name)
    .and_then(|value| value.to_str().ok())
    .unwrap_or_default()
    .to_owned()
}

/// An account of the owner the call acted for.
fn account(named: &str) -> Value {
  json!({
    "name": named, "kind": "imap-smtp", "address": format!("{named}@example.com"), "position": 1,
    "settings": {}, "incomingServer": null, "outgoingServer": null, "unreadCount": 2, "reachable": true,
  })
}

/// A folder of that account.
fn folder(named: &str) -> Value {
  json!({
    "accountName": named, "name": "INBOX", "shortName": "INBOX", "role": "inbox", "position": 1,
    "unreadCount": 2, "totalCount": 3,
  })
}

/// A label of an account.
fn label() -> Value {
  json!({ "id": "L1", "name": "Work", "colour": "#ff0000", "position": 1 })
}

/// A message of that account: a page holds no body, a message read alone holds its text.
fn message(named: &str, id: &str, page: bool) -> Value {
  holding(named, id, (!page).then_some(TEXT), None)
}

/// A message of that account holding exactly these bodies.
fn holding(named: &str, id: &str, text: Option<&str>, html: Option<&str>) -> Value {
  json!({
    "id": id, "accountName": named, "threadId": "t1", "folderName": "INBOX",
    "internetMessageId": null, "inReplyTo": null, "references": [],
    "subject": "Weekly plan", "from": { "name": "Lead", "address": "lead@example.com" },
    "to": [{ "name": null, "address": format!("{named}@example.com") }], "cc": [], "bcc": [], "replyTo": [],
    "at": MORNING, "flags": ["\\Seen"], "labelIds": ["L1"], "receiptTo": null, "snippet": "the plan",
    "text": text, "html": html,
    "parts": [{ "partId": "1", "kind": "text", "mediaType": "text/plain", "charset": "utf-8",
                "encoding": "quoted-printable", "fileName": "notes.txt", "size": 32, "contentId": null }],
  })
}

/// A router served on a port of its own until its runtime ends, answered at its address.
async fn served(router: Router) -> String {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port is taken");
  let address = format!("http://{}", listener.local_addr().expect("the port reads"));

  tokio::spawn(async move { axum::serve(listener, router).await });

  address
}

fn receiver_of(asked: Shared, turn: Turn) -> Router {
  Router::new().route("/acting-account", get(acting_account)).with_state((asked, turn))
}

fn mail_of(asked: Shared) -> Router {
  Router::new().route("/{*rest}", any(mailboxes)).with_state(asked)
}

/// The two stand-ins on ports of their own, beside a data root whose settings name both: the receiver answering
/// as `turn` says of the turn, and a mail service answering what each owner holds.
async fn stand_ins(name: &str, turn: Turn) -> (Shared, PathBuf) {
  let asked = Arc::new(Mutex::new(Asked::default()));
  let receiver = served(receiver_of(Arc::clone(&asked), turn)).await;
  let mail = served(mail_of(Arc::clone(&asked))).await;

  (asked, data_root(name, &receiver, &mail))
}

/// A data root whose `env/mail.toml` names the mail service's address and the receiver's, as the deployment's
/// own file stands them.
fn data_root(name: &str, receiver: &str, mail: &str) -> PathBuf {
  let root = std::env::temp_dir().join(format!("bmo-mail-tool-{}-{name}", std::process::id()));
  let _ = std::fs::remove_dir_all(&root);

  std::fs::create_dir_all(root.join("env")).expect("the data root is made");
  std::fs::write(
    root.join("env/mail.toml"),
    format!(
      "[server]\nlisten = \"{}\"\ntoken = \"{TOKEN}\"\n\
       [receiver]\naddress = \"{receiver}\"\ntoken = \"{RECEIVER_TOKEN}\"\n",
      mail.trim_start_matches("http://")
    ),
  )
  .expect("the settings are written");

  root
}

/// A call as the tool host hands it: the entry, the session's holder, and the deployment the record names.
fn call(root: &Path, entry: &str, holder: &str, arguments: Value) -> String {
  json!({
    "protocol": 1,
    "kind": "call",
    "entry": full_name(entry),
    "arguments": arguments,
    "session": {
      "holderName": holder, "namespaces": ["bmo"], "capabilities": ["room.tools"], "grants": [],
      "variables": { "BMO_DATA_DIR": root.to_string_lossy() }, "createdAt": 1,
    },
  })
  .to_string()
}

/// 09:30 on 2026-11-20 in Asia/Seoul.
fn morning() -> DateTime<Utc> {
  Utc.timestamp_millis_opt(MORNING).single().expect("the moment reads")
}

fn refusal_text(result: &Value) -> String {
  assert_eq!(result["isError"], json!(true), "a refusal: {result}");

  result["content"][0]["text"].as_str().expect("the refusal says why").to_owned()
}

fn lines(result: &Value) -> String {
  assert_eq!(result["isError"], json!(false), "an answer: {result}");

  result["content"][0]["text"].as_str().expect("the answer reads").to_owned()
}

fn record(asked: &Shared) -> Asked {
  let held = asked.lock().expect("the record opens");

  Asked {
    acting: held.acting.clone(),
    service: held.service.clone(),
  }
}

/// The entries that reach the mail service, each with the arguments that reach one route. `mail_sent` stands
/// apart: it reaches the person's own machine and no route, and `tests/sent_mail.rs` holds it there.
fn service_calls() -> Vec<(&'static str, Value)> {
  vec![
    ("mail_accounts", json!({ "after": 1, "limit": 10 })),
    ("mail_folders", json!({ "accountName": "box", "after": 1 })),
    ("mail_labels", json!({ "accountName": "box", "limit": 10 })),
    (
      "mail_messages",
      json!({ "accountName": "box", "folderName": "INBOX", "q": "plan", "before": 1, "limit": 5 }),
    ),
    ("mail_message", json!({ "accountName": "box", "messageId": "m1" })),
    ("mail_thread", json!({ "accountName": "box", "threadId": "t1", "folderName": "INBOX" })),
  ]
}

/// Every entry the executable answers but `mail_sent`, which stands in `tests/sent_mail.rs`.
fn but_sent() -> Vec<String> {
  entries()
    .map(|entry| entry.name().to_owned())
    .filter(|name| name != "mail_sent")
    .collect()
}

/// Names in order, since the registry answers the entries in no order an author may rely on.
fn sorted(names: impl IntoIterator<Item = impl Into<String>>) -> Vec<String> {
  let mut names: Vec<String> = names.into_iter().map(Into::into).collect();

  names.sort();
  names
}

#[tokio::test]
async fn every_entry_asks_the_receiver_first_and_the_service_as_that_person_alone() {
  let (asked, root) = stand_ins("road", Turn::Own).await;
  let calls = service_calls();

  assert_eq!(
    sorted(calls.iter().map(|(name, _)| *name)),
    sorted(but_sent()),
    "every entry the executable answers is held here"
  );

  for (entry, arguments) in &calls {
    let result = answer(&call(&root, entry, "u60", arguments.clone()), morning()).await;

    assert_eq!(result["isError"], json!(false), "{entry}: {result}");
  }

  let record = record(&asked);

  assert_eq!(
    record.acting,
    vec![("u60".to_owned(), RECEIVER_TOKEN.to_owned()); calls.len()],
    "every entry asks the receiver as the session's own holder, and no argument names another"
  );
  assert!(
    record
      .service
      .iter()
      .all(|(_, owner, role)| (owner.as_str(), role.as_str()) == (FIRST, "member")),
    "{:?}: every call of the service carries the acting account as its owner key, holding the screen's role",
    record.service
  );
  assert_eq!(
    record.service.iter().map(|(line, _, _)| line.as_str()).collect::<Vec<_>>(),
    vec![
      "GET /accounts?after=1&limit=10",
      "GET /accounts/box/folders?after=1",
      "GET /accounts/box/labels?limit=10",
      "GET /accounts/box/messages?folderName=INBOX&q=plan&before=1&limit=5",
      "GET /accounts/box/messages/m1",
      "GET /accounts/box/threads/t1?folderName=INBOX",
    ],
    "every entry asks its own route, under the route's own names and fields"
  );
}

#[tokio::test]
async fn a_turn_whose_words_are_not_all_one_persons_is_refused_before_anything_is_read() {
  for (entry, arguments) in service_calls() {
    let (asked, root) = stand_ins("mixed", Turn::Mixed).await;
    let why = refusal_text(&answer(&call(&root, entry, "u60", arguments), morning()).await);

    assert!(
      why.contains("is answering a turn whose words are not all its own person's"),
      "{entry}: {why}"
    );
    let record = record(&asked);

    assert_eq!(record.acting.len(), 1, "{entry}: the receiver is asked, and nothing else");
    assert!(record.service.is_empty(), "{entry}: no mailbox is reached: {:?}", record.service);
  }
}

#[tokio::test]
async fn a_receiver_that_says_nothing_of_the_turn_acts_for_no_one() {
  for (entry, arguments) in service_calls() {
    let (asked, root) = stand_ins("unasked", Turn::Unasked).await;
    let why = refusal_text(&answer(&call(&root, entry, "u60", arguments), morning()).await);

    assert!(why.contains("said nothing of whose words u60 is answering"), "{entry}: {why}");
    assert!(
      record(&asked).service.is_empty(),
      "{entry}: a reading the receiver gives not is no opening"
    );
  }
}

#[tokio::test]
async fn a_supervisor_standing_for_no_account_of_its_own_is_refused() {
  let (asked, root) = stand_ins("no-account", Turn::Own).await;

  for (entry, arguments) in service_calls() {
    let why = refusal_text(&answer(&call(&root, entry, "bmo", arguments), morning()).await);

    assert!(why.contains("bmo has no account of its own to act as"), "{entry}: {why}");
    assert!(why.contains("no-owner-account"), "{entry}: {why}");
  }

  let why = refusal_text(&answer(&call(&root, "mail_accounts", "unit-12", json!({})), morning()).await);

  assert!(why.contains("unit-12 has no account of its own to act as"), "{why}");
  assert!(why.contains("units-supervisor"), "{why}");

  let why = refusal_text(&answer(&call(&root, "mail_accounts", "actor-01", json!({})), morning()).await);

  assert!(why.contains("actor-01 has no account of its own to act as"), "{why}");
  assert!(why.contains("unknown-supervisor"), "{why}");
  assert!(record(&asked).service.is_empty(), "no account of its own, so no reading at all");
}

#[tokio::test]
async fn a_session_naming_no_holder_is_refused_without_asking_anyone() {
  let (asked, root) = stand_ins("no-holder", Turn::Own).await;

  let why = refusal_text(&answer(&call(&root, "mail_accounts", "", json!({})), morning()).await);

  assert!(why.contains("names no one holding it"), "{why}");
  let record = record(&asked);

  assert!(
    record.acting.is_empty() && record.service.is_empty(),
    "{record:?}: no unit is asked at all"
  );
}

#[tokio::test]
async fn the_two_people_of_one_turn_are_answered_apart() {
  let (asked, root) = stand_ins("two", Turn::Own).await;

  let first = lines(&answer(&call(&root, "mail_accounts", "u60", json!({})), morning()).await);
  let second = lines(&answer(&call(&root, "mail_accounts", "u61", json!({})), morning()).await);

  assert!(
    first.contains(&format!("box-{FIRST}")) && !first.contains(&format!("box-{SECOND}")),
    "{first}"
  );
  assert!(
    second.contains(&format!("box-{SECOND}")) && !second.contains(&format!("box-{FIRST}")),
    "{second}"
  );
  assert_eq!(
    record(&asked).service.iter().map(|(_, owner, _)| owner.as_str()).collect::<Vec<_>>(),
    [FIRST, SECOND],
    "each call carried its own person's key alone"
  );
}

#[tokio::test]
async fn an_argument_naming_an_owner_is_refused_and_reaches_nothing() {
  let (asked, root) = stand_ins("stray", Turn::Own).await;

  let why = refusal_text(
    &answer(&call(&root, "mail_accounts", "u60", json!({ "ownerKey": SECOND })), morning()).await,
  );

  assert!(why.contains("The arguments are not the tool's"), "{why}");
  assert!(record(&asked).service.is_empty(), "a stray owner key is no way into another's mailbox");
}

#[tokio::test]
async fn the_lists_are_read_as_a_person_reads_them() {
  let (_, root) = stand_ins("lists", Turn::Own).await;

  let accounts = lines(&answer(&call(&root, "mail_accounts", "u60", json!({})), morning()).await);

  assert!(
    accounts.contains(&format!("box-{FIRST} box-{FIRST}@example.com: 2 unread")),
    "{accounts}"
  );

  let folders =
    lines(&answer(&call(&root, "mail_folders", "u60", json!({ "accountName": "box" })), morning()).await);

  assert!(folders.contains("INBOX [inbox]: 2 unread of 3"), "{folders}");

  let labels =
    lines(&answer(&call(&root, "mail_labels", "u60", json!({ "accountName": "box" })), morning()).await);

  assert!(labels.contains("L1 Work #ff0000"), "{labels}");

  let messages =
    lines(&answer(&call(&root, "mail_messages", "u60", json!({ "accountName": "box" })), morning()).await);

  assert!(
    messages.starts_with(&format!(
      "2026-11-20 09:30  box-{FIRST}/INBOX  Weekly plan  from Lead <lead@example.com>"
    )),
    "{messages}"
  );
  assert!(
    messages.contains("id: m1  thread: t1"),
    "a page's line names the ids that open what it lists: {messages}"
  );
  assert!(messages.contains(&format!("ask again with before set to {MORNING}.")), "{messages}");
  assert!(!messages.contains("the plan for the week"), "a page holds no body: {messages}");

  let structured =
    answer(&call(&root, "mail_messages", "u60", json!({ "accountName": "box" })), morning()).await;

  assert_eq!(
    structured["structuredContent"]["more"],
    json!(true),
    "the page's own answer stands beside it"
  );
  assert_eq!(structured["structuredContent"]["items"][0]["snippet"], json!("the plan"));
}

#[tokio::test]
async fn one_message_and_one_conversation_hold_their_bodies() {
  let (_, root) = stand_ins("bodies", Turn::Own).await;
  let result = answer(
    &call(&root, "mail_message", "u60", json!({ "accountName": "box", "messageId": "m1" })),
    morning(),
  )
  .await;
  let message = lines(&result);

  assert!(message.contains("subject: Weekly plan"), "{message}");
  assert!(message.contains(&format!("to: box-{FIRST}@example.com")), "{message}");
  assert!(message.contains("labels: L1"), "{message}");
  assert!(message.contains("parts: 1 text notes.txt (32 bytes)"), "{message}");
  assert!(message.ends_with(TEXT), "{message}");
  assert_eq!(result["structuredContent"]["text"], json!(TEXT));
  assert_eq!(result["structuredContent"]["id"], json!("m1"));

  let thread = lines(
    &answer(
      &call(&root, "mail_thread", "u60", json!({ "accountName": "box", "threadId": "t1" })),
      morning(),
    )
    .await,
  );

  assert!(thread.starts_with("2 messages of \"Weekly plan\", oldest first."), "{thread}");
  assert_eq!(thread.matches("subject: Weekly plan").count(), 2, "one block a message: {thread}");
}

#[tokio::test]
async fn an_html_body_stands_in_the_answer_where_the_call_asked_or_no_text_does() {
  let (_, root) = stand_ins("html", Turn::Own).await;

  // A message holding both bodies, asked with nothing said of HTML: the text stands, the HTML does not.
  let unasked = message_held(&root, "both", None).await;

  assert_eq!(unasked["structuredContent"]["text"], json!(TEXT));
  assert_eq!(unasked["structuredContent"]["html"], Value::Null, "the HTML is left out: {unasked}");
  assert!(lines(&unasked).ends_with(TEXT), "the reading holds the text alone: {}", lines(&unasked));

  // The same message, the argument given as false: the same answer.
  let denied = message_held(&root, "both", Some(false)).await;

  assert_eq!(denied["structuredContent"]["html"], Value::Null);

  // The same message, asked for HTML: the route's object stands as it is.
  let asked = message_held(&root, "both", Some(true)).await;

  assert_eq!(asked["structuredContent"]["text"], json!(TEXT));
  assert_eq!(asked["structuredContent"]["html"], json!(HTML));

  // A message whose only body is HTML keeps it, asked or not.
  let only = message_held(&root, "html", None).await;

  assert_eq!(only["structuredContent"]["text"], Value::Null);
  assert_eq!(only["structuredContent"]["html"], json!(HTML), "no text, so the HTML stands: {only}");
  assert!(lines(&only).contains("the body is HTML:"), "{}", lines(&only));
  assert_eq!(message_held(&root, "html", Some(true)).await["structuredContent"]["html"], json!(HTML));

  // One conversation, held to the same rule message by message.
  let unasked = thread_held(&root, None).await;

  let with_text = &unasked["structuredContent"]["messages"][0];
  let with_html_only = &unasked["structuredContent"]["messages"][1];

  assert_eq!(with_text["html"], Value::Null, "the message holding a text: {with_text}");
  assert_eq!(
    with_html_only["html"],
    json!(ONLY_HTML),
    "the message holds HTML alone: {with_html_only}"
  );

  let asked = thread_held(&root, Some(true)).await;

  assert_eq!(asked["structuredContent"]["messages"][0]["html"], json!(HTML));
  assert_eq!(asked["structuredContent"]["messages"][1]["html"], json!(ONLY_HTML));
}

/// One message of the stand-in service, read as the call says of its HTML body.
async fn message_held(root: &Path, id: &str, html: Option<bool>) -> Value {
  let mut arguments = json!({ "accountName": "box", "messageId": id });

  if let Some(html) = html {
    arguments["html"] = json!(html);
  }

  answer(&call(root, "mail_message", "u60", arguments), morning()).await
}

/// One conversation of the stand-in service, read as the call says of its HTML body.
async fn thread_held(root: &Path, html: Option<bool>) -> Value {
  let mut arguments = json!({ "accountName": "box", "threadId": "t1" });

  if let Some(html) = html {
    arguments["html"] = json!(html);
  }

  answer(&call(root, "mail_thread", "u60", arguments), morning()).await
}

#[tokio::test]
async fn the_services_own_refusals_come_back_with_their_code_and_sentence() {
  let (_, root) = stand_ins("refused", Turn::Own).await;

  let why = refusal_text(
    &answer(
      &call(&root, "mail_message", "u60", json!({ "accountName": "box", "messageId": "gone" })),
      morning(),
    )
    .await,
  );

  assert!(why.contains("the mail service answered 404 not-found: "), "{why}");

  let why = refusal_text(
    &answer(&call(&root, "mail_folders", "u60", json!({ "accountName": "not-yours" })), morning()).await,
  );

  assert!(why.contains("the mail service answered 403 forbidden"), "{why}");
  assert!(why.contains("Only the account's owner may do this."), "{why}");
  assert!(why.contains("Next: ask the owner to add the account."), "{why}");
}

#[tokio::test]
async fn a_call_for_an_entry_this_tool_does_not_answer_says_so() {
  let (asked, root) = stand_ins("unknown-entry", Turn::Own).await;

  let why = refusal_text(&answer(&call(&root, "not_here", "u60", json!({})), morning()).await);

  assert!(why.starts_with("ERROR: no entry of this tool is named bmo/not_here"), "{why}");
  let record = record(&asked);

  assert!(
    record.acting.is_empty() && record.service.is_empty(),
    "{record:?}: an unknown entry asks nothing"
  );
}

#[tokio::test]
async fn a_call_handed_no_data_root_says_the_tool_is_not_set_up() {
  let mut handed = json!({
    "protocol": 1, "kind": "call", "entry": "bmo/mail_accounts", "arguments": {},
    "session": { "holderName": "u60", "namespaces": ["bmo"], "capabilities": ["room.tools"], "grants": [] },
  });

  handed["session"]["variables"] = json!({});

  let why = refusal_text(&answer(&handed.to_string(), morning()).await);

  assert!(why.starts_with("ERROR: the session record names no data root in BMO_DATA_DIR"), "{why}");
}

#[tokio::test]
async fn a_person_holding_no_mail_account_is_answered_an_empty_list() {
  let folder = scratch("none");
  let (standing, mail) = service(&folder, true).await;
  let asked = Arc::new(Mutex::new(Asked::default()));
  let receiver = served(receiver_of(Arc::clone(&asked), Turn::Own)).await;
  let root = data_root("store-none", &receiver, &mail);

  assert_eq!(
    standing.accounts.count().await.expect("the store answers"),
    0,
    "a store holding no account"
  );

  let result = answer(&call(&root, "mail_accounts", NO_MAIL, json!({})), morning()).await;

  assert_eq!(result["isError"], json!(false), "{result}");
  assert_eq!(result["structuredContent"], json!({ "items": [], "more": false }));
  assert_eq!(lines(&result), "Nothing stands there.");

  let why = refusal_text(
    &answer(&call(&root, "mail_folders", NO_MAIL, json!({ "accountName": "nothing" })), morning()).await,
  );

  assert!(why.contains("the mail service answered 404 not-found"), "{why}");
}

#[tokio::test]
async fn two_people_of_a_scratch_store_are_answered_their_own_accounts_alone() {
  let folder = scratch("two-people");
  let (standing, mail) = service(&folder, true).await;
  let first = keep_account(&standing, FIRST, "first").await;
  let second = keep_account(&standing, SECOND, "other").await;
  let asked = Arc::new(Mutex::new(Asked::default()));
  let receiver = served(receiver_of(Arc::clone(&asked), Turn::Own)).await;
  let root = data_root("store-two", &receiver, &mail);

  let result = answer(&call(&root, "mail_accounts", "u60", json!({})), morning()).await;
  let items = result["structuredContent"]["items"].as_array().expect("a page of accounts");

  assert_eq!(items.len(), 1, "{result}: one account, the one the person holds");
  assert_eq!(items[0]["name"], json!(first.name));
  assert!(!lines(&result).contains(&second.address), "nothing of the other: {}", lines(&result));

  let result = answer(&call(&root, "mail_accounts", "u61", json!({})), morning()).await;

  assert_eq!(result["structuredContent"]["items"][0]["name"], json!(second.name));
  assert!(!lines(&result).contains(&first.address), "nothing of the first: {result}");

  // The other's account names nothing at all under this person's own key.
  let why = refusal_text(
    &answer(&call(&root, "mail_folders", "u60", json!({ "accountName": second.name })), morning()).await,
  );

  assert!(why.contains("the mail service answered 404 not-found"), "{why}");
  assert!(record(&asked).acting.contains(&("u60".to_owned(), RECEIVER_TOKEN.to_owned())));
}

#[test]
fn only_the_entries_answered_are_held_by_their_full_names() {
  for entry in entries() {
    assert!(held(&full_name(entry.name())).is_some(), "{} answers its own name", entry.name());
  }

  assert!(held("bmo/not_here").is_none(), "a name the tool answers nothing under");
  assert!(held("mail_accounts").is_none(), "a name without its namespace answers nothing");
}

#[test]
fn every_entry_the_manifest_declares_is_answered_and_its_schemas_stand_beside_it() {
  let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools").join(bmo_mail::tool::TOOL);
  let kept =
    |file: &str| std::fs::read_to_string(folder.join(file)).unwrap_or_else(|why| panic!("{file}: {why}"));
  let manifest: toml::Value = toml::from_str(&kept("tool.toml")).expect("the manifest reads");
  let tool = manifest["tool"].as_table().expect("the manifest names its tool");

  assert_eq!(tool["name"].as_str(), Some(bmo_mail::tool::TOOL), "the tool is named for its folder");
  assert_eq!(tool["protocol"].as_integer(), Some(1), "the host's call protocol");

  let declared = manifest["entry"].as_array().expect("the manifest declares its entries");

  assert!(entry_faults().is_empty(), "no entry is registered twice");
  assert_eq!(
    sorted(
      declared
        .iter()
        .map(|entry| entry["name"].as_str().expect("an entry names itself").to_owned())
    ),
    sorted(entries().map(|entry| entry.name().to_owned())),
    "the manifest declares every entry the executable answers, and no other"
  );

  for declared in declared {
    let name = declared["name"].as_str().expect("an entry names itself");
    let entry = held(&full_name(name)).unwrap_or_else(|| panic!("{name}: declared and answering nothing"));
    assert_eq!(declared["namespace"].as_str(), Some(bmo_mail::tool::NAMESPACE), "{name}: its namespace");
    assert!(
      declared["capabilities"].as_array().is_some_and(|held| held.len() == 1),
      "{name}: a supervisor's record holds the one capability it asks"
    );
    assert!(
      declared["description"].as_str().is_some_and(|line| !line.is_empty()),
      "{name} says what it does"
    );
    assert_eq!(
      declared["hints"]["read_only"].as_bool(),
      Some(true),
      "{name}: a reading entry changes nothing"
    );

    let schemas = entry.schemas();
    let input = declared["input"].as_str().expect("an entry names its input schema");

    assert_eq!(
      kept(input),
      schemas.input,
      "cargo run --example tool_schemas writes {name}'s input again"
    );

    match (declared.get("output").and_then(toml::Value::as_str), schemas.output) {
      (Some(file), Some(written)) => assert_eq!(kept(file), written, "{name}'s output schema"),
      (None, None) => {}
      (Some(file), None) => panic!("{name}: the manifest names {file}, the entry answers no object"),
      (None, Some(_)) => panic!("{name}: the entry answers an object the manifest does not name"),
    }

    let manual = declared["manual"].as_str().expect("an entry names its manual");

    assert!(!manual.contains(".."), "{manual}: a manual stands inside the tool's folder");
    assert!(folder.join(manual).is_file(), "{name}: the manual it names stands beside the manifest");
  }
}
