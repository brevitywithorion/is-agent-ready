// Compare explicit HTML and Markdown media ranges. A tie defaults to HTML.
export function prefersMarkdown(accept) {
  const weights = new Map();
  // Quoted parameter values can contain commas, semicolons and escaped quotes.
  const ranges = accept.replace(/"(?:[^"\\]|\\.)*"/g, '""');
  for (const item of ranges.toLowerCase().split(",")) {
    const [type, ...params] = item.split(";").map((s) => s.trim());
    if (weights.has(type)) continue;
    const q = params.find((p) => /^q\s*=/.test(p));
    const weight = q ? Number(q.split("=")[1]) : 1;
    weights.set(type, weight >= 0 && weight <= 1 ? weight : 0);
  }
  const fallback = weights.get("text/*") ?? weights.get("*/*") ?? 0;
  return (weights.get("text/markdown") ?? fallback) > (weights.get("text/html") ?? fallback);
}

// Normalize q values to four digits (0000 through 1000). Compare the
// first differing digit after a shared prefix. Nginx lacks numeric '>'.
const higher = Array.from({ length: 9 }, (_, n) =>
  n + "\\d*:\\1[" + (n + 1) + "-9]",
).join("|");
const prefer = "^([0-9]*)(?:" + higher + ")";

export function negotiation(stack) {
  const nginx = stack === "nginx";
  const lines = [];
  const variable = (key) => nginx ? "$" + key : "%{ENV:" + key + "}";
  function assign(key, value, input, pattern) {
    if (nginx) {
      const set = "set $" + key + " " + value + ";";
      lines.push(input ? 'if (' + input + ' ~* "' + pattern + '") { ' + set + " }" : set);
    } else {
      if (input) lines.push('RewriteCond ' + input + ' "' + pattern + '" [NC]');
      lines.push("RewriteRule ^ - [E=" + key + ":" + value + "]");
    }
  }
  // Hex escapes keep quotes and backslashes out of the config lexer.
  const quoted = "\\x22(?:[^\\x22\\x5c]|\\x5c.)*\\x22";
  const parameters = "(?:[^,\\x22]|" + quoted + ")*";
  const accept = nginx ? "$http_accept" : "%{HTTP:Accept}";
  if (nginx) assign("agent_pad", "000");
  for (const [name, range, fallback] of [
    ["all", "[*]/[*]", "0000"],
    ["text", "text/[*]", variable("agent_all")],
    ["html", "text/html", variable("agent_text")],
    ["markdown", "text/markdown", variable("agent_text")],
  ]) {
    const key = "agent_" + name;
    // Stop at the first occurrence, including an implicit quality of one.
    const media = "\\s*" + range + "\\s*(?=;|,|$)";
    const start = "^(?:(?!" + media + ")" + parameters + ",)*" + media;
    assign(key, fallback);
    assign(key, "1000", accept, start);
    assign(key, nginx ? "0$1$agent_pad" : "0%1000", accept,
      start + parameters + ";\\s*q\\s*=\\s*0(?:\\.([0-9]{0,3}))?\\s*(?:;|,|$)");
    assign(key, nginx ? "$1" : "%1", variable(key), "^([0-9]{4})");
  }
  const pair = variable("agent_html") + ":" + variable("agent_markdown");
  if (nginx) {
    assign("agent_pair", pair);
    assign("want_md", "0");
    assign("want_md", "1", "$agent_pair", prefer);
  } else {
    assign("want_md", "0");
    assign("want_md", "1", pair, prefer);
  }
  return lines.join("\n");
}
