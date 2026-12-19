# From 25 to 100, and from Level 1 to Level 5

Every scan is from 19 December 2026 (UTC), with Cloudflare's [Is Your Site Agent-Ready?](https://isitagentready.com/) scanner. [Every round and all 24 checks side by side](scan-comparison.xlsx).

## First round: 25 to 92

We added Markdown pages, guides, a search, catalogs, a skill and a public MCP server. The screenshots replay the saved scan data in the scanner's own page, so the pictures were taken later than the scans.

| Site | Before, Level 1 | After, Level 4 |
| --- | --- | --- |
| rustanything.ai | [![rustanything.ai at 25](first-round/rustanything.ai-before.png)](first-round/rustanything.ai-before.json) | [![rustanything.ai at 92](first-round/rustanything.ai-after.png)](first-round/rustanything.ai-after.json) |
| erkamyaman.dev | [![erkamyaman.dev at 25](first-round/erkamyaman.dev-before.png)](first-round/erkamyaman.dev-before.json) | [![erkamyaman.dev at 92](first-round/erkamyaman.dev-after.png)](first-round/erkamyaman.dev-after.json) |

Click a picture for its scan data.

## Second round: 92 to 100

Six DNS records per domain tell agents where the catalog and the MCP server are. The [records, the reasons and how to undo them](../references/release.md#dns-discovery-for-the-two-sites) are in the release guide. These are screenshots of the live scanner page.

| Site | Before | After |
| --- | --- | --- |
| rustanything.ai | [![rustanything.ai at 92](dns-aid/rustanything.ai-before.jpg)](dns-aid/rustanything.ai-before.json) | [![rustanything.ai at 100](dns-aid/rustanything.ai-after.jpg)](dns-aid/rustanything.ai-after.json) |
| erkamyaman.dev | [![erkamyaman.dev at 92](dns-aid/erkamyaman.dev-before.jpg)](dns-aid/erkamyaman.dev-before.json) | [![erkamyaman.dev at 100](dns-aid/erkamyaman.dev-after.jpg)](dns-aid/erkamyaman.dev-after.json) |

## Third round: Level 4 to Level 5

The scanner page leaves out the A2A check by default. With it on, both sites had 92 and Level 4. We added an agent that answers over A2A 1.0, and an optional sign-up without personal data. These are screenshots of the live scanner page with the A2A check on.

| Site | Before, Level 4 | After, Level 5 |
| --- | --- | --- |
| rustanything.ai | [![rustanything.ai at 92](level-5/rustanything.ai-before.jpg)](level-5/rustanything.ai-before.json) | [![rustanything.ai at 100](level-5/rustanything.ai-after.jpg)](level-5/rustanything.ai-after.json) |
| erkamyaman.dev | [![erkamyaman.dev at 92](level-5/erkamyaman.dev-before.jpg)](level-5/erkamyaman.dev-before.json) | [![erkamyaman.dev at 100](level-5/erkamyaman.dev-after.jpg)](level-5/erkamyaman.dev-after.json) |

A score does not show that an agent works, so we also ran `audit --level 5 --dns --active` on both live sites. All 20 steps passed, including a second caller who could not read or cancel the first one's task: [rustanything.ai](level-5/rustanything.ai-audit.json), [erkamyaman.dev](level-5/erkamyaman.dev-audit.json).

## What changed for an agent

| On erkamyaman.dev | Before | After |
| --- | --- | --- |
| Talks as Markdown | [![A 404 page](pages/markdown-before.png)](pages/markdown-before.png) | [![Talks with recording and slide links](pages/markdown-after.png)](pages/markdown-after.png) |
| A search for "about" | [![A 404 page](pages/search-before.png)](pages/search-before.png) | [![A result that links to the speaker page](pages/search-after.png)](pages/search-after.png) |

## What visitors see

The pages look the same as before.

| Page | Before | After |
| --- | --- | --- |
| Home | [![Home page before](pages/home-before.png)](pages/home-before.png) | [![Home page after](pages/home-after.png)](pages/home-after.png) |
| Talks | [![Talks page before](pages/talks-before.png)](pages/talks-before.png) | [![Talks page after](pages/talks-after.png)](pages/talks-after.png) |
