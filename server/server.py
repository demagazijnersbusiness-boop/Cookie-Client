#!/usr/bin/env python3
"""Crystal Client service: accounts, crystals, Crystal+, the 2027 event pass, codes,
friends and name badges. Standard library only.

  python server.py serve [--host 0.0.0.0] [--port 8787]
  python server.py code NAME [--cookies 25] [--plus-days 7] [--uses 100]

Players prove who they are through Mojang's session server, so this service
never sees a password or a Minecraft access token.
"""
import argparse, hashlib, json, os, re, secrets, sqlite3, sys, threading, time
import urllib.parse, urllib.request
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

DB_PATH = os.environ.get("COOKIE_DB", os.path.join(os.path.dirname(os.path.abspath(__file__)), "cookie.db"))
PLUS_PRICE, PLUS_DAYS = 50, 30
SECONDS_PER_COOKIE, DAILY_COOKIE_CAP = 30 * 60, 8
TIERS, XP_PER_TIER = 30, 120          # 1 XP = 1 minute played
ONLINE_SECONDS = 180
PASS_YEAR = 2027
ACCENTS = {5: "Mint", 10: "Berry", 20: "Sky", 30: "Gold"}
# Who may give crystals and send announcements. The role is tied to the Minecraft
# account that first signs in under this name, so a later rename cannot take it over.
STAFF = {"itsscapy": "owner", "itsdka321": "mod"}
CHALLENGE_SECONDS = 60
ANNOUNCE_SECONDS = 600               # how long an announcement stays up
ANNOUNCE_GAP = 30                    # seconds between two announcements of one person
MAX_GIFT, MAX_GIFT_DAYS = 10_000, 365


def rewards(tier):
    """(free reward, Cookie+ reward) of one pass tier."""
    free = {"cookies": 5 if tier % 5 == 0 else 2} if tier % 2 else {}
    if tier in (5, 20):
        free = {"accent": ACCENTS[tier]}
    plus = {"cookies": 10 if tier % 5 == 0 else 3}
    if tier in (10, 30):
        plus = {"accent": ACCENTS[tier]}
    if tier in (15, 25):
        plus = {"plus_days": 7}
    return free, plus


class Fail(Exception):
    def __init__(self, message, status=400):
        super().__init__(message)
        self.status = status


def has_joined(name, server_id):
    query = urllib.parse.urlencode({"username": name, "serverId": server_id})
    url = "https://sessionserver.mojang.com/session/minecraft/hasJoined?" + query
    try:
        with urllib.request.urlopen(url, timeout=10) as reply:
            if reply.status != 200:
                return None
            data = json.load(reply)
            return data["id"], data["name"]
    except Exception:
        return None


