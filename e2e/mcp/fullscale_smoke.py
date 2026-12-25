#!/usr/bin/env python3
"""Full-scale MCP exercise against the demo tenant — every tool, at scale,
with result verification. Uses the raw prefix.secret keys directly as
Bearer tokens (the copy-paste path).

Mint two keys in the demo admin (Account → MCP keys: one with every skill,
one read-only) and pass them in the environment:

    MCP_FULL_KEY=... MCP_READ_KEY=... python3 e2e/mcp/fullscale_smoke.py
"""
import json, os, urllib.error, urllib.request, sys

MCP = os.environ.get("MCP_URL", "http://demo.localhost:8210/cms-admin/mcp")
FULL = os.environ["MCP_FULL_KEY"].strip()
READ = os.environ["MCP_READ_KEY"].strip()

_id = [0]
def rpc(token, method, params=None):
    _id[0] += 1
    body = json.dumps({"jsonrpc": "2.0", "id": _id[0], "method": method,
                       "params": params or {}}).encode()
    req = urllib.request.Request(MCP, data=body, headers={
        "content-type": "application/json", "authorization": f"Bearer {token}"})
    try:
        with urllib.request.urlopen(req) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        return {"http_error": e.code, "body": e.read().decode()[:200]}

def call(token, name, args):
    CALLED.add(name)
    r = rpc(token, "tools/call", {"name": name, "arguments": args})
    if "error" in r:
        return {"_rpc_error": r["error"]}
    res = r.get("result", {})
    if res.get("isError"):
        return {"_tool_error": res.get("content")}
    return res.get("structuredContent", res)

# Every tool the CMS registers. A new tool belongs here and in a check
# below: the last check fails for any tool this script never called.
READ_TOOLS = """list_page_types search_pages get_page list_locales list_media
list_collections list_snippets list_translatable_fields list_taxonomies""".split()
TOOLS = READ_TOOLS + """create_page update_page publish_page upload_media
attach_media upsert_translations upsert_snippet move_page clone_page
schedule_page list_page_revisions revert_page preview_link set_page_privacy
update_media replace_media delete_media list_unused_media upsert_collection
list_redirects upsert_redirect delete_redirect create_page_type
update_page_type change_page_type delete_page list_templates read_template
write_template validate_template set_page_type_template submit_for_review
approve_review reject_review cancel_review get_library_item
revert_library_item list_forms publish_form list_form_submissions
upsert_category set_page_categories""".split()
CALLED = set()

PASS, FAIL = [], []
def check(label, cond, detail=""):
    (PASS if cond else FAIL).append(label)
    print(f"  {'✓' if cond else '✗'} {label}" + (f"  {detail}" if detail and not cond else ""))

print("== 1. handshake + discovery ==")
init = rpc(FULL, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                "clientInfo": {"name": "fullscale", "version": "1"}})
check("initialize", init.get("result", {}).get("serverInfo", {}).get("name") == "rustango")
tools_full = sorted(t["name"] for t in rpc(FULL, "tools/list")["result"]["tools"])
check(f"full key lists all {len(TOOLS)} tools", tools_full == sorted(TOOLS),
      f"missing {sorted(set(TOOLS) - set(tools_full))}, new {sorted(set(tools_full) - set(TOOLS))}")
tools_read = sorted(t["name"] for t in rpc(READ, "tools/list")["result"]["tools"])
check(f"read key lists only the {len(READ_TOOLS)} read tools", tools_read == sorted(READ_TOOLS), str(tools_read))
check("read key excludes create_page", "create_page" not in tools_read)

print("== 2. discovery tools ==")
pt = call(FULL, "list_page_types", {})
type_names = [t["type_name"] for t in pt["types"]]
check("list_page_types returns types", len(type_names) >= 3, str(type_names))
check("list_page_types returns blocks", len(pt["blocks"]) >= 1)
has_stream = any(t["type_name"] == "SectionedPage" for t in pt["types"])
check("SectionedPage present", has_stream)
locales = call(FULL, "list_locales", {})
codes = [l["code"] for l in locales["locales"]]
check("locales include fr/es/de", all(c in codes for c in ["fr", "es", "de"]), str(codes))

print("== 3. read key is fail-closed on writes ==")
denied = call(READ, "create_page", {"page_type": "SectionedPage", "title": "nope"})
check("read key create_page denied", "_rpc_error" in denied and denied["_rpc_error"]["code"] == -32003,
      json.dumps(denied))

