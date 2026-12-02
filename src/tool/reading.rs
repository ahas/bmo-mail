//! The reading entries of the hosted tool (`docs/api.md`, 「The hosted tool」): the accounts, folders and labels
//! the person holds, the messages of a folder, a label or a search, one message, one conversation, and the mail
//! that person sent on one day, read on their own machine. Each entry is one call of the service's route, under
//! the same names and with the same fields, answered for the person whose own words the turn the call answers
//! holds: no entry is given an owner to read for, and a page carries no body.

use chrono::DateTime;
use chrono_tz::Tz;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Answer, Calling, Entry, Schemas, refused, schemas_of};
use crate::sent_mail::{Recipient, RecipientKind, SentMail, SentMailAsk, SentMessage, read};
use crate::wire::{
  Account, Folder, Label, ListQuery, Mailbox, Message, MessageQuery, Page, Part, PartKind, Thread,
  ThreadQuery,
};

/// The most characters a reading holds of a body; the whole of it stands in the answer beside the reading.
const LONGEST: usize = 4_000;

/// `mail_accounts`: the paging of the person's own account list.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(title = "mail_accounts input")]
struct AccountsAsk {
  /// The position of the last account read: the accounts after it.
  #[serde(default)]
  after: Option<i64>,
  /// The most accounts the answer holds; the whole list where none is given.
  #[serde(default)]
  limit: Option<u32>,
}

/// `mail_folders`: one account's folders, paged by position.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(title = "mail_folders input")]
struct FoldersAsk {
  /// The account to read, as `mail_accounts` names it.
  account_name: String,
  /// The position of the last folder read: the folders after it.
  #[serde(default)]
  after: Option<i64>,
  /// The most folders the answer holds; the whole list where none is given.
  #[serde(default)]
  limit: Option<u32>,
}

/// `mail_labels`: one account's labels, paged by position.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(title = "mail_labels input")]
struct LabelsAsk {
  /// The account to read, as `mail_accounts` names it.
  account_name: String,
  /// The position of the last label read: the labels after it.
  #[serde(default)]
  after: Option<i64>,
  /// The most labels the answer holds; the whole list where none is given.
  #[serde(default)]
  limit: Option<u32>,
}

/// `mail_messages`: what a page of messages reads, and where it starts.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(title = "mail_messages input")]
struct MessagesAsk {
  /// The account to read, as `mail_accounts` names it.
  account_name: String,
  /// The folder to read; the inbox where neither it, `q` nor `labelId` is given.
  #[serde(default)]
  folder_name: Option<String>,
  /// The search box's words: `from:`, `to:`, `subject:`, `label:`, `in:` (a folder, or `spam`, `trash`,
  /// `sent`, `drafts`, `starred`), `is:unread`, `is:starred`, `has:attachment`, `before:` and `after:` with a
  /// date such as `2026-10-01`, and plain words of the text.
  #[serde(default)]
  q: Option<String>,
  /// One label's messages, by the id `mail_labels` gives.
  #[serde(default)]
  label_id: Option<String>,
  /// A message's `at`: the messages older than it.
  #[serde(default)]
  before: Option<i64>,
  /// A message's `at`: the messages newer than it, the oldest of them.
  #[serde(default)]
  after: Option<i64>,
  /// 1 to 100; 50 where none is given.
  #[serde(default)]
  limit: Option<u32>,
}

/// `mail_message`: one message, with its bodies.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(title = "mail_message input")]
struct MessageAsk {
  /// The account to read, as `mail_accounts` names it.
  account_name: String,
  /// The message's id, as `mail_messages` gives it. An id names a message in one folder only: a move gives a
  /// new one.
  message_id: String,
  /// Whether the answer keeps the message's HTML body beside its text. Left out or false, a message holding a
  /// text is answered with `html` null, and one holding HTML alone keeps it; ask where the formatting of the
  /// message matters.
  #[serde(default)]
  html: bool,
}

/// `mail_thread`: one conversation, with every message's bodies.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(title = "mail_thread input")]
struct ThreadAsk {
  /// The account to read, as `mail_accounts` names it.
  account_name: String,
  /// The conversation's id, as `mail_messages` gives it.
  thread_id: String,
  /// The folder the conversation was opened from, read beside the inbox and the sent folders.
  #[serde(default)]
  folder_name: Option<String>,
  /// Whether every message of the answer keeps its HTML body beside its text. Left out or false, a message
  /// holding a text is answered with `html` null, and one holding HTML alone keeps it; ask where the formatting
  /// of a message matters.
  #[serde(default)]
  html: bool,
}