class Service:
    def __init__(self, path=DB_PATH, verify=has_joined, clock=time.time, pass_always=None):
        self.verify, self.clock = verify, clock
        self.pass_always = os.environ.get("PASS_ALWAYS") == "1" if pass_always is None else pass_always
        self.lock = threading.RLock()
        self.challenges = {}
        self.db = sqlite3.connect(path, check_same_thread=False)
        self.db.row_factory = sqlite3.Row
        self.db.executescript("""
        CREATE TABLE IF NOT EXISTS players(uuid TEXT PRIMARY KEY, name TEXT, cookies INT DEFAULT 0,
          plus_until INT DEFAULT 0, seconds INT DEFAULT 0, bank INT DEFAULT 0, day TEXT DEFAULT '',
          day_cookies INT DEFAULT 0, xp INT DEFAULT 0, last_beat INT DEFAULT 0, server TEXT DEFAULT '',
          claimed TEXT DEFAULT '[]', accents TEXT DEFAULT '[]');
        CREATE TABLE IF NOT EXISTS tokens(hash TEXT PRIMARY KEY, uuid TEXT, expires INT);
        CREATE TABLE IF NOT EXISTS codes(code TEXT PRIMARY KEY, cookies INT, plus_days INT, uses INT);
        CREATE TABLE IF NOT EXISTS redeemed(code TEXT, uuid TEXT, PRIMARY KEY(code, uuid));
        CREATE TABLE IF NOT EXISTS friends(a TEXT, b TEXT, PRIMARY KEY(a, b));
        CREATE TABLE IF NOT EXISTS staff(name TEXT PRIMARY KEY, uuid TEXT);
        CREATE TABLE IF NOT EXISTS announcements(id INTEGER PRIMARY KEY AUTOINCREMENT, at INT,
          by_uuid TEXT, by_name TEXT, role TEXT, text TEXT, cleared INT DEFAULT 0);
        CREATE TABLE IF NOT EXISTS gifts(id INTEGER PRIMARY KEY AUTOINCREMENT, at INT,
          by_name TEXT, uuid TEXT, crystals INT, plus_days INT);
        """)

    def now(self):
        return int(self.clock())

    def player(self, uuid):
        return self.db.execute("SELECT * FROM players WHERE uuid=?", (uuid,)).fetchone()

    def challenge(self):
        """A one-time server id. Only ids handed out here are accepted at login, so a
        Minecraft server you join cannot reuse that join to log in here as you."""
        with self.lock:
            now = self.now()
            self.challenges = {k: v for k, v in self.challenges.items() if v > now}
            if len(self.challenges) >= 5000:
                raise Fail("Server busy, try again", 429)
            server_id = secrets.token_hex(20)
            self.challenges[server_id] = now + CHALLENGE_SECONDS
        return {"serverId": server_id}

    def login(self, body):
        name, server_id = str(body.get("name", "")), str(body.get("serverId", ""))
        if not re.fullmatch(r"\w{1,16}", name) or not re.fullmatch(r"[0-9a-f]{20,40}", server_id):
            raise Fail("Invalid login request")
        with self.lock:
            if self.challenges.pop(server_id, 0) <= self.now():
                raise Fail("Login expired, try again", 401)
        found = self.verify(name, server_id)
        if not found:
            raise Fail("Mojang could not confirm this account", 401)
        uuid, name = found[0].replace("-", ""), found[1]
        token = secrets.token_urlsafe(32)
        with self.lock, self.db:
            self.db.execute("INSERT INTO players(uuid,name) VALUES(?,?) "
                            "ON CONFLICT(uuid) DO UPDATE SET name=excluded.name", (uuid, name))
            if name.lower() in STAFF:
                self.db.execute("INSERT OR IGNORE INTO staff VALUES(?,?)", (name.lower(), uuid))
            self.db.execute("DELETE FROM tokens WHERE expires<?", (self.now(),))
            self.db.execute("INSERT INTO tokens VALUES(?,?,?)", (digest(token), uuid, self.now() + 7 * 86400))
        with self.lock:
            return {"token": token, "me": self.me(uuid)}

    def who(self, token):
        row = self.db.execute("SELECT uuid FROM tokens WHERE hash=? AND expires>?",
                              (digest(token), self.now())).fetchone()
        if not row:
            raise Fail("Please sign in again", 401)
        return row["uuid"]

    def pass_open(self):
        return self.pass_always or datetime.fromtimestamp(self.now(), timezone.utc).year == PASS_YEAR

    def me(self, uuid):
        p = self.player(uuid)
        claimed = json.loads(p["claimed"])
        tiers = []
        for tier in range(1, TIERS + 1):
            free, plus = rewards(tier)
            tiers.append({"tier": tier, "free": free, "plus": plus,
                          "free_claimed": f"f{tier}" in claimed, "plus_claimed": f"p{tier}" in claimed})
        starts = int(datetime(PASS_YEAR, 1, 1, tzinfo=timezone.utc).timestamp())
        return {
            "uuid": uuid, "name": p["name"], "cookies": p["cookies"], "role": self.role(uuid),
            "plus": p["plus_until"] > self.now(), "plus_until": p["plus_until"],
            "plus_price": PLUS_PRICE, "minutes": p["seconds"] // 60,
            "today": p["day_cookies"] if p["day"] == self.today() else 0, "daily_cap": DAILY_COOKIE_CAP,
            "next_cookie_minutes": max(1, (SECONDS_PER_COOKIE - p["bank"] + 59) // 60),
            "accents": json.loads(p["accents"]),
            "pass": {"open": self.pass_open(), "starts": starts, "xp": p["xp"],
                     "xp_per_tier": XP_PER_TIER, "tier": min(TIERS, p["xp"] // XP_PER_TIER), "tiers": tiers},
        }

    def today(self):
        return datetime.fromtimestamp(self.now(), timezone.utc).strftime("%Y-%m-%d")

    def heartbeat(self, uuid, body):
        playing = body.get("playing") is True
        server = str(body.get("server", ""))[:80]
        with self.lock, self.db:
            p = self.player(uuid)
            gap = self.now() - p["last_beat"]
            day = self.today()
            earned_today = p["day_cookies"] if p["day"] == day else 0
            seconds, bank, xp, cookies = p["seconds"], p["bank"], p["xp"], p["cookies"]
            # Time only counts between two close playing beats, so sending
            # requests faster or from two PCs earns nothing extra.
            if playing and gap >= 30:
                add = min(gap, 60) if gap <= 150 else 0
                if add:
                    if self.pass_open():
                        xp += (seconds + add) // 60 - seconds // 60
                    seconds += add
                    bank += add
                    while bank >= SECONDS_PER_COOKIE:
                        bank -= SECONDS_PER_COOKIE
                        if earned_today < DAILY_COOKIE_CAP:
                            cookies += 1
                            earned_today += 1
            beat = self.now() if gap >= 30 else p["last_beat"]
            self.db.execute("UPDATE players SET seconds=?,bank=?,xp=?,cookies=?,day=?,day_cookies=?,"
                            "last_beat=?,server=? WHERE uuid=?",
                            (seconds, bank, xp, cookies, day, earned_today, beat, server, uuid))
        return self.me(uuid)

    def grant(self, uuid, reward):
        p = self.player(uuid)
        if "cookies" in reward:
            self.db.execute("UPDATE players SET cookies=cookies+? WHERE uuid=?", (reward["cookies"], uuid))
        if "plus_days" in reward:
            until = max(p["plus_until"], self.now()) + reward["plus_days"] * 86400
            self.db.execute("UPDATE players SET plus_until=? WHERE uuid=?", (until, uuid))
        if "accent" in reward:
            owned = sorted(set(json.loads(p["accents"])) | {reward["accent"]})
            self.db.execute("UPDATE players SET accents=? WHERE uuid=?", (json.dumps(owned), uuid))

    def buy_plus(self, uuid):
        with self.lock, self.db:
            if self.player(uuid)["cookies"] < PLUS_PRICE:
                raise Fail(f"You need {PLUS_PRICE} crystals for Crystal+")
            self.db.execute("UPDATE players SET cookies=cookies-? WHERE uuid=?", (PLUS_PRICE, uuid))
            self.grant(uuid, {"plus_days": PLUS_DAYS})
        return self.me(uuid)

    def claim(self, uuid, body):
        tier, track = body.get("tier"), body.get("track")
        if not isinstance(tier, int) or not 1 <= tier <= TIERS or track not in ("free", "plus"):
            raise Fail("Unknown reward")
        with self.lock, self.db:
            p = self.player(uuid)
            claimed = json.loads(p["claimed"])
            key = track[0] + str(tier)
            reward = rewards(tier)[0 if track == "free" else 1]
            if not reward or key in claimed:
                raise Fail("Nothing to claim")
            if p["xp"] < tier * XP_PER_TIER:
                raise Fail("Play more to reach this tier")
            if track == "plus" and p["plus_until"] <= self.now():
                raise Fail("This reward needs Crystal+")
            claimed.append(key)
            self.db.execute("UPDATE players SET claimed=? WHERE uuid=?", (json.dumps(claimed), uuid))
            self.grant(uuid, reward)
        return self.me(uuid)

    def redeem(self, uuid, body):
        code = str(body.get("code", "")).strip().upper()
        with self.lock, self.db:
            row = self.db.execute("SELECT * FROM codes WHERE code=?", (code,)).fetchone()
            if not row or row["uses"] <= 0:
                raise Fail("That code is not valid")
            if self.db.execute("SELECT 1 FROM redeemed WHERE code=? AND uuid=?", (code, uuid)).fetchone():
                raise Fail("You already used this code")
            self.db.execute("INSERT INTO redeemed VALUES(?,?)", (code, uuid))
            self.db.execute("UPDATE codes SET uses=uses-1 WHERE code=?", (code,))
            reward = {}
            if row["cookies"]:
                reward["cookies"] = row["cookies"]
            if row["plus_days"]:
                reward["plus_days"] = row["plus_days"]
            self.grant(uuid, reward)
        return self.me(uuid)

    def add_code(self, code, cookies=0, plus_days=0, uses=1):
        with self.lock, self.db:
            self.db.execute("INSERT OR REPLACE INTO codes VALUES(?,?,?,?)",
                            (code.upper(), cookies, plus_days, uses))

    def online(self, p):
        return self.now() - p["last_beat"] < ONLINE_SECONDS

    def friends(self, uuid):
        mine = {r["b"] for r in self.db.execute("SELECT b FROM friends WHERE a=?", (uuid,))}
        theirs = {r["a"] for r in self.db.execute("SELECT a FROM friends WHERE b=?", (uuid,))}
        out = []
        for other in mine | theirs:
            p = self.player(other)
            state = "friend" if other in mine and other in theirs else ("sent" if other in mine else "request")
            visible = state == "friend" and self.online(p)
            out.append({"uuid": other, "name": p["name"], "state": state, "online": visible,
                        "server": p["server"] if visible else "", "plus": p["plus_until"] > self.now()})
        out.sort(key=lambda f: (f["state"] != "request", not f["online"], f["name"].lower()))
        return {"friends": out}

    def add_friend(self, uuid, body):
        name = str(body.get("name", "")).strip()
        row = self.db.execute("SELECT uuid FROM players WHERE lower(name)=lower(?)", (name,)).fetchone()
        if not row:
            raise Fail("No Crystal Client player with that name")
        if row["uuid"] == uuid:
            raise Fail("That is you")
        with self.lock, self.db:
            self.db.execute("INSERT OR IGNORE INTO friends VALUES(?,?)", (uuid, row["uuid"]))
        return self.friends(uuid)

    def remove_friend(self, uuid, body):
        other = str(body.get("uuid", ""))
        with self.lock, self.db:
            self.db.execute("DELETE FROM friends WHERE (a=? AND b=?) OR (a=? AND b=?)",
                            (uuid, other, other, uuid))
        return self.friends(uuid)

    def badges(self, body):
        out = {}
        for raw in list(body.get("uuids", []))[:200]:
            uuid = str(raw).replace("-", "").lower()
            p = self.player(uuid)
            if p and self.online(p):
                out[uuid] = "plus" if p["plus_until"] > self.now() else "cookie"
        return {"badges": out}

    # ---- staff ----

    def role(self, uuid):
        for row in self.db.execute("SELECT name FROM staff WHERE uuid=?", (uuid,)):
            if row["name"] in STAFF:
                return STAFF[row["name"]]
        return ""

    def staff(self, uuid):
        role = self.role(uuid)
        if not role:
            raise Fail("Only staff can do this", 403)
        return role

    def news(self, uuid):
        """The running announcement and the gifts this player got recently."""
        since = self.now() - ANNOUNCE_SECONDS
        a = self.db.execute("SELECT * FROM announcements WHERE cleared=0 AND at>? ORDER BY id DESC LIMIT 1",
                            (since,)).fetchone()
        gifts = self.db.execute("SELECT * FROM gifts WHERE uuid=? AND at>? ORDER BY id", (uuid, since))
        return {
            "announcement": None if not a else
                {"id": a["id"], "text": a["text"], "by": a["by_name"], "role": a["role"]},
            "gifts": [{"id": g["id"], "by": g["by_name"], "crystals": g["crystals"],
                       "plus_days": g["plus_days"]} for g in gifts],
        }

    def announce(self, uuid, body):
        role = self.staff(uuid)
        text = body.get("text")
        if not isinstance(text, str):
            raise Fail("Type a message first")
        # No control characters or Minecraft colour codes.
        text = " ".join("".join(c for c in text if c.isprintable() and c != "\u00a7").split())
        if not 1 <= len(text) <= 120:
            raise Fail("A message has 1 to 120 characters")
        with self.lock, self.db:
            last = self.db.execute("SELECT max(at) AS at FROM announcements WHERE by_uuid=?", (uuid,)).fetchone()
            if last["at"] is not None and self.now() - last["at"] < ANNOUNCE_GAP:
                raise Fail(f"Wait {ANNOUNCE_GAP} seconds between announcements", 429)
            self.db.execute("INSERT INTO announcements(at,by_uuid,by_name,role,text) VALUES(?,?,?,?,?)",
                            (self.now(), uuid, self.player(uuid)["name"], role, text))
        return self.news(uuid)

    def clear_announcement(self, uuid):
        self.staff(uuid)
        with self.lock, self.db:
            self.db.execute("UPDATE announcements SET cleared=1")
        return self.news(uuid)

    def gift(self, uuid, body):
        self.staff(uuid)
        crystals, days = body.get("crystals", 0), body.get("plus_days", 0)
        for value, most in ((crystals, MAX_GIFT), (days, MAX_GIFT_DAYS)):
            if type(value) is not int or not 0 <= value <= most:
                raise Fail(f"Give at most {MAX_GIFT} crystals and {MAX_GIFT_DAYS} days")
        if not crystals and not days:
            raise Fail("Choose what to give")
        with self.lock, self.db:
            if body.get("everyone") is True:
                targets = [r["uuid"] for r in self.db.execute(
                    "SELECT uuid FROM players WHERE last_beat>?", (self.now() - ONLINE_SECONDS,))]
                if not targets:
                    raise Fail("Nobody is playing right now")
            else:
                row = self.db.execute("SELECT uuid FROM players WHERE lower(name)=lower(?) ORDER BY last_beat DESC",
                                      (str(body.get("to", "")).strip(),)).fetchone()
                if not row:
                    raise Fail("No Crystal Client player with that name")
                targets = [row["uuid"]]
            by = self.player(uuid)["name"]
            for target in targets:
                if crystals:
                    self.grant(target, {"cookies": crystals})
                if days:
                    self.grant(target, {"plus_days": days})
                self.db.execute("INSERT INTO gifts(at,by_name,uuid,crystals,plus_days) VALUES(?,?,?,?,?)",
                                (self.now(), by, target, crystals, days))
        return {"given_to": len(targets)}

    def handle(self, method, path, body, token):
        if (method, path) == ("POST", "/v1/challenge"):
            return self.challenge()
        if (method, path) == ("POST", "/v1/auth"):
            return self.login(body)
        with self.lock:
            uuid = self.who(token)
            routes = {
                ("GET", "/v1/me"): lambda: self.me(uuid),
                ("GET", "/v1/news"): lambda: self.news(uuid),
                ("POST", "/v1/staff/announce"): lambda: self.announce(uuid, body),
                ("POST", "/v1/staff/clear"): lambda: self.clear_announcement(uuid),
                ("POST", "/v1/staff/gift"): lambda: self.gift(uuid, body),
                ("POST", "/v1/heartbeat"): lambda: self.heartbeat(uuid, body),
                ("POST", "/v1/plus"): lambda: self.buy_plus(uuid),
                ("POST", "/v1/claim"): lambda: self.claim(uuid, body),
                ("POST", "/v1/redeem"): lambda: self.redeem(uuid, body),
                ("GET", "/v1/friends"): lambda: self.friends(uuid),
                ("POST", "/v1/friends"): lambda: self.add_friend(uuid, body),
                ("POST", "/v1/friends/remove"): lambda: self.remove_friend(uuid, body),
                ("POST", "/v1/badges"): lambda: self.badges(body),
            }
            if (method, path) not in routes:
                raise Fail("Not found", 404)
            return routes[(method, path)]()


def digest(token):
    return hashlib.sha256(token.encode()).hexdigest()


def make_server(service, host, port):
    hits = {}

    class Handler(BaseHTTPRequestHandler):
        timeout = 15

        def reply(self, status, data):
            raw = json.dumps(data).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def run(self, method):
            try:
                # Simple flood and code-guessing limit per address.
                address = self.client_address[0]
                # Behind a proxy every request comes from the proxy itself.
                if address == "127.0.0.1" or os.environ.get("TRUST_PROXY") == "1":
                    forwarded = self.headers.get("X-Forwarded-For")
                    address = forwarded.split(",")[-1].strip() if forwarded else address
                slot = (address, int(time.time() // 60), self.path == "/v1/redeem")
                if len(hits) > 5000:
                    hits.clear()
                hits[slot] = hits.get(slot, 0) + 1
                if hits[slot] > (8 if slot[2] else 240):
                    raise Fail("Too many requests, wait a minute", 429)
                length = int(self.headers.get("Content-Length") or 0)
                if not 0 <= length <= 16384:
                    raise Fail("Request too large", 413)
                body = json.loads(self.rfile.read(length) or b"{}")
                if not isinstance(body, dict):
                    raise Fail("Invalid request")
                token = (self.headers.get("Authorization") or "").removeprefix("Bearer ")
                self.reply(200, service.handle(method, self.path, body, token))
            except Fail as error:
                self.reply(error.status, {"error": str(error)})
            except (ValueError, TypeError):
                self.reply(400, {"error": "Invalid request"})

        def do_GET(self):
            self.run("GET")

        def do_POST(self):
            self.run("POST")

        def log_message(self, *args):
            pass

    return ThreadingHTTPServer((host, port), Handler)


def main():
    parser = argparse.ArgumentParser(description="Crystal Client service")
    sub = parser.add_subparsers(dest="command", required=True)
    serve = sub.add_parser("serve")
    serve.add_argument("--host", default="127.0.0.1")
    serve.add_argument("--port", type=int, default=int(os.environ.get("PORT", 8787)))
    code = sub.add_parser("code")
    code.add_argument("name")
    code.add_argument("--cookies", type=int, default=0)
    code.add_argument("--plus-days", type=int, default=0)
    code.add_argument("--uses", type=int, default=1)
    args = parser.parse_args()
    service = Service()
    if args.command == "code":
        service.add_code(args.name, args.cookies, args.plus_days, args.uses)
        print(f"Code {args.name.upper()} saved")
        return
    print(f"Crystal service on http://{args.host}:{args.port}")
    make_server(service, args.host, args.port).serve_forever()


if __name__ == "__main__":
    main()
