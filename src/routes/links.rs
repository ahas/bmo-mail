//! A link's mail servers as the organisation screen changes them (`docs/api.md`, 「Links」): the routes the console
//! bundle's tab calls, open to a person whatever console section they hold. The delegation chain judges who reads a
//! link and who changes it, each call made in the person's name.

use axum::http::{Method, StatusCode};
use axum::response::Response;

use crate::http::{Answer, Call, Guard, Operation, Refused, Route, answer, nothing, schema};
use crate::routes::servers::{change_named, create, member, named_server, remove_named, test};
use crate::servers::{MailServer, chain_link};
use crate::wire::{
  LinkView, NewDelegation, NewServer, NewServerTest, Server, ServerHolder, ServerPatch, ServerTest,
};

const LINK: (&str, &str) = ("link", "The chain's link, `platform` or `unit:<id>`.");
const SERVER: (&str, &str) = ("serverId", "The server's id.");

async fn named_link(call: &mut Call) -> Result<String, Refused> {
  chain_link(&call.key("link").await?)
    .ok_or_else(|| Refused::bad_request("a link is platform or unit:<id>"))
}

/// The server the path names, held by the link it names, with whether the owner may change it.
async fn linked_server(call: &mut Call) -> Result<(String, MailServer, bool), Refused> {
  let link = named_link(call).await?;
  let (owner, server, may_change) = named_server(call).await?;

  if server.holder == link {
    Ok((owner, server, may_change))
  } else {
    Err(Refused::not_found("no server of that link has that id"))
  }
}

/// `GET /links/{link}`.
pub struct ReadLink;

impl Route for ReadLink {
  const METHOD: Method = Method::GET;
  const PATH: &'static str = "/links/{link}";
  const OPERATION: Operation = Operation {
    id: "readLinksByLink",
    summary: "A link's servers, and how the link stands to the owner on the delegation chain.",
    tag: "links",
    keys: &[LINK],
    query: None,
    body: None,
    status: 200,
    answer: Answer::Json(schema::<LinkView>),
    codes: &["forbidden", "not-found", "not-ready", "upstream-failed"],
    guard: Guard::Screen,
  };

  async fn answer(&self, mut call: Call) -> Result<Response, Refused> {
    let link = named_link(&mut call).await?;
    let owner = call.owner()?;
    let standing = call.standing();
    let stands = standing.organisation.standing_of(&link, &owner).await?;
    let mut servers: Vec<Server> = Vec::new();

    for server in standing.servers.held_by(std::slice::from_ref(&link), None).await? {
      let holder = ServerHolder {
        link: link.clone(),
        name: None,
      };

      servers.push(member(standing, &server, holder, stands.writable).await?);
    }

    Ok(answer(
      StatusCode::OK,
      &LinkView {
        delegation: stands.delegation,
        writable: stands.writable,
        locked_by: stands.locked_by,
        locker_name: stands.locker_name,
        servers,
      },
    ))
  }
}

crate::route!(ReadLink);

/// `PUT /links/{link}/delegation`.
pub struct WriteLinkDelegation;

impl Route for WriteLinkDelegation {
  const METHOD: Method = Method::PUT;
  const PATH: &'static str = "/links/{link}/delegation";
  const OPERATION: Operation = Operation {
    id: "writeLinksDelegation",
    summary: "Write what the units below a link may do with its servers.",
    tag: "links",
    keys: &[LINK],
    query: None,
    body: Some(schema::<NewDelegation>),
    status: 204,
    answer: Answer::Nothing,
    codes: &["forbidden", "locked", "not-found", "not-ready", "upstream-failed"],
    guard: Guard::Screen,
  };

  async fn answer(&self, mut call: Call) -> Result<Response, Refused> {
    let link = named_link(&mut call).await?;
    let owner = call.owner()?;
    let new: NewDelegation = call.body().await?;

    call.standing().organisation.delegate(&link, &owner, &new.delegation).await?;

    Ok(nothing())
  }
}

crate::route!(WriteLinkDelegation);

/// `POST /links/{link}/servers`.
pub struct CreateLinkServer;