/// `mail_accounts`: `GET /accounts`, the person's own accounts.
struct ReadAccounts;

impl Entry for ReadAccounts {
  const NAME: &'static str = "mail_accounts";

  fn schemas(&self) -> Schemas {
    schemas_of::<AccountsAsk, Page<Account>>()
  }

  async fn answer(&self, call: Calling) -> Result<Answer, String> {
    let ask: AccountsAsk = call.ask()?;
    let query = ListQuery {
      after: ask.after,
      limit: ask.limit,
    };
    let page = call.mail().accounts(&query).await.map_err(refused)?;
    let lines = page
      .items
      .iter()
      .map(|account| {
        let reached =
          if account.reachable { String::new() } else { ", the server did not answer".to_owned() };

        format!("{} {}: {} unread{}", account.name, account.address, account.unread_count, reached)
      })
      .collect();

    Ok(Answer::reading(
      paged(lines, &page, |account| format!("after set to {}", account.position)),
      written(&page)?,
    ))
  }
}

/// `mail_folders`: `GET /accounts/{accountName}/folders`.
struct ReadFolders;

impl Entry for ReadFolders {
  const NAME: &'static str = "mail_folders";

  fn schemas(&self) -> Schemas {
    schemas_of::<FoldersAsk, Page<Folder>>()
  }

  async fn answer(&self, call: Calling) -> Result<Answer, String> {
    let ask: FoldersAsk = call.ask()?;
    let query = ListQuery {
      after: ask.after,
      limit: ask.limit,
    };
    let page = call.mail().folders(&ask.account_name, &query).await.map_err(refused)?;
    let lines = page
      .items
      .iter()
      .map(|folder| {
        let role = folder.role.map(|role| format!(" [{}]", role.name())).unwrap_or_default();

        format!("{}{}: {} unread of {}", folder.name, role, folder.unread_count, folder.total_count)
      })
      .collect();

    Ok(Answer::reading(
      paged(lines, &page, |folder| format!("after set to {}", folder.position)),
      written(&page)?,
    ))
  }
}

/// `mail_labels`: `GET /accounts/{accountName}/labels`.
struct ReadLabels;

impl Entry for ReadLabels {
  const NAME: &'static str = "mail_labels";

  fn schemas(&self) -> Schemas {
    schemas_of::<LabelsAsk, Page<Label>>()
  }

  async fn answer(&self, call: Calling) -> Result<Answer, String> {
    let ask: LabelsAsk = call.ask()?;
    let query = ListQuery {
      after: ask.after,
      limit: ask.limit,
    };
    let page = call.mail().labels(&ask.account_name, &query).await.map_err(refused)?;
    let lines = page
      .items
      .iter()
      .map(|label| format!("{} {} {}", label.id, label.name, label.colour))
      .collect();

    Ok(Answer::reading(
      paged(lines, &page, |label| format!("after set to {}", label.position)),
      written(&page)?,
    ))
  }
}

/// `mail_messages`: `GET /accounts/{accountName}/messages`, a page of messages, bodies left out.
struct ReadMessages;

impl Entry for ReadMessages {
  const NAME: &'static str = "mail_messages";

  fn schemas(&self) -> Schemas {
    schemas_of::<MessagesAsk, Page<Message>>()
  }

  async fn answer(&self, call: Calling) -> Result<Answer, String> {
    let ask: MessagesAsk = call.ask()?;
    let query = MessageQuery {
      folder_name: ask.folder_name,
      q: ask.q,
      label_id: ask.label_id,
      before: ask.before,
      after: ask.after,
      limit: ask.limit,
    };
    let zone = call.zone();
    let page = call.mail().messages(&ask.account_name, &query).await.map_err(refused)?;
    let lines = page.items.iter().map(|message| heading(message, zone)).collect();

    Ok(Answer::reading(
      paged(lines, &page, |message| format!("before set to {}", message.at)),
      written(&page)?,
    ))
  }
}

/// `mail_message`: `GET /accounts/{accountName}/messages/{messageId}`, one message with its bodies.
struct ReadMessage;

impl Entry for ReadMessage {
  const NAME: &'static str = "mail_message";

  fn schemas(&self) -> Schemas {
    schemas_of::<MessageAsk, Message>()
  }

