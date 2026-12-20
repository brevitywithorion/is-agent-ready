# Static agent discovery on Nginx and Apache

Run from a source checkout. Use the exact public origin, including the scheme.
Only use the policy preset below if the owner wants these permissions.

```sh
cargo build --locked
npm ci --prefix fix
node fix https://example.org --root fix/example/public --out ./static-preview --stack nginx --policy no-training
```

Replace nginx with apache to generate an Apache include. The [preview tool](../fix/README.md)
runs the content audit before and after the change. It builds static files in
static-preview/public and writes a sibling agent-ready.conf. Keep report.json
outside the web root. Test in staging with the actual server configuration.
These examples cover the homepage. Replace example.org and merge existing
locations, access controls and cache rules before use.

## Static files

Serve index.html, agent-home.md, llms.txt, robots.txt and sitemap.xml.
Generate Markdown from public content whenever the HTML changes. Serve a
real sitemap or sitemap index. The scanner also follows a same-origin
redirect to an Astro index. Check any existing crawler policy before editing.
This optional example blocks two training crawlers and permits search and AI input.

```text
User-agent: GPTBot
Disallow: /

User-agent: ClaudeBot
Disallow: /

User-agent: *
Content-Signal: search=yes, ai-input=yes, ai-train=no
Allow: /

Sitemap: https://example.org/sitemap.xml
```

For repeated media ranges, the first occurrence determines the weight.

## Nginx

Tested on Nginx 1.26.3. Put the following in the applicable server block.
Set root to the public directory. Check inherited security headers because
add_header changes inheritance. Run nginx -t against your staging config.

```nginx
# Include inside a static server with root pointing at the generated public directory.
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
location = / {
    add_header Vary Accept always;
    add_header Link '<https://example.org/llms.txt>; rel="service-doc", </agent-home.md>; rel="alternate"; type="text/markdown"' always;
    if ($want_md) {
        rewrite ^ /agent-home.md last;
    }
    types { text/html html; text/markdown md; }
    try_files /index.html =404;
}
location = /agent-home.md {
    add_header Vary Accept always;
    add_header Link '<https://example.org/llms.txt>; rel="service-doc", </agent-home.md>; rel="alternate"; type="text/markdown"' always;
    types { text/markdown md; }
}

location = /llms.txt { default_type text/plain; }
location = /robots.txt { default_type text/plain; }
location = /sitemap.xml { types { application/xml xml; } }
location ^~ /.well-known/agent-skills/ { types { application/json json; text/markdown md; } }
```

## Apache

Tested on Apache 2.4.71. Set DocumentRoot to the public directory, use
DirectoryIndex index.html and enable mod_rewrite, mod_headers and mod_mime.
Use this in the VirtualHost. The leading slash in RewriteRule assumes
server context. Run apachectl configtest before applying changes.

```apache
# Include in a static VirtualHost with mod_rewrite, mod_headers and mod_mime.
AddType text/markdown .md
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
RewriteRule ^/$ /agent-home.md [PT,L]
<LocationMatch "^/(index[.]html|agent-home[.]md)?$">
    Header always merge Vary Accept
    Header always add Link '<https://example.org/llms.txt>; rel="service-doc", </agent-home.md>; rel="alternate"; type="text/markdown"'
</LocationMatch>

```

## Verify

```sh
curl -i -H 'Accept: text/html' https://example.org/
curl -i -H 'Accept: text/markdown' https://example.org/
curl -i -H 'Accept: text/html,text/markdown;q=0' https://example.org/
cargo run --locked -- audit https://example.org --level 5 --profile content --json
```

Expect HTML, Markdown, then HTML again. Verify Vary includes Accept, the
Link alternate matches the negotiated bytes, and any CDN separates the two
variants. The local content profile checks six requirements. Search discovery
is advisory. DNS-AID is untested unless you add --dns, which sends the domain
to public resolvers. Missing backend services stay visible. Errors in advertised
features can still fail an audit. The full profile remains available by omitting
--profile content. Remove the include and restore the previous public directory
to roll back.
