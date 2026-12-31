#!/bin/sh
# Tests the parts of the mod that do not need Minecraft. Needs JDK 21+, a Gson jar
# and Python 3 (for the tests against the Cookie server).
set -e
cd "$(dirname "$0")"
GSON=${GSON:-/usr/share/java/gson.jar}
OUT=${OUT:-build/core-test}
mkdir -p "$OUT/classes" "$OUT/server"
javac -encoding utf-8 -d "$OUT/classes" -cp "$GSON" src/main/java/nl/cookieclient/core/*.java src/test/java/nl/cookieclient/core/*.java
python3 - "$OUT/server" <<'PY' &
import json, sys
sys.path.insert(0, "../server")
from server import Service, make_server
s = Service(":memory:", verify=lambda n, i: (("a" if n == "Marlon" else "b") * 32, n))
s.add_code("WELCOME", cookies=60)
token = s.login({"name": "Marlon", "serverId": s.challenge()["serverId"]})["token"]
owner = s.who(s.login({"name": "itsscapy", "serverId": s.challenge()["serverId"]})["token"])
s.announce(owner, {"text": "Gratis crystals weekend! Iedereen die nu speelt krijgt een cadeautje."})
s.gift(owner, {"to": "Marlon", "crystals": 25})
server = make_server(s, "127.0.0.1", 8799)
open(sys.argv[1] + "/service.json", "w").write(json.dumps({"url": "http://127.0.0.1:8799", "token": token}))
server.serve_forever()
PY
SERVER=$!
trap 'kill $SERVER' EXIT
sleep 2
COOKIE_TEST_DIR="$OUT/server" java -Djava.awt.headless=true -cp "$OUT/classes:$GSON" nl.cookieclient.core.CoreTest ../assets "$OUT/shots"