  async fn answer(&self, call: Calling) -> Result<Answer, String> {
    let ask: MessageAsk = call.ask()?;
    let zone = call.zone();
    let mut message = call.mail().message(&ask.account_name, &ask.message_id).await.map_err(refused)?;
    keep_html(&mut message, ask.html);

    Ok(Answer::reading(whole(&message, zone), written(&message)?))
  }
}

/// `mail_thread`: `GET /accounts/{accountName}/threads/{threadId}`, one conversation, oldest first.
struct ReadThread;

impl Entry for ReadThread {
  const NAME: &'static str = "mail_thread";

  fn schemas(&self) -> Schemas {
    schemas_of::<ThreadAsk, Thread>()
  }

  async fn answer(&self, call: Calling) -> Result<Answer, String> {
    let ask: ThreadAsk = call.ask()?;
    let query = ThreadQuery {
      folder_name: ask.folder_name,
    };
    let zone = call.zone();
    let mut thread =
      call.mail().thread(&ask.account_name, &ask.thread_id, &query).await.map_err(refused)?;
    thread.messages.iter_mut().for_each(|message| keep_html(message, ask.html));
    let head = format!("{} messages of \"{}\", oldest first.", thread.messages.len(), thread.subject);
    let lines = std::iter::once(head).chain(
      thread
        .messages
        .iter()
        .flat_map(|message| whole(message, zone).into_iter().chain(std::iter::once(String::new()))),
    );

    Ok(Answer::reading(lines.collect::<Vec<_>>(), written(&thread)?))
  }
}

/// `mail_sent`: the mail the person sent on one day, read on their own machine (`docs/mail.md`, 「A person's
/// sent mail, read on their own machine」).
struct ReadSentDay;

impl Entry for ReadSentDay {
  const NAME: &'static str = "mail_sent";

  fn schemas(&self) -> Schemas {
    schemas_of::<SentMailAsk, SentMail>()
  }

  async fn answer(&self, call: Calling) -> Result<Answer, String> {
    let ask: SentMailAsk = call.ask()?;
    let zone = call.zone();
    let sent = read(call.settings(), call.account(), &ask, call.now()).await?;
    let head = format!(
      "{} messages sent on {}, read from {} on {}.",
      sent.messages.len(),
      sent.day,
      sent.road,
      sent.node
    );
    let lines = std::iter::once(head).chain(sent.messages.iter().map(|message| sent_line(message, zone)));

    Ok(Answer::reading(lines.collect::<Vec<_>>(), written(&sent)?))
  }
}

crate::tool_entry!(ReadAccounts);
crate::tool_entry!(ReadFolders);
crate::tool_entry!(ReadLabels);
crate::tool_entry!(ReadMessages);
crate::tool_entry!(ReadMessage);
crate::tool_entry!(ReadThread);
crate::tool_entry!(ReadSentDay);

/// The answer as a program reads it, beside the lines a person reads.
fn written<T: serde::Serialize>(answer: &T) -> Result<Value, String> {
  serde_json::to_value(answer).map_err(|why| format!("the answer does not read: {why}"))
}

/// A page's lines, with the step a reader takes for what stands past them where more does: `step` names the
/// argument to give and the cursor to give it.
fn paged<T>(lines: Vec<String>, page: &Page<T>, step: impl Fn(&T) -> String) -> Vec<String> {
  match (page.more, page.items.last()) {
    (true, Some(last)) => {
      let mut lines = lines;

      lines.push(format!("More stand behind these: ask again with {}.", step(last)));

      lines
    }
    _ => lines,
  }
}

/// A message's HTML body stands in the answer where the call asked for it, or where HTML is the only body the
/// message holds. The service's route is answered unchanged: the entry leaves the HTML out of what it answers.
fn keep_html(message: &mut Message, asked: bool) {
  if !asked && message.text.is_some() {
    message.html = None;
  }
}

/// One message as a page's line: when it reached its folder, who sent it, its subject, what it carries, and the
/// two ids that open it. The body stands in the answer of `mail_message` alone.
fn heading(message: &Message, zone: Tz) -> String {
  let marks = [
    (!message.flags.iter().any(|flag| flag == "\\Seen")).then_some("unread"),
    message
      .parts
      .iter()
      .any(|part| part.kind == PartKind::Attachment)
      .then_some("attachment"),
  ]
  .into_iter()
  .flatten()
  .collect::<Vec<_>>()
  .join(", ");

  let line = format!(
    "{}  {}/{}  {}  from {}  id: {}  thread: {}",
    at(message.at, zone),
    message.account_name,
    message.folder_name,
    message.subject,
    message.from.as_ref().map(mailbox).unwrap_or_default(),
    message.id,
    message.thread_id
  );

  if marks.is_empty() { line } else { format!("{line}  [{marks}]") }
}