print("== 4. create pages at scale (nested stream bodies) ==")
created = []
for i in range(1, 13):
    r = call(FULL, "create_page", {
        "page_type": "SectionedPage",
        "title": f"Full-Scale Page {i:02d}",
        "status": "draft",
        "body": [
            {"type": "heading", "value": {"text": f"Section {i} heading"}},
            {"type": "paragraph", "value": {"body": f"Body copy for page {i}. " * 3}},
        ],
    })
    pid = r.get("page", {}).get("id")
    if pid:
        created.append(pid)
check("created 12 pages", len(created) == 12, f"got {len(created)}")

print("== 5. child placement + validation ==")
# nested child under the first page
child = call(FULL, "create_page", {
    "parent_id": created[0], "page_type": "SectionedPage",
    "title": "A Child Page", "body": [{"type": "heading", "value": {"text": "child"}}]})
check("child page created under parent", child.get("page", {}).get("id") is not None, json.dumps(child)[:160])
# invalid block type is rejected
badblock = call(FULL, "create_page", {"page_type": "SectionedPage", "title": "Bad",
                                      "body": [{"type": "not_a_real_block", "value": {}}]})
check("invalid block type rejected", "_rpc_error" in badblock and badblock["_rpc_error"]["code"] == -32602)
# unknown page type is rejected
badtype = call(FULL, "create_page", {"page_type": "Nonexistent", "title": "Bad"})
check("unknown page_type rejected", "_rpc_error" in badtype)

print("== 6. search + read-back ==")
found = call(FULL, "search_pages", {"query": "Full-Scale", "limit": 50})
check("search finds all 12", len([p for p in found["pages"] if "Full-Scale" in p["title"]]) == 12,
      str(len(found["pages"])))
gp = call(FULL, "get_page", {"page_id": created[0]})
body = json.loads(gp.get("fields", {}).get("body", "[]"))
check("get_page returns 2 blocks with server-minted UUIDs",
      len(body) == 2 and all(b.get("id") for b in body), json.dumps(body)[:160])

print("== 7. update + publish ==")
upd = call(FULL, "update_page", {"page_id": created[1], "title": "Full-Scale Page 02 (edited)",
                                 "seo_title": "SEO for page 2"})
check("update_page title", upd.get("page", {}).get("title") == "Full-Scale Page 02 (edited)")
pubbed = 0
for pid in created[:6]:
    r = call(FULL, "publish_page", {"page_id": pid})
    if r.get("page", {}).get("status") == "published":
        pubbed += 1
check("published 6 pages", pubbed == 6, f"got {pubbed}")
pub_search = call(FULL, "search_pages", {"status": "published", "limit": 50})
check("search status=published >= 6", len(pub_search["pages"]) >= 6, str(len(pub_search["pages"])))

print("== 8. translations (fr + es) ==")
fields = call(FULL, "list_translatable_fields", {"page_id": created[0]})
paths = [f["field_path"] for f in fields["fields"]]
check("translatable fields include title", "title" in paths, str(paths[:5]))
check("translatable fields include a stream block leaf",
      any(p.startswith("body.") and p.count(".") >= 2 for p in paths), str(paths))
tr_fr = call(FULL, "upsert_translations", {"page_id": created[0], "locale": "fr",
             "updates": [{"field_path": "title", "value": "Page à grande échelle 01"}]})
check("fr translation applied", tr_fr.get("applied") == 1, json.dumps(tr_fr))
tr_es = call(FULL, "upsert_translations", {"page_id": created[0], "locale": "es",
             "updates": [{"field_path": "title", "value": "Página a gran escala 01"}]})
check("es translation applied", tr_es.get("applied") == 1, json.dumps(tr_es))
# default locale rejected
tr_def = call(FULL, "upsert_translations", {"page_id": created[0], "locale": "en",
             "updates": [{"field_path": "title", "value": "x"}]})
check("default-locale translation rejected", "_rpc_error" in tr_def)
# delete via empty value
tr_del = call(FULL, "upsert_translations", {"page_id": created[0], "locale": "es",
             "updates": [{"field_path": "title", "value": ""}]})
check("empty value deletes override", tr_del.get("applied") == 1)