impl Route for CreateLinkServer {
  const METHOD: Method = Method::POST;
  const PATH: &'static str = "/links/{link}/servers";
  const OPERATION: Operation = Operation {
    id: "createLinksServers",
    summary: "Keep a server of a link the owner may write; the path names the link.",
    tag: "links",
    keys: &[LINK],
    query: None,
    body: Some(schema::<NewServer>),
    status: 201,
    answer: Answer::Json(schema::<Server>),
    codes: &["forbidden", "locked", "not-found", "not-ready", "upstream-failed"],
    guard: Guard::Screen,
  };

  async fn answer(&self, mut call: Call) -> Result<Response, Refused> {
    let link = named_link(&mut call).await?;
    let owner = call.owner()?;
    let mut new: NewServer = call.body().await?;

    new.link = Some(link);

    create(call.standing(), &owner, new).await
  }
}

crate::route!(CreateLinkServer);

/// `PATCH /links/{link}/servers/{serverId}`.
pub struct ChangeLinkServer;

impl Route for ChangeLinkServer {
  const METHOD: Method = Method::PATCH;
  const PATH: &'static str = "/links/{link}/servers/{serverId}";
  const OPERATION: Operation = Operation {
    id: "changeLinksServersByServerId",
    summary: "Change a link's server; its protocol stays.",
    tag: "links",
    keys: &[LINK, SERVER],
    query: None,
    body: Some(schema::<ServerPatch>),
    status: 200,
    answer: Answer::Json(schema::<Server>),
    codes: &["not-found", "forbidden", "locked", "upstream-failed"],
    guard: Guard::Screen,
  };

  async fn answer(&self, mut call: Call) -> Result<Response, Refused> {
    let patch: ServerPatch = call.body().await?;
    let (owner, server, may_change) = linked_server(&mut call).await?;

    change_named(call.standing(), &owner, &server, may_change, patch).await
  }
}

crate::route!(ChangeLinkServer);

/// `DELETE /links/{link}/servers/{serverId}`.
pub struct DeleteLinkServer;

impl Route for DeleteLinkServer {
  const METHOD: Method = Method::DELETE;
  const PATH: &'static str = "/links/{link}/servers/{serverId}";
  const OPERATION: Operation = Operation {
    id: "deleteLinksServersByServerId",
    summary: "Remove a link's server no account stands on.",
    tag: "links",
    keys: &[LINK, SERVER],
    query: None,
    body: None,
    status: 204,
    answer: Answer::Nothing,
    codes: &["not-found", "forbidden", "locked", "server-in-use", "upstream-failed"],
    guard: Guard::Screen,
  };

  async fn answer(&self, mut call: Call) -> Result<Response, Refused> {
    let (owner, server, may_change) = linked_server(&mut call).await?;

    remove_named(call.standing(), &owner, &server, may_change).await
  }
}

crate::route!(DeleteLinkServer);

/// `POST /links/{link}/server-tests`: a test of a form's fields or of a server of the link, for whoever writes it.
pub struct CreateLinkServerTest;

impl Route for CreateLinkServerTest {
  const METHOD: Method = Method::POST;
  const PATH: &'static str = "/links/{link}/server-tests";
  const OPERATION: Operation = Operation {
    id: "createLinksServerTests",
    summary: "Test a connection to a server of a link the owner may write.",
    tag: "links",
    keys: &[LINK],
    query: None,
    body: Some(schema::<NewServerTest>),
    status: 200,
    answer: Answer::Json(schema::<ServerTest>),
    codes: &["forbidden", "not-found", "upstream-failed"],
    guard: Guard::Screen,
  };

  async fn answer(&self, mut call: Call) -> Result<Response, Refused> {
    let link = named_link(&mut call).await?;
    let owner = call.owner()?;
    let asked: NewServerTest = call.body().await?;
    let standing = call.standing();

    if !standing.organisation.writable(&link, &owner).await? {
      return Err(Refused::forbidden("the owner may not change the link's servers"));
    }

    if let Some(id) = asked.server_id {
      let held = standing.servers.get(id).await?;

      if held.is_none_or(|server| server.holder != link) {
        return Err(Refused::not_found("no server of that link has that id"));
      }
    }

    test(standing, &owner, asked).await
  }
}

crate::route!(CreateLinkServerTest);
