# bmo/mail_sent

Reads the mail your own person sent on one day, on their own PC: each message's subject, recipients and sending
time, never a body or an attachment. The person is the one your account belongs to; the PC is the node agency
binds to that account alone.

    bmo use bmo/mail_sent --json '{"day": "<YYYY-MM-DD>"}'

- `day`: the date to read, `YYYY-MM-DD`, in the service's time zone; default: today.

It reads the classic Outlook already running on the PC (attached to, never started); where that fails, Microsoft
Graph with the token the page-token service lends for the person.

## Answer

The text is a line for the day, then one line per message: `<HH:MM> <subject> (to: ...; cc: ...; bcc: ...)`.
The structured answer has `day`, `road` (`outlook` or `graph`), `node`, and `messages` in sending order, each
with `subject`, `sentAt` (epoch milliseconds) and `recipients`, each with `name`, `address` (null when the road
returned no address) and `kind` (`to`, `cc` or `bcc`).

## Refusals

An answer with `isError: true` is a refusal and its text says why.

| Refusal | What to do |
|---|---|
| `the day <day> is not a date written YYYY-MM-DD` | Call again with `day` as `YYYY-MM-DD`, or leave it out for today. |
| `The arguments are not the tool's` | Pass only `day`. |
| `the account <name> has no machine of its own` or `... is shared with other accounts` | The person has no PC of their own bound. Say so; do not retry. |
| `... acts for the owner's account, which the owner's sender is linked to none of` | Your session acts for no person's account. Say so; do not retry. |
| `neither road stood on <node>: Outlook: ...; Graph: ...` | Tell the person to sign in to the classic Outlook on their PC and leave it running, then call again. |
| `agency could not be asked`, `the receiver could not be asked`, `the account service could not be asked` | A service did not answer. Try once more; if it still fails, report the sentence. |
| A sentence starting `ERROR:` | The tool is not set up for this session. Report the sentence to the owner. |