print("== 8b. nested stream blocks (typed_table → rows) ==")
nested = call(FULL, "create_page", {
    "page_type": "SectionedPage", "title": "Nested Blocks", "status": "published",
    "body": [
        {"type": "heading", "value": {"text": "Pricing"}},
        {"type": "typed_table", "value": {"caption": "Plans", "rows": [
            {"type": "typed_table_row", "value": {"label": "Basic", "value": 10, "notes": "per month"}},
            {"type": "typed_table_row", "value": {"label": "Pro", "value": 30, "notes": "per month"}},
        ]}},
    ]})
npid = nested.get("page", {}).get("id")
check("nested create ok", npid is not None, json.dumps(nested)[:160])
ngp = call(FULL, "get_page", {"page_id": npid})
nbody = json.loads(ngp.get("fields", {}).get("body", "[]"))
tt = next((b for b in nbody if b["type"] == "typed_table"), None)
rows = tt["value"].get("rows", []) if tt else []
check("2 nested rows persisted with UUIDs",
      len(rows) == 2 and tt.get("id") and all(r.get("id") for r in rows), json.dumps(rows)[:200])
check("nested row values round-trip", rows and rows[0]["value"]["label"] == "Basic")
nfields = [f["field_path"] for f in call(FULL, "list_translatable_fields", {"page_id": npid})["fields"]]
check("row-level leaves exposed with deep dotted paths",
      any(".rows." in p and p.endswith(".label") for p in nfields), str([p for p in nfields if ".rows." in p][:2]))
deep = next((p for p in nfields if ".rows." in p and p.endswith(".label")), None)
tr_nested = call(FULL, "upsert_translations", {"page_id": npid, "locale": "fr",
               "updates": [{"field_path": deep, "value": "Basique"}]}) if deep else {}
check("nested-leaf translation applies", tr_nested.get("applied") == 1, json.dumps(tr_nested))

print("== 8c. deep-tree index links + published-only children_query ==")
# Section (index) -> Guide (child) -> Install (grandchild); + a draft child.
sec = call(FULL, "create_page", {"page_type": "SectionedPage", "title": "Docs Hub",
           "status": "published", "body": [{"type": "heading", "value": {"text": "Docs"}}]})
sid = sec["page"]["id"]
guide = call(FULL, "create_page", {"parent_id": sid, "page_type": "SectionedPage",
             "title": "Guide", "status": "published", "body": [{"type": "heading", "value": {"text": "Guide"}}]})
gpath = guide["page"]["url_path"]
inst = call(FULL, "create_page", {"parent_id": guide["page"]["id"], "page_type": "SectionedPage",
            "title": "Install", "status": "published", "body": [{"type": "heading", "value": {"text": "Install"}}]})
ipath = inst["page"]["url_path"]
call(FULL, "create_page", {"parent_id": sid, "page_type": "SectionedPage",
     "title": "Hidden Draft", "status": "draft"})
import urllib.request as _u
def get_html(path): return _u.urlopen(MCP.split("/cms-admin")[0] + path).read().decode()
docs_html = get_html(sec["page"]["url_path"])
check("index links published child by full url_path",
      f'href="{gpath}"' in docs_html or gpath.replace("/", "&#x2F;") in docs_html, gpath)
check("published-only children_query hides the draft", "Hidden Draft" not in docs_html)
guide_html = get_html(gpath)
# the grandchild's FULL deep path, not the leaf slug (the fixed bug)
check("child index links grandchild by FULL deep path",
      f'href="{ipath}"' in guide_html or ipath.replace("/", "&#x2F;") in guide_html, ipath)
check("no leaf-slug link (/install)", 'href="/install"' not in guide_html)
inst_html = get_html(ipath)
check("grandchild breadcrumb links ancestor by full path",
      f'href="{gpath}"' in inst_html or gpath.replace("/", "&#x2F;") in inst_html, gpath)

print("== 9. media upload (dedupe) ==")
PNG = ("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")
m1 = call(FULL, "upload_media", {"filename": "pixel.png", "content_base64": PNG,
                                 "title": "Full-scale pixel", "alt_text": "one pixel"})
mid = m1.get("media", {}).get("id")
check("media uploaded", mid is not None and m1["media"]["url"], json.dumps(m1)[:160])
m2 = call(FULL, "upload_media", {"filename": "pixel-copy.png", "content_base64": PNG,
                                 "title": "dupe"})
