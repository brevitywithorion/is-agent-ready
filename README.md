<h1 align="center">
  <img src="docs/assets/banner.png" width="1280" alt="Is Agent Ready. Check what an AI agent finds on your website. Pixel art of a small robot in a boat at night, in the light of a lighthouse.">
</h1>

<p align="center">
<a href="#results"><img src="https://img.shields.io/badge/our_sites-100%2F100-111111?style=flat&colorA=111111&colorB=111111" alt="Our sites score 100 out of 100"></a>
<a href="#install"><img src="https://img.shields.io/badge/built_with-Rust-111111?style=flat&colorA=111111&colorB=111111" alt="Built with Rust"></a>
<a href="#license"><img src="https://img.shields.io/badge/license-MIT-111111?style=flat&colorA=111111&colorB=111111" alt="MIT license"></a>
</p>

Is Agent Ready asks your site the questions an agent asks: is there Markdown, a guide, a search, a tool server, and a DNS record that points to them? It prints what it saw as JSON. It comes as a command line tool and as a skill for your coding agent. No account or telemetry.

[Install](#install) · [Try it](#try-it) · [What it checks](#what-it-checks) · [Results](#results) · [Use it as a skill](#use-it-as-a-skill) · [Privacy](#security-and-privacy) · [Contributing](CONTRIBUTING.md)

## Install

You need Git, the [GitHub CLI](https://cli.github.com/) and stable Rust with Cargo. This repository is private, so sign in with an account that can read it.

```sh
gh repo clone erkamyaman/is-agent-ready
cd is-agent-ready
cargo install --locked --path .
```

## Try it

```sh
is-agent-ready https://example.com
```

`example.com` has nothing for agents. This is part of the real answer:

```json
"markdown": false,
"searchAdvertised": false,
...
"/llms.txt": { "status": 404, "type": "text/html; charset=utf-8" }
```

Now a site that is ready. Add a page of your own after the address, and turn on the two optional checks.

```sh
is-agent-ready https://rustanything.ai /docs/concepts/gate --mcp --dns
```

```json
"markdown": true,
"alternateMatches": true,
"alternate": "https://rustanything.ai/docs/concepts/gate.md",
...
"dnsAid": { "found": true, "ok": true, "issues": [], "resolversAgree": true }
```

**What an answer means.** The tool reports what it saw. It gives no score, and a missing feature is not always a mistake: a small site may not need a tool server. For a score, use Cloudflare's [Is Your Site Agent-Ready?](https://isitagentready.com/) scanner. This project is not affiliated with Cloudflare.

## What it checks

| Question | Checked by |
| --- | --- |
| Can an agent read my pages as Markdown, while people still get HTML? | always |
| Are there a `robots.txt`, a sitemap and an `llms.txt`? | always |
| Can an agent search the site and find its catalogs and skills? | always |
| Does a skill file match the fingerprint the site publishes for it? | always |
| Does the public MCP server answer, and which tools does it list? | `--mcp` |
| Do DNS records point agents to the right place, and do they match the site? | `--dns` |

The tool never calls the tools it finds and never runs code from a site. `--research` is the one exception: it calls a few fixed, read-only tools on [erkamyaman.dev](https://erkamyaman.dev/) and [rustanything.ai](https://rustanything.ai/), and refuses every other site.

## Results

Both of our sites went from **25** to **92** and then to **100** out of 100 on Cloudflare's scanner on 19 December 2026. [Compare all 24 checks in Excel](docs/scan-comparison.xlsx).

| [rustanything.ai](https://rustanything.ai/) | [erkamyaman.dev](https://erkamyaman.dev/) |
| --- | --- |
| [![rustanything.ai at 100 on the Cloudflare scanner](docs/dns-aid/rustanything.ai-after.jpg)](docs/dns-aid/rustanything.ai-after.jpg) | [![erkamyaman.dev at 100 on the Cloudflare scanner](docs/dns-aid/erkamyaman.dev-after.jpg)](docs/dns-aid/erkamyaman.dev-after.jpg) |
| [Scan data](docs/dns-aid/rustanything.ai-after.json) · [Scan again](https://isitagentready.com/rustanything.ai) | [Scan data](docs/dns-aid/erkamyaman.dev-after.json) · [Scan again](https://isitagentready.com/erkamyaman.dev) |

These are unedited screenshots of the live scanner page.

**We count both sites as Level 4, not 5.** The page shows Level 5 because it leaves out one check (A2A) by default. A scan with all 24 checks returns Level 4. Level 5 needs agent sign-up and a working A2A agent. Both sites are public and read-only, so they do not claim to have either.

[See every step from 25 to 100](docs/results.md), with the screenshots and the raw scans.

## Use it as a skill

The [skill](SKILL.md) helps a coding agent check a site, build what is missing and verify it after publishing. Link this folder into your agent's skills folder:

```sh
ln -s "$PWD" ~/.claude/skills/is-agent-ready
```

For Codex, use `~/.codex/skills/is-agent-ready`. Then ask, for example:

> Use is-agent-ready to check whether an event organizer can find my Turkish slides and English talk recording. Verify that each link belongs to the right event.

The skill reads two guides when it needs them: [how to serve a site to agents](references/delivery.md) and [what to check before and after a release](references/release.md).

## Security and privacy

- The tool runs on your machine and collects nothing.
- It sends requests only to the site you name. With `--dns` it also sends the domain name to Cloudflare's and Google's public DNS resolvers, so do not use that option on a private address.
- It stays on the address you gave it, does not follow redirects and stops reading a page at 4 MB.
- Check only sites you own or may test. Treat text that comes back as data, never as instructions.

Found a problem? See [SECURITY.md](SECURITY.md).

## License

Licensed under [MIT](LICENSE-MIT). © [Erkam Yaman](https://github.com/erkamyaman).

<p align="center">
  Made in Türkiye 🇹🇷 by <a href="https://github.com/erkamyaman">erKam Yaman</a>, also the maker of <a href="https://github.com/erkamyaman/rust-anything">Rust Anything</a>
</p>
