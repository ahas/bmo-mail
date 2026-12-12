//! Which conversation a message belongs to (`docs/mail.md`, 「Reading」): the first message ID its
//! `References` names, else its `In-Reply-To`, else its own `Message-ID`. Every reply a conforming mailer
//! writes carries the first message of the conversation first in `References`, so this names the
//! conversation's opening message without asking the server to thread anything.

/// A message ID as a key: in angle brackets and in lower case.
pub fn id_key(id: &str) -> String {
  format!("<{}>", id.trim().trim_start_matches('<').trim_end_matches('>').to_lowercase())
}

/// The conversation key, or none for a message that carries no message ID at all; such a message is a
/// conversation of its own, which the caller names by its place.
pub fn conversation_key(
  message_id: Option<&str>,
  in_reply_to: &[String],
  references: &[String],
) -> Option<String> {
  references
    .first()
    .or(in_reply_to.first())
    .map(String::as_str)
    .or(message_id)
    .map(id_key)
}
