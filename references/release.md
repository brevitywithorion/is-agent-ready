# Release checks

1. Capture the baseline on a canonical page, a translated page, an index and an unknown path. Repeat requests in HTML → Markdown → HTML order. Compare direct Markdown against the advertised alternate. Test HEAD, q=0, wildcards and redirects. Check that the response body agrees with its media type.
2. Check all sitemap paths locally. Test for duplicate alternates, stale source dates, lost language, absent code fences, draft leakage and HTML error bodies served as JSON. Confirm that build/deploy tooling uses the exact verified artifact. Check both preview and production where available.
3. Verify server card parity with tools/list and compare the public skill digest to the actual served bytes. On an authorized read-only endpoint, use a real client for a positive call, a missing result and invalid input. Never execute remote JavaScript in a local test harness. Verify WebMCP with an allowed browser or exercise trusted local code with a fake registry and disclose the distinction.
4. Use semantic fixtures. For a portfolio, ask for a recording in one language and a slide deck in another. For developer tools, ask which projects were slower and which languages have only synthetic coverage. Check the cited records. Include a query with no answer.
5. Track counts of valid tool names, success, error, empty result and elapsed time. Exclude raw prompts, query strings, arguments, response bodies and identifiers from application logs. Review hosting logs separately. Distinguish notifications accepted with HTTP 202 from completed calls.
6. Run checks in CI and against production on a schedule. If a representation breaks, restore the previous verified deployment or revert the isolated change as authorized. Never roll back concurrent unrelated changes. Record the failed test and rerun it.

## Read-only production research

Run these commands from the private skill directory.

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

Expect `found` and `ok` true, no `issues` and `resolversAgree` true. `dnssecValidated` is false because neither zone has DNSSEC, and the scanner accepts that. OpenDNS returned no answer for these SVCB records in our test, while Cloudflare, Google, Quad9, AdGuard and CleanBrowsing did.

To roll back, delete only these six records in each zone. The score returns to 92 and nothing else changes. If the MCP path, the catalog path or HTTP/3 support changes, update the matching records in the same release.

## Rate limit and security headers for the two sites

Each Cloudflare zone has one active rate limiting rule, "Limit bursts from one visitor". It blocks an IP address for 10 seconds after 60 requests in 10 seconds and skips static file folders. In a test on 19 December 2026, 120 quick requests gave about 60 answers with status 200 and the rest with 429. The free plan allows one rule per zone and only this period and block time, so the rule slows a burst from one address. It does not stop a distributed attack or a slow one from using up the shared limit of 100,000 Worker requests a day.

`check.mjs` sends 45 to 48 requests. Keep it under 60, or the scheduled production check will be blocked. Do not run it with `--all` against production. To roll back, disable the rule under Security, Security rules.

Both edge servers set HSTS, `nosniff`, `X-Frame-Options`, `Referrer-Policy` and a small Content Security Policy that limits framing, the base URL and plugins. The policy does not restrict scripts, because both sites use inline scripts. Browsers remember HSTS for a year, so only publish it while HTTPS stays on.
