# Serve a static site to agents with nginx or Apache

Use this when the site is plain files on nginx or Apache, with no backend and no Cloudflare. The server hands out a prebuilt Markdown file when a client asks for `text/markdown`, and the normal HTML otherwise. It covers the Markdown checks of the scanner. [Delivery and tools](delivery.md) states the rules behind it.

## Choose a setup

For a generated homepage bundle with `agent-home.md`, follow the
[static preview guide](static-preview.md). The manual examples below use
`index.md` beside each HTML page. Choose one setup per site.

## What you need

- A Markdown file next to each page's HTML, made by the site's build: `about/index.html` and `about/index.md`, `index.html` and `index.md`. Any generator works. Convert the main content after templating, as [delivery and tools](delivery.md) describes. Do not convert at request time.
- A `robots.txt` with a `Sitemap:` line and a `Content-Signal:` line. The owner chooses the values. [contentsignals.org](https://contentsignals.org/) defines the syntax: a comma separated list of `ai-train`, `search` and `ai-input`, each `yes` or `no`.

```
User-agent: *
Content-Signal: ai-train=no, search=yes, ai-input=yes
Allow: /

Sitemap: https://example.com/sitemap.xml
```

The values above are an example. Use the same values in the `Content-Signal` header below.

For repeated media ranges, the first occurrence determines the weight.

## nginx

Save this as `/etc/nginx/conf.d/agents.conf`, or merge it into your `http` block. Change `listen`, `root` and add your `server_name`. Then run `nginx -t` and reload.

```nginx
types {
    text/markdown md;
}

# The Markdown file for this URL: /about/ and /about/index.html -> /about/index.md
map "$want_md:$uri" $md_file {
    default "";
    "~^1:(?<dir>.*/)(index\.html)?$" "${dir}index.md";
}

# Link header value that points at the Markdown twin of this page.
map $uri $md_link {
    default "";
    "~^(?<dir>.*/)(index\.(html|md))?$" "<${dir}index.md>; rel=\"alternate\"; type=\"text/markdown\"";
}

# Set these values to what the site owner chose in robots.txt.
map $uri $content_signal {
    default "";
    "~\.md$" "ai-train=no, search=yes, ai-input=yes";
}

server {
    listen 80;
    root /usr/share/nginx/html;
    charset utf-8;
    charset_types text/markdown;

    add_header Vary Accept always;
    add_header Link $md_link always;
    add_header Content-Signal $content_signal always;

    # Compare explicit quality weights in thousandths. HTML wins ties.
    set $agent_pad 000;
    set $agent_all 0000;
    if ($http_accept ~* "^(?:(?!\s*[*]/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*[*]/[*]\s*(?=;|,|$)") { set $agent_all 1000; }
    if ($http_accept ~* "^(?:(?!\s*[*]/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*[*]/[*]\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)") { set $agent_all 0$1$agent_pad; }
    if ($agent_all ~* "^([0-9]{4})") { set $agent_all $1; }
    set $agent_text $agent_all;
    if ($http_accept ~* "^(?:(?!\s*text/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/[*]\s*(?=;|,|$)") { set $agent_text 1000; }
    if ($http_accept ~* "^(?:(?!\s*text/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/[*]\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)") { set $agent_text 0$1$agent_pad; }
    if ($agent_text ~* "^([0-9]{4})") { set $agent_text $1; }
    set $agent_html $agent_text;
    if ($http_accept ~* "^(?:(?!\s*text/html\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/html\s*(?=;|,|$)") { set $agent_html 1000; }
    if ($http_accept ~* "^(?:(?!\s*text/html\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/html\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)") { set $agent_html 0$1$agent_pad; }
    if ($agent_html ~* "^([0-9]{4})") { set $agent_html $1; }
    set $agent_markdown $agent_text;
    if ($http_accept ~* "^(?:(?!\s*text/markdown\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/markdown\s*(?=;|,|$)") { set $agent_markdown 1000; }
    if ($http_accept ~* "^(?:(?!\s*text/markdown\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/markdown\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)") { set $agent_markdown 0$1$agent_pad; }
    if ($agent_markdown ~* "^([0-9]{4})") { set $agent_markdown $1; }
    set $agent_pair $agent_html:$agent_markdown;
    set $want_md 0;
    if ($agent_pair ~* "^([0-9]*)(?:0\d*:\1[1-9]|1\d*:\1[2-9]|2\d*:\1[3-9]|3\d*:\1[4-9]|4\d*:\1[5-9]|5\d*:\1[6-9]|6\d*:\1[7-9]|7\d*:\1[8-9]|8\d*:\1[9-9])") { set $want_md 1; }

    location / {
        try_files $md_file $uri $uri/ =404;
    }
}
```

How it works:

- `types` stays outside `server`, where it adds `md` to `mime.types`.
- The server compares Markdown and HTML weights (specific ranges override `text/*`, then `*/*`) in thousandths. The final pattern compares the first differing digit. HTML wins ties and is the default for wildcard-only requests. A Markdown weight of zero excludes it, even after other media parameters.
- `try_files` serves the Markdown file for `/`, `/about/` and `/about/index.html`. For any other request it behaves as before, so `/about` still redirects to `/about/` and a missing path is still 404.
- A header whose value is empty is not sent. `Link` is sent on HTML and Markdown responses, `Content-Signal` only on `.md` responses.
- `add_header` in a `location` replaces every `add_header` of the `server` level. If you add headers inside a `location`, repeat the three lines there.

## Apache 2.4

Enable `mod_rewrite`, `mod_headers` and `mod_setenvif`. Put this in the `.htaccess` of the document root, or inside `<Directory>` for the document root in the server config. A `.htaccess` file needs `AllowOverride FileInfo` for that directory. Run `apachectl configtest` after a config change.

```apache
AddType text/markdown .md
AddCharset UTF-8 .md

RewriteEngine On

RewriteRule ^ - [E=agent_all:0000]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*[*]/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*[*]/[*]\s*(?=;|,|$)" [NC]
RewriteRule ^ - [E=agent_all:1000]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*[*]/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*[*]/[*]\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)" [NC]
RewriteRule ^ - [E=agent_all:0%1000]
RewriteCond %{ENV:agent_all} "^([0-9]{4})" [NC]
RewriteRule ^ - [E=agent_all:%1]
RewriteRule ^ - [E=agent_text:%{ENV:agent_all}]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*text/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/[*]\s*(?=;|,|$)" [NC]
RewriteRule ^ - [E=agent_text:1000]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*text/[*]\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/[*]\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)" [NC]
RewriteRule ^ - [E=agent_text:0%1000]
RewriteCond %{ENV:agent_text} "^([0-9]{4})" [NC]
RewriteRule ^ - [E=agent_text:%1]
RewriteRule ^ - [E=agent_html:%{ENV:agent_text}]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*text/html\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/html\s*(?=;|,|$)" [NC]
RewriteRule ^ - [E=agent_html:1000]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*text/html\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/html\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)" [NC]
RewriteRule ^ - [E=agent_html:0%1000]
RewriteCond %{ENV:agent_html} "^([0-9]{4})" [NC]
RewriteRule ^ - [E=agent_html:%1]
RewriteRule ^ - [E=agent_markdown:%{ENV:agent_text}]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*text/markdown\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/markdown\s*(?=;|,|$)" [NC]
RewriteRule ^ - [E=agent_markdown:1000]
RewriteCond %{HTTP:Accept} "^(?:(?!\s*text/markdown\s*(?=;|,|$))(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*,)*\s*text/markdown\s*(?=;|,|$)(?:[^,\x22]|\x22(?:[^\x22\x5c]|\x5c.)*\x22)*;\s*q\s*=\s*0(?:\.([0-9]{0,3}))?\s*(?:;|,|$)" [NC]
RewriteRule ^ - [E=agent_markdown:0%1000]
RewriteCond %{ENV:agent_markdown} "^([0-9]{4})" [NC]
RewriteRule ^ - [E=agent_markdown:%1]
RewriteRule ^ - [E=want_md:0]
RewriteCond %{ENV:agent_html}:%{ENV:agent_markdown} "^([0-9]*)(?:0\d*:\1[1-9]|1\d*:\1[2-9]|2\d*:\1[3-9]|3\d*:\1[4-9]|4\d*:\1[5-9]|5\d*:\1[6-9]|6\d*:\1[7-9]|7\d*:\1[8-9]|8\d*:\1[9-9])" [NC]
RewriteRule ^ - [E=want_md:1]
RewriteCond %{ENV:want_md} ^1$
RewriteCond %{REQUEST_FILENAME}index.md -f
RewriteRule ^(.*/)?$ $1index.md [L]

RewriteCond %{ENV:want_md} ^1$
RewriteCond %{REQUEST_FILENAME} (.+)\.html$
RewriteCond %1.md -f
RewriteRule ^(.+)\.html$ $1.md [L]

# Link header: the Markdown twin of this page.
SetEnvIf Request_URI "^(.*/)(index\.(html|md))?$" MD_LINK=$1index.md
Header always set Link "<%{MD_LINK}e>; rel=\"alternate\"; type=\"text/markdown\"" env=MD_LINK
Header always merge Vary Accept

# Set this to what the site owner chose in robots.txt.
<FilesMatch "\.md$">
    Header always set Content-Signal "ai-train=no, search=yes, ai-input=yes"
</FilesMatch>
```

How it works:

- Apache compares the same weights as nginx. HTML wins ties.
- The first rule covers `/` and `/about/`. The second covers `/about/index.html`. Both need the `.md` file to exist. Otherwise Apache serves the HTML. `/about` still redirects to `/about/` and a missing path is still 404.
- `SetEnvIf` builds the `Link` target from the URL, so one rule fits every page.
- The patterns are written for `.htaccess` and `<Directory>`. They were not tested directly in a `<VirtualHost>`, where rewrite rules work differently.
- `Header always merge Vary Accept` keeps any `Vary` value that is already there.

## Caches and CDNs

The same URL now has two answers. Check that every cache in front of the server keys on `Accept`, or does not cache these paths. Otherwise a Markdown answer can reach a browser, or the other way round. Request a page twice through the cache, once with each `Accept`, and compare the `Content-Type`.

## Verify

Replace `example.com` and the path.

```sh
# HTML
curl -s -D - -o /dev/null -H 'Accept: text/html' https://example.com/about/
# Markdown: 200, text/markdown, Vary: Accept, Link, Content-Signal
curl -s -D - -H 'Accept: text/markdown' https://example.com/about/
# Excluded Markdown: must be text/html
curl -s -D - -o /dev/null -H 'Accept: text/html,text/markdown;q=0' https://example.com/about/
# The Link target must equal the negotiated Markdown (no output means identical)
cmp <(curl -s -H 'Accept: text/markdown' https://example.com/about/) <(curl -s https://example.com/about/index.md)
```

Then run the scanner from a source checkout. The content profile evaluates the homepage and also reports the requested page. Inspect each additional page separately. Its Markdown availability message alone does not establish that the other checks passed.

```sh
cargo run --locked -- audit https://example.com /about/ --level 5 --profile content
```

`/about/` should report `is available as Markdown`. Add `--json` to inspect `types`, `varies`, `htmlVaries`, `htmlRestored`, `alternateMatches` and `policy` for each requested page.

## What this does not cover

A static server cannot run an MCP server, sign-up or A2A agent. Those need a backend: see [an agent and sign-up](agent.md), and [build the agent on Cloudflare](cloudflare.md) if you can move the agent to Workers.