/// One message as a person reads it: its heads, its parts and its body.
fn whole(message: &Message, zone: Tz) -> Vec<String> {
  let mut lines = vec![
    format!("id: {}  thread: {}", message.id, message.thread_id),
    format!("account: {}  folder: {}", message.account_name, message.folder_name),
    format!("at: {}", at(message.at, zone)),
    format!("subject: {}", message.subject),
  ];

  if let Some(from) = message.from.as_ref().map(mailbox) {
    lines.push(format!("from: {from}"));
  }
  for (head, boxes) in [
    ("to", &message.to),
    ("cc", &message.cc),
    ("bcc", &message.bcc),
    ("replyTo", &message.reply_to),
  ] {
    if !boxes.is_empty() {
      lines.push(format!("{head}: {}", boxes.iter().map(mailbox).collect::<Vec<_>>().join(", ")));
    }
  }
  if !message.flags.is_empty() {
    lines.push(format!("flags: {}", message.flags.join(", ")));
  }
  if !message.label_ids.is_empty() {
    lines.push(format!("labels: {}", message.label_ids.join(", ")));
  }
  if !message.parts.is_empty() {
    lines.push(format!("parts: {}", message.parts.iter().map(part).collect::<Vec<_>>().join("; ")));
  }
  lines.push(String::new());
  lines.push(match (message.text.as_deref(), message.html.as_deref()) {
    (Some(body), _) => shortened(body),
    (None, Some(body)) => format!("the body is HTML:\n{}", shortened(body)),
    (None, None) => "no body".to_owned(),
  });

  lines
}

/// One part of a message as a line writes it.
fn part(part: &Part) -> String {
  let named = part.file_name.as_deref().map_or_else(String::new, |name| format!(" {name}"));

  format!("{} {}{} ({} bytes)", part.part_id, kind(part.kind), named, part.size)
}

/// What a part is, in the word the answer gives it.
fn kind(kind: PartKind) -> &'static str {
  match kind {
    PartKind::Text => "text",
    PartKind::Html => "html",
    PartKind::Attachment => "attachment",
    PartKind::Inline => "inline",
  }
}

/// A body, held to what reads at once; the whole of it stands beside the reading.
fn shortened(body: &str) -> String {
  if body.chars().count() <= LONGEST {
    return body.to_owned();
  }
  let cut: String = body.chars().take(LONGEST).collect();

  format!("{cut}\n(the body is cut short here; its whole stands in the answer)")
}

/// One message sent as a line: its time, its subject and its recipients by kind.
fn sent_line(message: &SentMessage, zone: Tz) -> String {
  let at = DateTime::from_timestamp_millis(message.sent_at)
    .map(|sent| sent.with_timezone(&zone).format("%H:%M").to_string())
    .unwrap_or_default();
  let to = [RecipientKind::To, RecipientKind::Cc, RecipientKind::Bcc]
    .into_iter()
    .filter_map(|kind| {
      let named: Vec<String> =
        message.recipients.iter().filter(|one| one.kind == kind).map(sent_recipient).collect();

      (!named.is_empty()).then(|| format!("{kind}: {}", named.join(", ")))
    })
    .collect::<Vec<_>>()
    .join("; ");

  format!("{at} {} ({to})", message.subject)
}

/// A recipient of a sent message: the name and the address in angle brackets, either alone where the other is
/// missing.
fn sent_recipient(recipient: &Recipient) -> String {
  match (recipient.name.trim(), recipient.address.as_deref()) {
    ("", Some(address)) => address.to_owned(),
    (name, Some(address)) if name != address => format!("{name} <{address}>"),
    (name, _) => name.to_owned(),
  }
}

/// A mailbox: the name and the address in angle brackets, the address alone where no name is given.
fn mailbox(box_: &Mailbox) -> String {
  match box_.name.as_deref().map(str::trim) {
    Some(name) if !name.is_empty() => format!("{name} <{}>", box_.address),
    _ => box_.address.clone(),
  }
}

/// A moment as a line writes it, in the zone the service's words keep time in.
fn at(at: i64, zone: Tz) -> String {
  DateTime::from_timestamp_millis(at)
    .map(|moment| moment.with_timezone(&zone).format("%Y-%m-%d %H:%M").to_string())
    .unwrap_or_default()
}