check("dedupe returns same id", m2.get("media", {}).get("id") == mid, json.dumps(m2)[:120])
media_list = call(FULL, "list_media", {})
check("list_media shows the upload", any(it.get("id") == mid for it in media_list.get("items", [])),
      str(media_list.get("items", []))[:120])

print("== 10. snippets ==")
sn = call(FULL, "upsert_snippet", {"type_name": "form", "title": "Contact (MCP)",
          "data": {"fields": []}})
sid = sn.get("snippet", {}).get("id")
check("snippet created", sid is not None, json.dumps(sn)[:160])
if sid:
    sn2 = call(FULL, "upsert_snippet", {"type_name": "form", "id": sid, "title": "Contact (MCP, v2)"})
    check("snippet updated", sn2.get("snippet", {}).get("title") == "Contact (MCP, v2)", json.dumps(sn2)[:120])
sl = call(FULL, "list_snippets", {})
check("list_snippets shows it", any(s["id"] == sid for s in sl.get("snippets", [])))

print("== 11. collections ==")
cols = call(FULL, "list_collections", {})
check("list_collections returns tree", "collections" in cols)

def ok(r):
    return isinstance(r, dict) and "_rpc_error" not in r and "_tool_error" not in r and "http_error" not in r

def refused(r):
    return "_rpc_error" in r or "_tool_error" in r

def fetch(path):
    """(status, body) of a public page, redirects followed."""
    url = path if path.startswith("http") else MCP.split("/cms-admin")[0] + path
    try:
        with urllib.request.urlopen(url) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()

def new_page(title, **kw):
    r = call(FULL, "create_page", {"page_type": "SectionedPage", "title": title, **kw})
    return r.get("page", {})

print("== 12. page lifecycle ==")
home, leaf = new_page("Life Parent", status="published"), new_page("Life Leaf", status="published",
    body=[{"type": "heading", "value": {"text": "leaf heading"}}])
r = call(FULL, "move_page", {"page_id": leaf["id"], "new_parent_id": home["id"]})
moved = call(FULL, "get_page", {"page_id": leaf["id"]})
moved_path = moved.get("page", moved).get("url_path", "")
check("move_page nests the URL", ok(r) and moved_path.startswith(home["url_path"].rstrip("/") + "/"), json.dumps(r)[:200])
code, html = fetch(moved_path)
check("moved page is served at its new address", code == 200 and "leaf heading" in html, f"{code}")
r = call(FULL, "move_page", {"page_id": home["id"], "new_parent_id": leaf["id"]})
check("a page can't move under its own child", refused(r), json.dumps(r)[:200])
r = call(FULL, "clone_page", {"page_id": leaf["id"]})
check("clone_page makes a draft copy", ok(r) and "(copy)" in json.dumps(r), json.dumps(r)[:200])
r = call(FULL, "schedule_page", {"page_id": leaf["id"], "expire_at": "2099-01-01T09:00:00Z"})
check("schedule_page sets an end", ok(r) and "2099-01-01" in json.dumps(r), json.dumps(r)[:200])
r = call(FULL, "schedule_page", {"page_id": leaf["id"], "expire_at": None})
check("schedule_page clears it", ok(r) and "2099" not in json.dumps(r), json.dumps(r)[:200])
call(FULL, "update_page", {"page_id": leaf["id"], "title": "Life Leaf renamed"})
revs = call(FULL, "list_page_revisions", {"page_id": leaf["id"]}).get("revisions", [])
check("list_page_revisions lists the saves", len(revs) >= 2, json.dumps(revs)[:200])
r = call(FULL, "revert_page", {"page_id": leaf["id"], "revision_id": revs[-1]["id"]}) if revs else {"_rpc_error": 0}
back = call(FULL, "get_page", {"page_id": leaf["id"]})
check("revert_page restores the title", ok(r) and back.get("page", back).get("title") == "Life Leaf",
      json.dumps(r)[:200])
draft = new_page("Preview Me", body=[{"type": "heading", "value": {"text": "only in the draft"}}])
r = call(FULL, "preview_link", {"page_id": draft["id"]})
code, html = fetch(r["api_path"]) if r.get("api_path") else (0, "")
other = r.get("api_path", "").replace(str(draft["id"]), str(created[8]), 1)
check("preview_link shows the draft to a visitor without a session",
      code == 200 and "only in the draft" in html, f"{code} {json.dumps(r)[:200]}")
