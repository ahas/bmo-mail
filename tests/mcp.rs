//! The tools the plugin lists, called without a service.

use bmo_mail::client::MailClient;
use bmo_mail::mcp::{ToolFailure, tools};
use serde_json::json;

#[tokio::test]
async fn a_send_without_a_revision_is_refused_before_any_route_is_asked() {
  let send = tools()
    .into_iter()
    .find(|tool| tool.name == "mail_send")
    .expect("the server lists mail_send");
  let asked = json!({ "accountName": "box", "draftId": "d1" });
  // Nothing listens there, so a call that reached for a route would answer `Client`.
  let answered = send.call(MailClient::new("http://127.0.0.1:9", "x"), asked).await;

  assert!(
    matches!(&answered, Err(ToolFailure::Arguments(why)) if why.contains("revision")),
    "{answered:?}"
  );
}
