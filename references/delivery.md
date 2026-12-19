# Delivery and tools

## Choose the authority for each fact

Use the public sitemap or published route manifest as the page allowlist. Keep drafts, noindex pages, admin routes and private user state out of every index. Prefer a published content collection. For prerendered HTML, convert the main fragment after templating. For docs, resolve the same includes and translations used by the site. Preserve examples, warnings, dates, language, stable IDs, media links and source URLs.

Distinguish an event from a recording. Keep the language, date, slides, code and video on the correct occurrence. Report no published bookings when there are none. Never infer availability. For technical docs preserve versions, sample scope, failures, slower results and fixture-only status. A benchmark needs its workload and a link to the complete evidence.

Rebuild the short guide, full corpus, JSON data, Markdown and discovery documents on each publish. For external data, use fixed public sources, explicit freshness timestamps and bounded timeouts. Preserve the last valid snapshot when imports fail and distinguish unknown counts from zero. Deduplicate by stable source ID. Keep historical numbers separate from current snapshots.

## Serve the representations

- Default to HTML on wildcard and tied preferences. Respect explicit Markdown preference, including quality weights and exclusions. Offer stable Markdown links and point back to canonical HTML for citation.
- Return Vary: Accept and correct Content-Type. Ensure CDN keys distinguish variants or prevent shared caching of negotiated responses. Keep normal redirects, CSP, cookies, HEAD and 404 behavior. Remove stale validators and lengths after rewriting.
- Advertise alternates and catalogs through HTTP Link and HTML head elements. Link the full and concise guides, the search template, and a public JSON index. For GET /.well-known/search?q={query}, return bounded Markdown results with citations and advertise agent:endpoint, agent:method and agent:instructions on HTML and Markdown.
- Check the owner's preferences before setting search, inference and training signals. Crawler directives communicate preferences. Protect private content with authorization.

## Make common questions callable

Share one registry of named tools with schema, description, annotations and implementation. Make filters discoverable. Validate the actual inputs, bound payloads, reject unknown fields, and keep results small. Expose stable citations and dates, empty results, and meaningful errors. Avoid arbitrary shell commands, network targets and filesystem paths. Use a maintained MCP SDK when it fits. Check the target client and negotiated protocol version. For stateless Streamable HTTP validate Origin, accept JSON POST, handle initialization, notifications, listing and calls. Keep browser-specific UI actions local, reversible and explicitly requested.

Feature-detect WebMCP and preserve all normal site behavior when missing. Test both a supported browser and a fallback if allowed. A simulated registration test verifies wiring only. Publish appropriate server card, API catalog, agent resource catalog and content-reading skill with integrity digest. Do not claim unavailable identities, payment capabilities or A2A functionality. [An agent and sign-up](agent.md) covers how to build them. Only add DNS discovery when the records match real endpoints and zone edits are authorized.

## Sources to verify when implementing

- https://modelcontextprotocol.io/specification/
- https://developer.chrome.com/docs/ai/webmcp
- https://developers.cloudflare.com/ai-search/how-to/search-for-agents/
- https://www.rfc-editor.org/rfc/rfc9727
- https://schemas.agentskills.io/discovery/0.2.0/schema.json
