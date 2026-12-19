# Build the agent on Cloudflare

Use this after [an agent and sign-up](agent.md), when the site runs on Cloudflare. It reuses the public Rust library `site-agent` from `website/agent` in [rust-anything](https://github.com/erkamyaman/rust-anything), which holds the protocol, the sign-up, the limits and the storage. A new site adds its skills and a few settings.

## 1. Describe the site

Make a small Worker crate next to the site. Copy the folder of a working one: `website/agent/worker` in rust-anything for a Workers site.

- Pin `site-agent` to a pushed commit with `git` and `rev`. A local path builds on your computer and fails in CI.
- Fill in `Site`: the address, the name, what the agent can and cannot do, the skills, and what is worth saving.
- Give each skill the words a visitor uses, its arguments, and one source: an MCP tool, a page, or a Rust function without network access.
- Use `Kind::Note` for free text. It refuses email addresses and phone numbers.
- Test that every skill's tool exists in the MCP server, that each example question reaches its own skill, and that commands and links in the answers exist.

## 2. Prepare the account

Everything fits the free plan. Creating a paid resource needs the owner's approval.

| Needed | Why |
| --- | --- |
| D1 database and the migration | Sign-ups, token fingerprints, tasks, counters |
| Rate limit binding `LIMITER`, 30 a minute | Refuses bursts. A missing binding refuses everything |
| Secret `AGENT_SECRET`, 32 characters or more | Signs the sign-ups. Pipe it from `openssl rand -hex 32`, never print it |
| Daily cron | Deletes what has expired |
| `workers_dev` and `preview_urls` off | Keeps the site as the only way in |

## 3. Connect the site

The site forwards the nine paths in `site_agent::PATHS` to the binding `AGENT`, answers 503 when the agent fails, and leaves every other path alone.

| Site | How the agent reads the site's pages and tools |
| --- | --- |
| A Worker | Service binding `WEBSITE` |
| Cloudflare Pages | A Worker cannot bind to a Pages project. Set `WEBSITE_OVER_HTTPS` and the flag `global_fetch_strictly_public`, and it uses the site's fixed public address |

For Pages, a `wrangler.toml` replaces the settings in the dashboard. Download the live settings first, add the binding for production, and keep the rest as it was.

## 4. Publish

1. Migrations, then the agent Worker, then the secret, then the site. Use a script for the first two.
2. Note the site's current version before you publish, for the rollback.
3. Wait for the new card at the public address. Stop waiting after a few minutes and look at the build, because a refused push looks the same as a slow one.

## Mistakes we made

| What happened | What to do |
| --- | --- |
| Two checks ran at once and the site answered 429 | Run one check at a time against a live site |
| `wrangler` picked up the site's generated settings | Pass `--config` with the agent's file to every command |
| `git push origin main` sent an old local `main` | Compare `git branch --show-current` with the branch you push, and read the push output |
| Refused sign-ups still wrote to the database | Use one conditional statement for the counter, and read the total before writing |
| A per-minute limit still allowed millions of reads a day | Add a daily limit for each sign-up and for everyone |
| The page said messages are not stored, but an answer to a question was stored word for word | Read the stored rows and compare them with the privacy text |
| A save was reported although the sign-up had just ended | Check how many rows were written, not only that the statement ran |
| A patch version such as `1.0.3` was refused | Compare only the major and minor version |
