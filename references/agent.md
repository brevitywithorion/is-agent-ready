# An agent and sign-up (Level 5)

Build this when the site has something an agent should save and come back to. Without that, public pages and MCP tools are enough, and a lower level is the honest answer.

## Decide

1. Write down one task that needs saving, in a visitor's words. For a documentation site: "plan my migration and let me continue it tomorrow". For a speaker: "prepare my speaking inquiry and let me finish it later".
2. Choose the skills. Each one answers from a page, a file or an MCP tool the site already has. One implementation, many channels.
3. Split the skills into public, saved and premium. Public skills need no sign-up. Premium ones run on a separate host with their own key check on every request. The public card may say that premium exists and how to sign in, and nothing else about it.
4. Choose the sign-up. Start with `anonymous`, which needs no person and no personal data. Add `service_auth` or `identity_assertion` only with a working claim page or a trusted issuer.

## Build

**Agent card** at `/.well-known/agent-card.json`, A2A 1.0.

- Use the field names of `specification/a2a.proto`. Older cards have `url` and `preferredTransport` at the top level, which 1.0 does not.
- Set `streaming`, `pushNotifications` and `extendedAgentCard` to what is implemented and tested.
- List the card in the AI catalog, the API catalog, `llms.txt` and the home page's `Link` header.

**Agent endpoint** (JSON-RPC binding).

- Without a token, answer with a `Message` and store nothing. With a token, save a `Task` and support `GetTask`, `ListTasks` and `CancelTask`.
- Ask for missing details with `TASK_STATE_INPUT_REQUIRED`, and let the next message continue the task by `taskId`.
- Answer an unknown task and another caller's task the same way: `-32001`.
- Choose skills with fixed rules. Text from a caller never becomes a URL, a command or an instruction.

**Sign-up**: `/auth.md`, `/.well-known/oauth-protected-resource`, and `agent_auth` in `/.well-known/oauth-authorization-server`.

- The order is: sign up, trade the `identity_assertion` for a short access token, use it, revoke it.
- Use a maintained JWT library and allow one algorithm. Check the type, issuer, audience and expiry, and look the sign-up up in storage every time, so that revoking works at once.
- Store fingerprints of tokens, never the tokens.
- A sign-up gives the caller its own saved tasks. It never gives paid access, an account or administration.

**Limits** that a free plan needs:

| Limit | Why |
| --- | --- |
| Requests a minute from one address | Stops a burst |
| Sign-ups an hour from one address, one wider network, and in total | One IPv6 block can use up a total that has no network limit |
| Saves and tokens a day, for each sign-up and in total | Database writes have a daily quota for the whole account |
| A short page when results are included | Reading many saved results is slow |
| Size of the request, the text and the saved result | Keeps each request cheap |

Use one conditional statement for a counter, so that a refused request writes nothing. Refuse when the limiter itself fails.

## Test

Test each of these, and add a case for every problem you find:

- A question, a named skill, a missing detail, a continued task, a list, a cancel and a sign-out.
- A changed, expired, revoked, foreign or wrongly signed credential, and a token with too little scope.
- A second caller who tries to read, list, continue and cancel the first caller's task.
- Two requests at the same moment, and a sign-out while a save is running. A save that did not happen must not be reported as saved.
- Broken JSON, a large body, an unknown version, an unknown method, a file or link part, and a foreign `Origin`.
- The stored rows. Read them and compare them with what the privacy page says.

Then use something you did not write: check real answers against the official `a2a.proto`, and call the agent with another client. Finish with the active audit on the deployed site:

```sh
is-agent-ready audit https://example.com --active --authorized example.com
```

It signs up twice, saves one task, checks that the second sign-up cannot see it, and deletes both.

Check the dependencies against a vulnerability database, such as [OSV](https://osv.dev/), and tell the user about packages that are no longer maintained.

## Publish

1. Deploy the agent first: storage, migrations, secret, then the service. A site that binds to a missing service may fail to deploy.
2. Check that the service has no public address of its own, so that nobody can go around the site.
3. Deploy the site, then run the checks in [release.md](release.md).
4. Update the privacy page in the same release, with what is stored, why, and for how long, including backups.

To undo it, remove the agent from the catalogs, the card and the metadata together, and deploy the site. Then remove the service. A card without an agent is worse than no card.

## Sources

- https://github.com/a2aproject/A2A/blob/main/specification/a2a.proto
- https://a2a-protocol.org/latest/specification/
- https://workos.com/auth-md
- https://www.rfc-editor.org/rfc/rfc8414 and https://www.rfc-editor.org/rfc/rfc9728