check("the link opens no other draft", other and fetch(other)[0] in (401, 403, 404), other)
check("the draft itself stays private", fetch(draft["url_path"])[0] == 404)
r = call(FULL, "set_page_privacy", {"page_id": leaf["id"], "kind": "password", "password": "open-sesame"})
code, html = fetch(moved_path)
check("set_page_privacy hides the page behind a password", ok(r) and "leaf heading" not in html,
      f"{code} {json.dumps(r)[:200]}")
r = call(FULL, "set_page_privacy", {"page_id": leaf["id"], "kind": "none"})
check("and opens it again", ok(r) and "leaf heading" in fetch(moved_path)[1], json.dumps(r)[:200])

print("== 13. redirects ==")
r = call(FULL, "upsert_redirect", {"from_path": "/old-leaf", "to_page_id": leaf["id"]})
rid = r.get("redirect", {}).get("id")
code, html = fetch("/old-leaf")
check("upsert_redirect sends visitors on", rid is not None and code == 200 and "leaf heading" in html,
      f"{code} {json.dumps(r)[:200]}")
r = call(FULL, "list_redirects", {"path": "old-leaf"})
check("list_redirects finds it", any(x["id"] == rid for x in r.get("redirects", [])), json.dumps(r)[:200])
r = call(FULL, "delete_redirect", {"id": rid})
check("delete_redirect removes it", ok(r) and fetch("/old-leaf")[0] == 404, json.dumps(r)[:200])

print("== 14. media upkeep ==")
r = call(FULL, "upsert_collection", {"name": "MCP shots"})
cid = r.get("collection", {}).get("id")
check("upsert_collection creates", cid is not None, json.dumps(r)[:200])
r = call(FULL, "update_media", {"media_id": mid, "alt_text": "a single pixel", "collection_id": cid})
check("update_media saves alt text and collection", ok(r) and r.get("media", {}).get("alt_text") == "a single pixel",
      json.dumps(r)[:200])
check("list_media filters by the collection",
      [i["id"] for i in call(FULL, "list_media", {"collection_id": cid}).get("items", [])] == [mid])
