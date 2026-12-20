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

## nginx

Save this as `/etc/nginx/conf.d/agents.conf`, or merge it into your `http` block. Change `listen`, `root` and add your `server_name`. Then run `nginx -t` and reload.

```nginx
types {
    text/markdown md;
}

# Markdown only when text/markdown is listed with a weight above 0.
map $http_accept $md_listed {
    default 0;
    "~*text/markdown(?!\s*;\s*q=0(\.0{0,3})?\s*(,|$))" 1;
}

# text/html at full weight ties with Markdown, and a tie goes to HTML.
map $http_accept $html_full {
    default 0;
    "~*text/html\s*(,|;\s*q=1(\.0{0,3})?\s*(,|$)|$)" 1;
}

map "$md_listed$html_full" $want_md {
    default 0;
    10 1;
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

    location / {
        try_files $md_file $uri $uri/ =404;
    }
}
```

How it works:

- `types` stays outside `server`, where it adds `md` to `mime.types`.
- The two `map` blocks choose Markdown only when `text/markdown` is listed with a weight above 0. `text/markdown;q=0` gets HTML. `*/*`, no `Accept` header and browsers get HTML. A `text/html` at full weight ties with Markdown, and a tie gets HTML. Weights are not compared further: `text/markdown;q=0.5,text/html;q=0.9` gets Markdown.
- `try_files` serves the Markdown file for `/`, `/about/` and `/about/index.html`. For any other request it behaves as before, so `/about` still redirects to `/about/` and a missing path is still 404.
- A header whose value is empty is not sent. `Link` is sent on HTML and Markdown responses, `Content-Signal` only on `.md` responses.
- `add_header` in a `location` replaces every `add_header` of the `server` level. If you add headers inside a `location`, repeat the three lines there.

## Apache 2.4

Enable `mod_rewrite`, `mod_headers` and `mod_setenvif`. Put this in the `.htaccess` of the document root, or inside `<Directory>` for the document root in the server config. It was tested in both places with the same text. A `.htaccess` file needs `AllowOverride FileInfo` for that directory. Run `apachectl configtest` after a config change.

```apache
AddType text/markdown .md
AddCharset UTF-8 .md

RewriteEngine On

# Markdown only when text/markdown is listed with a weight above 0,
# and text/html is not listed at full weight (a tie goes to HTML).
RewriteCond %{HTTP:Accept} text/markdown(?!\s*;\s*q=0(\.0{0,3})?\s*(,|$)) [NC]
RewriteCond %{HTTP:Accept} !text/html\s*(,|;\s*q=1(\.0{0,3})?\s*(,|$)|$) [NC]
RewriteCond %{REQUEST_FILENAME}index.md -f
RewriteRule ^(.*/)?$ $1index.md [L]

RewriteCond %{HTTP:Accept} text/markdown(?!\s*;\s*q=0(\.0{0,3})?\s*(,|$)) [NC]
RewriteCond %{HTTP:Accept} !text/html\s*(,|;\s*q=1(\.0{0,3})?\s*(,|$)|$) [NC]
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

- The two `RewriteCond` lines on `Accept` match the nginx rule: Markdown only for `text/markdown` above weight 0, and a tie with `text/html` gets HTML. Weights are not compared further.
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

Then run the scanner from a source checkout. The content profile evaluates the homepage and also reports the requested page. A page passes when the Markdown is served, `Vary` has `Accept`, HTML comes back for the excluded request, the `Link` target matches, and the policy shows.

```sh
cargo run --locked -- audit https://example.com /about/ --level 5 --profile content
```

`/about/` should report `is available as Markdown`. Add `--json` to see `varies`, `alternateMatches` and `policy`.

## What this does not cover

A static server cannot run an MCP server, sign-up or A2A agent. Those need a backend: see [an agent and sign-up](agent.md), and [build the agent on Cloudflare](cloudflare.md) if you can move the agent to Workers.
