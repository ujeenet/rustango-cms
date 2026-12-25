# MCP full-scale smoke test

Calls every CMS MCP tool end-to-end against a running `cms_demo` tenant,
using a raw `prefix.secret` key directly as the Bearer token (the
copy-paste path), and checks the result on the public site where there is
one: discovery, fail-closed scope, pages at scale with nested stream
bodies, translations, media, snippets, forms and categories, moving,
scheduling, reverting and previewing pages, privacy, redirects, page types
and templates. The script fails when the server offers a tool it does not
know, or when it did not call one.

## Run

```bash
# 1. Provision a demo tenant with a few locales:
cd e2e/.state   # or any scratch dir
export DATABASE_URL="sqlite:$PWD/registry.db?mode=rwc"
BIN=../../target/debug/examples/cms_demo
export RUSTANGO_ENV=dev   # plain-HTTP cookies
$BIN dbmigrate apply
$BIN create-tenant demo --mode database \
    --database-url "sqlite:$PWD/demo.db?mode=rwc" --host-pattern demo.localhost
$BIN create-user demo admin --password 'TestPw123!long' --superuser
# optional extra locales for the translation checks:
python3 - <<'PY'
import sqlite3; c=sqlite3.connect("demo.db")
for code,name,o in [("fr","Français",1),("es","Español",2),("de","Deutsch",3)]:
    c.execute("insert into cms_locale (code,name,is_default,active,sort_order,created_at)"
              " values (?,?,0,1,?,datetime('now'))",(code,name,o)); c.commit()
PY

# 2. Boot the server (a stable session secret so keys survive), which
#    seeds the MCP skills:
export RUSTANGO_SESSION_SECRET="demo-mcp-secret-at-least-32-bytes-long!!"
RUSTANGO_BIND=127.0.0.1:8210 RUSTANGO_APEX_DOMAIN=localhost $BIN runserver &

# 3. Mint the demo keys the smoke test reads:
export MCP_FULL_KEY=$($BIN create-user-key demo admin --label "Demo full-scale key" \
    | grep -oE '[0-9a-f]{8}\.[0-9a-f]{32}')
export MCP_READ_KEY=$($BIN create-user-key demo admin --label "Demo read-only key" --skill cms-read \
    | grep -oE '[0-9a-f]{8}\.[0-9a-f]{32}')

# 4. Run it:
python3 ../mcp/fullscale_smoke.py
```