PNG2 = ("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
r = call(FULL, "replace_media", {"media_id": mid, "filename": "pixel2.png", "content_base64": PNG2})
check("replace_media keeps the id", ok(r) and r.get("media", {}).get("id") == mid, json.dumps(r)[:200])
r = call(FULL, "list_unused_media", {})
check("list_unused_media lists it while no page uses it", f'"id": {mid}' in json.dumps(r), json.dumps(r)[:200])
r = call(FULL, "attach_media", {"page_id": leaf["id"], "media_id": mid, "body_index": 1, "alt": "attached"})
check("attach_media adds it to the page", ok(r), json.dumps(r)[:200])
code, html = fetch(moved_path)
check("the page renders the image", code == 200 and "<img" in html and "attached" in html, f"{code}")
r = call(FULL, "delete_media", {"media_id": mid})
check("delete_media refuses a file in use", refused(r), json.dumps(r)[:200])
r = call(FULL, "delete_media", {"media_id": mid, "force": True})
check("delete_media with force deletes it", ok(r), json.dumps(r)[:200])

print("== 15. page types + templates ==")
r = call(FULL, "create_page_type", {"verbose_name": "MCP Landing"})
tname = r.get("page_type", {}).get("type_name")
check("create_page_type", bool(tname), json.dumps(r)[:200])
r = call(FULL, "update_page_type", {"type_name": tname, "verbose_name": "MCP Landing v2"})
check("update_page_type renames", ok(r) and "MCP Landing v2" in json.dumps(r), json.dumps(r)[:200])
TPL = "<!doctype html><title>{{ page.title }}</title><p id=\"mcp\">from mcp: {{ page.title | upper }}</p>"
r = call(FULL, "validate_template", {"name": "mcp_landing.html", "body": TPL})
check("validate_template accepts Tera 2", r.get("ok") is True, json.dumps(r)[:200])
r = call(FULL, "validate_template", {"name": "mcp_landing.html", "body": "{% if %}"})
check("validate_template refuses a broken one", r.get("ok") is False and r.get("error"), json.dumps(r)[:200])
r = call(FULL, "write_template", {"name": "mcp_landing.html", "body": "{{ page.title"})
check("write_template refuses a broken one", refused(r) or r.get("ok") is False, json.dumps(r)[:200])
r = call(FULL, "write_template", {"name": "mcp_landing.html", "body": TPL})
check("write_template saves", ok(r), json.dumps(r)[:200])
r = call(FULL, "read_template", {"name": "mcp_landing.html"})
check("read_template returns the source", TPL in str(r.get("body") or r.get("source")), json.dumps(r)[:200])
r = call(FULL, "list_templates", {})
check("list_templates lists it", "mcp_landing.html" in json.dumps(r), json.dumps(r)[:200])
r = call(FULL, "set_page_type_template", {"page_type": tname, "template": "mcp_landing.html"})
check("set_page_type_template", ok(r), json.dumps(r)[:200])
typed = call(FULL, "create_page", {"page_type": tname, "title": "Typed Page", "status": "published"}).get("page", {})
code, html = fetch(typed.get("url_path", "/none"))
check("a page of the new type renders through it", code == 200 and "from mcp: TYPED PAGE" in html, f"{code} {html[:120]}")
r = call(FULL, "change_page_type", {"page_id": typed.get("id", 0), "page_type": "SectionedPage"})
check("change_page_type", ok(r) and "SectionedPage" in json.dumps(r), json.dumps(r)[:200])

print("== 16. review workflow ==")
# The demo seeds no review workflow, so these check the refusal, which has
# to be a clear error and leave the page as it was.
for name in ("submit_for_review", "approve_review", "reject_review", "cancel_review"):
    r = call(FULL, name, {"page_id": draft["id"]})
    check(f"{name} without a workflow is a clear refusal",
          refused(r) and "internal" not in json.dumps(r).lower(), json.dumps(r)[:200])

print("== 17. library, forms, categories ==")
form = call(FULL, "upsert_snippet", {"type_name": "form", "title": "Ask us", "data": {
    "fields": [{"name": "email", "label": "Email", "type": "email", "required": True}]}})
fid = form.get("snippet", {}).get("id")
call(FULL, "upsert_snippet", {"type_name": "form", "id": fid, "title": "Ask us anything"})
item = call(FULL, "get_library_item", {"id": fid}).get("item", {})
check("get_library_item has the item and its revisions",
      item.get("title") == "Ask us anything" and len(item.get("revisions", [])) >= 1, json.dumps(item)[:200])
seqs = [x["sequence"] for x in item.get("revisions", [])]
r = call(FULL, "revert_library_item", {"id": fid, "sequence": min(seqs)}) if seqs else {"_rpc_error": 0}
check("revert_library_item", ok(r) and
      call(FULL, "get_library_item", {"id": fid}).get("item", {}).get("title") == "Ask us", json.dumps(r)[:200])
r = call(FULL, "list_forms", {})
check("list_forms lists the form", any(f["id"] == fid for f in r.get("forms", [])), json.dumps(r)[:200])
r = call(FULL, "publish_form", {"form_id": fid})
check("publish_form", ok(r), json.dumps(r)[:200])
r = call(FULL, "list_form_submissions", {"form_id": fid})
check("list_form_submissions starts empty", ok(r) and r.get("total") == 0, json.dumps(r)[:200])
tax = call(FULL, "list_taxonomies", {}).get("taxonomies", [])
check("list_taxonomies", isinstance(tax, list) and len(tax) >= 1, json.dumps(tax)[:200])
if tax:
    r = call(FULL, "upsert_category", {"taxonomy": tax[0]["slug"], "name": "From MCP"})
    cat = r.get("category", {}).get("id")
    check("upsert_category", cat is not None, json.dumps(r)[:200])
    r = call(FULL, "set_page_categories", {"page_id": leaf["id"], "category_ids": [cat]})
    check("set_page_categories", ok(r), json.dumps(r)[:200])

print("== 18. delete ==")
r = call(FULL, "delete_page", {"page_id": home["id"]})
check("delete_page refuses a page with children", refused(r), json.dumps(r)[:200])
r = call(FULL, "delete_page", {"page_id": draft["id"]})
check("delete_page deletes", ok(r) and refused(call(FULL, "get_page", {"page_id": draft["id"]})), json.dumps(r)[:200])

check("every tool was called", CALLED >= set(TOOLS), str(sorted(set(TOOLS) - CALLED)))

print(f"\n==== RESULT: {len(PASS)} passed, {len(FAIL)} failed ====")
if FAIL:
    print("FAILED:", FAIL)
    sys.exit(1)
