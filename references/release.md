# Release checks

Start with `is-agent-ready audit URL --level 5 --dns`, then go through the list.

1. Capture the baseline on a canonical page, a translated page, an index and an unknown path. Repeat requests in HTML → Markdown → HTML order. Compare direct Markdown against the advertised alternate. Test HEAD, q=0, wildcards and redirects. Check that the response body agrees with its media type.
2. Check all sitemap paths locally. Test for duplicate alternates, stale source dates, lost language, absent code fences, draft leakage and HTML error bodies served as JSON. Confirm that build/deploy tooling uses the exact verified artifact. Check both preview and production where available.
3. Verify server card parity with tools/list and compare the public skill digest to the actual served bytes. On an authorized read-only endpoint, use a real client for a positive call, a missing result and invalid input. Never execute remote JavaScript in a local test harness. Verify WebMCP with an allowed browser or exercise trusted local code with a fake registry and disclose the distinction.
4. Use semantic fixtures. For a portfolio, ask for a recording in one language and a slide deck in another. For developer tools, ask which projects were slower and which languages have only synthetic coverage. Check the cited records. Include a query with no answer.
5. Track counts of valid tool names, success, error, empty result and elapsed time. Exclude raw prompts, query strings, arguments, response bodies and identifiers from application logs. Review hosting logs separately. Distinguish notifications accepted with HTTP 202 from completed calls.
6. Run checks in CI and against production on a schedule. If a representation breaks, restore the previous verified deployment or revert the isolated change as authorized. Never roll back concurrent unrelated changes. Record the failed test and rerun it.

## Scans and screenshots

Scan only public addresses that the user owns or may test. The scan API runs every check:

```sh
curl -s -X POST https://isitagentready.com/api/scan -H 'Content-Type: application/json' -d '{"url":"https://example.com"}' > after.json
```

Read `level` and `levelName` from it. It has no score, so read the score from the page. There, open "Customize scan" and turn on "A2A Agent Card", which is off by default. Without it a site can show 100 and Level 5 with no agent.

- Take a picture of the live page before and after, with the address in view. Never edit, rebuild or replay a page for a picture. When a picture does come from saved data, say so beside it.
- Keep every earlier round in the results and the workbook, with UTC times.
- Check evidence files for tokens before you commit them.
- `optional` and `neutral` checks can stay unmet. Name them in the report.

## Read-only production research

Run these commands from the skill directory.

```sh
cargo run --locked --quiet -- https://erkamyaman.dev /talks/ --research
cargo run --locked --quiet -- https://rustanything.ai /docs/concepts/gate --research
```

Compare the UTC date with each event date. Report an empty upcoming list as “no published upcoming appearance”. Keep each recording and slide deck attached to its own event. For GitHub evidence, cite the returned repository or release URL and checkedAt. Label fallbacks as saved observations. Keep a published release distinct from documentation on the default branch.

## DNS discovery for the two sites

Published on 19 December 2026 in both zones, DNS only, automatic TTL. `DOMAIN` is the zone. These six records moved both sites from 12 to 13 of 13 scored checks.

| Name | Type | Content |
| --- | --- | --- |
| `_index._agents` | SVCB | `1 DOMAIN. alpn="h3,h2" port=443` |
| `_index._agents` | TXT | `"well-known=ai-catalog.json"` |
| `public-mcp` | SVCB | `1 DOMAIN. alpn="h3,h2" port=443` |
| `public-mcp` | TXT | `"proto=mcp" "path=/mcp"` |
| `_mcp._agents` | SVCB | `0 public-mcp.DOMAIN.` |
| `_entries._agents` | SVCB | `1 DOMAIN. alpn="h3,h2" port=443` |

Three choices follow draft-mozleywilliams-dawn-dnsaid-00 and the ARD specification:

- `alpn` lists HTTP versions only. The draft does not allow agent protocol names such as `mcp` there, so the protocol and path are TXT hints at the agent's own name.
- `_mcp._agents` is an alias to `public-mcp`, because entries under `_agents` must point to the agent's own name. `mcp.rustanything.ai` is a different server and is not advertised.
- The catalog uses `_entries._agents` from the ARD specification and not a `_catalog._agents` TXT record.

Before changing these records, list the zone and confirm that the names are free. Import the files in `docs/dns-aid/*.zone` with the proxy option off, or add the records by hand. Never touch existing website, mail, SSL, name server or DNSSEC records.

Verify with the CLI, then rerun [Cloudflare's scanner](https://isitagentready.com/) with every check enabled.

```sh
cargo run --locked --quiet -- https://erkamyaman.dev --dns
cargo run --locked --quiet -- https://rustanything.ai --dns
```

Compare the returned SVCB targets with the zone files. For each domain, `_index._agents`, `_entries._agents` and `public-mcp` must target the domain itself. The `_mcp._agents` alias must target `public-mcp` under that domain. Review any off-host notes before release.

Expect `found` and `ok` true, no `issues` and `resolversAgree` true. `dnssecValidated` is false because neither zone has DNSSEC, and the scanner accepts that. OpenDNS returned no answer for these SVCB records in our test, while Cloudflare, Google, Quad9, AdGuard and CleanBrowsing did.

To roll back, delete only these six records in each zone. The score returns to 92 and nothing else changes. If the MCP path, the catalog path or HTTP/3 support changes, update the matching records in the same release.

## Rate limit and security headers for the two sites

Each Cloudflare zone has one active rate limiting rule, "Limit bursts from one visitor". It blocks an IP address for 10 seconds after 60 requests in 10 seconds and skips static file folders. In a test on 19 December 2026, 120 quick requests gave about 60 answers with status 200 and the rest with 429. The free plan allows one rule per zone and only this period and block time, so the rule slows a burst from one address. It does not stop a distributed attack or a slow one from using up the shared limit of 100,000 Worker requests a day.

`check.mjs` sends 45 to 48 requests. Keep it under 60, or the scheduled production check will be blocked. Do not run it with `--all` against production. To roll back, disable the rule under Security, Security rules.

Both edge servers set HSTS, `nosniff`, `X-Frame-Options`, `Referrer-Policy` and a small Content Security Policy that limits framing, the base URL and plugins. The policy does not restrict scripts, because both sites use inline scripts. Browsers remember HSTS for a year, so only publish it while HTTPS stays on.

## The agents of the two sites

Published on 20 December 2026 (Istanbul). Each site forwards nine paths to its own Worker through the `AGENT` service binding. The Workers have no public address.

| | rustanything.ai | erkamyaman.dev |
| --- | --- | --- |
| Worker and D1 database | `rust-anything-agent` | `erkamyaman-agent` |
| Code | `website/agent` in the public rust-anything repository | `portfolio-client/agent`, on a fixed commit of the public `site-agent` library |
| Publish | `npm run deploy:agent` in `website`, then push to `main` | `npm run deploy:agent` in `portfolio-client`, then push to `main` |
| Works without sign-up | site, docs, languages, evidence, benchmarks, releases, migration plans | biography, speaker kit, events, talks, projects, contact, draft inquiry |
| Worth saving | a migration plan | a draft speaking inquiry |

Use `audit --active` on one site at a time. It and `check.mjs` together pass the burst limit of 60 requests in 10 seconds. Anonymous sign-up allows 5 an hour from one address, and each active audit uses 2.

Cost: everything is on the free plan. The daily limits in `site-agent/src/store.rs` keep the databases far below the free quota, which the whole Cloudflare account shares. Raise them only after looking at the usage.

`AGENT_SECRET` signs the sign-ups. Set a new one to end all of them at once:

```sh
openssl rand -hex 32 | npx wrangler secret put AGENT_SECRET --config agent/worker/wrangler.jsonc
```

**Roll back.** Revert the commit "Publish the agent card, auth.md and OAuth metadata" in the site's repository and push it. The site then stops offering the agent and returns to Level 4. Nothing else changes. Delete the Worker and its database only after that.

**DNS.** No new record was needed. `_index._agents` and `_entries._agents` lead to the AI catalog, and the catalog lists the agent card. A record at `_a2a._agents` would only repeat this. If a client needs it, add `public-a2a` (SVCB and TXT `"proto=a2a" "path=/a2a"`) and the alias `_a2a._agents`, the same way as for MCP, and remove those three records to undo it.

**Pro.** Paid skills are not offered over A2A. The public card does not mention them. If that changes, put the agent on the Pro host, check the customer's key on every request there, and keep anonymous sign-ups out. It needs the owner's approval first.
